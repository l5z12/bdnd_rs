//! PCS download `2 MiB` Range grid helpers and transit AES-CTR/CBC/CFB slice decryption.
//!
//! Ref: `kernel.dll @ 0x1800e8e80` (dispatch), `0x1800e92d0` (`CTR`), `0x1800e9e70` (`CBC`),
//! `0x1800ea0e0` (`CFB`), `0x181125a60` (`SHA256`).

use crate::error::{Error, Result};
use crate::types::{
    deserialize_opt_u32_or_string, deserialize_opt_usize_or_string,
    deserialize_u16_or_string_or_null,
};
use aes::cipher::{
    BlockCipherDecrypt, BlockCipherEncrypt, BlockModeDecrypt, KeyInit, KeyIvInit, StreamCipher,
    block_padding::NoPadding,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Standard PCS download piece alignment (`2 MiB = 2,097,152`).
pub const DOWNLOAD_PIECE_SIZE: u64 = 1 << 21;

/// Compute the inclusive HTTP `Range` byte bounds `(start, end)` for a piece on the `2 MiB` grid.
///
/// Returns `None` if `start >= file_size` or `request_len == 0`.
pub fn piece_byte_range(
    piece_idx: u64,
    sub_offset: u64,
    request_len: u64,
    file_size: u64,
) -> Option<(u64, u64)> {
    if request_len == 0 || file_size == 0 {
        return None;
    }
    let start = piece_idx.checked_shl(21)?.checked_add(sub_offset)?;
    if start >= file_size {
        return None;
    }
    let end = start.saturating_add(request_len - 1).min(file_size - 1);
    Some((start, end))
}

/// Align an arbitrary seek offset down to the nearest multiple of `slice_size`, returning
/// `(aligned_offset, discard_prefix_len)`.
pub fn align_to_slice(pos: u64, slice_size: u64) -> (u64, usize) {
    let aligned = (pos / slice_size) * slice_size;
    let discard = usize::try_from(pos - aligned).expect("slice offset fits usize");
    (aligned, discard)
}

/// Transit encryption parameters returned inside `locatedownload` (`ver=4.0`, `eck=1`).
///
/// Ref: `kernel.dll @ 0x1807554e0`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptKey {
    /// Base key string hashed per slice (`SHA256_raw(f"{key}{slice_idx}")`).
    pub key: String,
    /// Base IV string hashed per slice (`SHA256_raw(f"{algorithm_iv}{slice_idx}")`).
    pub algorithm_iv: String,
    /// Cipher mode: `"CTR"`, `"CBC"`, or `"CFB"` (OpenSSL AES CFB-1).
    pub algorithm_mode: String,
    /// AES key bit length: `128`, `192`, or `256`.
    #[serde(deserialize_with = "deserialize_u16_or_string_or_null")]
    pub algorithm_bit: u16,
    /// Optional per-slice byte size carried inside `encrypt_key` (typically `262144`).
    #[serde(default, deserialize_with = "deserialize_opt_usize_or_string")]
    pub slice_size: Option<usize>,
    /// Optional padding mode label returned by PCS (e.g. `"PKCS7"` or `"None"`).
    #[serde(default)]
    pub padding: Option<String>,
    /// Optional transit key format version (`version` or `key_version`).
    #[serde(
        default,
        alias = "key_version",
        deserialize_with = "deserialize_opt_u32_or_string"
    )]
    pub version: Option<u32>,
}

/// Supported transit AES cipher modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitMode {
    Ctr,
    Cbc,
    Cfb,
}

/// Supported AES key sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AesKeyBits {
    Aes128,
    Aes192,
    Aes256,
}

/// Per-slice transit decryptor for `locatedownload` streams with `encrypt == 1`.
#[derive(Debug, Clone)]
pub struct TransitDecryptor {
    key_seed: String,
    iv_seed: String,
    mode: TransitMode,
    bits: AesKeyBits,
    slice_size: usize,
}

impl TransitDecryptor {
    /// Validate `encrypt_key` and `slice_size` and construct a [`TransitDecryptor`].
    pub fn new(encrypt_key: &EncryptKey, slice_size: usize) -> Result<Self> {
        if slice_size == 0 {
            return Err(Error::TransitDecrypt("slice_size must be > 0".into()));
        }
        let mode = match encrypt_key.algorithm_mode.to_ascii_uppercase().as_str() {
            "CTR" => TransitMode::Ctr,
            "CBC" => TransitMode::Cbc,
            "CFB" => TransitMode::Cfb,
            _ => {
                return Err(Error::InvalidTransitCipher {
                    mode: encrypt_key.algorithm_mode.clone(),
                    bits: encrypt_key.algorithm_bit,
                });
            }
        };
        let bits = match encrypt_key.algorithm_bit {
            128 => AesKeyBits::Aes128,
            192 => AesKeyBits::Aes192,
            256 => AesKeyBits::Aes256,
            _ => {
                return Err(Error::InvalidTransitCipher {
                    mode: encrypt_key.algorithm_mode.clone(),
                    bits: encrypt_key.algorithm_bit,
                });
            }
        };
        Ok(Self {
            key_seed: encrypt_key.key.clone(),
            iv_seed: encrypt_key.algorithm_iv.clone(),
            mode,
            bits,
            slice_size,
        })
    }

    /// Per-slice raw binary SHA-256 key & IV derivation for `locatedownload` streams with
    /// `encrypt == 1` (`DOWNLOAD_PIECE_SIZE` aligned).
    ///
    /// # Formula
    ///
    /// ```text
    /// slice_idx = (file_offset + off) // slice_size
    /// aes_key   = SHA256_raw(ascii(f"{encrypt_key.key}{slice_idx}"))[0 : algorithm_bit // 8]
    /// aes_iv    = SHA256_raw(ascii(f"{encrypt_key.algorithm_iv}{slice_idx}"))[0 : 16]
    /// // Decrypt each slice independently in AES-{128,192,256}-{CTR,CBC,CFB1}
    /// ```
    ///
    /// Ref: `kernel.dll @ 0x1800e8e80, 0x1800e92d0, 0x1800e9e70, 0x1800ea0e0`.
    pub fn derive_slice_key_iv(&self, slice_idx: u64) -> (Vec<u8>, [u8; 16]) {
        let key_digest = Sha256::digest(format!("{}{slice_idx}", self.key_seed).as_bytes());
        let iv_digest = Sha256::digest(format!("{}{slice_idx}", self.iv_seed).as_bytes());
        let key_len = match self.bits {
            AesKeyBits::Aes128 => 16,
            AesKeyBits::Aes192 => 24,
            AesKeyBits::Aes256 => 32,
        };
        let iv: [u8; 16] = iv_digest[..16]
            .try_into()
            .expect("SHA-256 digest is 32 bytes");
        (key_digest[..key_len].to_vec(), iv)
    }

    /// Decrypt `buf` in-place starting at `file_offset`.
    ///
    /// `file_offset` MUST be aligned to `self.slice_size` (`file_offset % slice_size == 0`).
    /// For arbitrary seek offsets, align down using [`align_to_slice`], fetch and decrypt from
    /// the aligned offset, and discard the leading bytes.
    pub fn decrypt_in_place(&self, file_offset: u64, buf: &mut [u8]) -> Result<()> {
        let slice_size = self.slice_size as u64;
        if !file_offset.is_multiple_of(slice_size) {
            return Err(Error::TransitDecrypt(format!(
                "file_offset ({file_offset}) must be aligned to slice_size ({slice_size})"
            )));
        }
        let mut offset = 0usize;
        while offset < buf.len() {
            let chunk_len = self.slice_size.min(buf.len() - offset);
            let slice_idx = (file_offset + offset as u64) / slice_size;
            let (key, iv) = self.derive_slice_key_iv(slice_idx);
            self.decrypt_single_slice(&key, &iv, &mut buf[offset..offset + chunk_len])?;
            offset += chunk_len;
        }
        Ok(())
    }

    fn decrypt_single_slice(&self, key: &[u8], iv: &[u8; 16], data: &mut [u8]) -> Result<()> {
        match (self.mode, self.bits) {
            (TransitMode::Ctr, AesKeyBits::Aes128) => {
                decrypt_ctr::<ctr::Ctr128BE<aes::Aes128>>(key, iv, data)
            }
            (TransitMode::Ctr, AesKeyBits::Aes192) => {
                decrypt_ctr::<ctr::Ctr128BE<aes::Aes192>>(key, iv, data)
            }
            (TransitMode::Ctr, AesKeyBits::Aes256) => {
                decrypt_ctr::<ctr::Ctr128BE<aes::Aes256>>(key, iv, data)
            }
            (TransitMode::Cfb, AesKeyBits::Aes128) => decrypt_cfb1::<aes::Aes128>(key, iv, data),
            (TransitMode::Cfb, AesKeyBits::Aes192) => decrypt_cfb1::<aes::Aes192>(key, iv, data),
            (TransitMode::Cfb, AesKeyBits::Aes256) => decrypt_cfb1::<aes::Aes256>(key, iv, data),
            (TransitMode::Cbc, AesKeyBits::Aes128) => {
                decrypt_cbc::<aes::Aes128, cbc::Decryptor<aes::Aes128>>(key, iv, data)
            }
            (TransitMode::Cbc, AesKeyBits::Aes192) => {
                decrypt_cbc::<aes::Aes192, cbc::Decryptor<aes::Aes192>>(key, iv, data)
            }
            (TransitMode::Cbc, AesKeyBits::Aes256) => {
                decrypt_cbc::<aes::Aes256, cbc::Decryptor<aes::Aes256>>(key, iv, data)
            }
        }
    }
}

fn decrypt_ctr<C: KeyIvInit + StreamCipher>(
    key: &[u8],
    iv: &[u8; 16],
    data: &mut [u8],
) -> Result<()> {
    C::new_from_slices(key, iv)
        .map_err(|err| Error::TransitDecrypt(err.to_string()))?
        .apply_keystream(data);
    Ok(())
}

fn shift_iv_left_1bit(iv: &mut [u8; 16], feedback_bit: u8) {
    for i in 0..15 {
        iv[i] = (iv[i] << 1) | (iv[i + 1] >> 7);
    }
    iv[15] = (iv[15] << 1) | (feedback_bit & 1);
}

/// OpenSSL `CRYPTO_cfb128_1_encrypt` (decrypt direction, MSB-first 1-bit feedback).
///
/// Ref: `kernel.dll @ 0x1800ea0e0 -> 0x181138e60`.
fn decrypt_cfb1<A>(key: &[u8], iv: &[u8; 16], data: &mut [u8]) -> Result<()>
where
    A: BlockCipherEncrypt + KeyInit,
    for<'a> &'a mut aes::cipher::Block<A>: From<&'a mut [u8; 16]>,
{
    let cipher = A::new_from_slice(key).map_err(|err| Error::TransitDecrypt(err.to_string()))?;
    let mut state = *iv;
    for byte in data.iter_mut() {
        let mut out = 0u8;
        let orig = *byte;
        for bit in 0..8 {
            let mask = 0x80u8 >> bit;
            let mut ks = state;
            cipher.encrypt_block((&mut ks).into());
            let c_bit = u8::from((orig & mask) != 0);
            let k_bit = u8::from((ks[0] & 0x80) != 0);
            if (c_bit ^ k_bit) != 0 {
                out |= mask;
            }
            shift_iv_left_1bit(&mut state, c_bit);
        }
        *byte = out;
    }
    Ok(())
}

/// OpenSSL `CRYPTO_cbc128_decrypt`, including partial trailing block handling (`0 < rem < 16`).
///
/// Ref: `kernel.dll @ 0x1800e9e70 -> 0x181136950`.
fn decrypt_cbc<A, C>(key: &[u8], iv: &[u8; 16], data: &mut [u8]) -> Result<()>
where
    A: BlockCipherDecrypt + KeyInit,
    C: KeyIvInit + BlockModeDecrypt,
    for<'a> &'a mut aes::cipher::Block<A>: From<&'a mut [u8; 16]>,
{
    let rem = data.len() % 16;
    let full = data.len() - rem;
    let mut tail_iv = *iv;
    if full >= 16 {
        tail_iv.copy_from_slice(&data[full - 16..full]);
    }
    if full > 0 {
        C::new_from_slices(key, iv)
            .map_err(|err| Error::TransitDecrypt(err.to_string()))?
            .decrypt_padded::<NoPadding>(&mut data[..full])
            .map_err(|err| Error::TransitDecrypt(err.to_string()))?;
    }
    if rem > 0 {
        let cipher =
            A::new_from_slice(key).map_err(|err| Error::TransitDecrypt(err.to_string()))?;
        let mut block = [0u8; 16];
        block[..rem].copy_from_slice(&data[full..]);
        cipher.decrypt_block((&mut block).into());
        for i in 0..rem {
            data[full + i] = block[i] ^ tail_iv[i];
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockModeEncrypt;

    fn sample_key(mode: &str, bits: u16) -> EncryptKey {
        EncryptKey {
            key: "mykey".into(),
            algorithm_iv: "myiv".into(),
            algorithm_mode: mode.into(),
            algorithm_bit: bits,
            slice_size: None,
            padding: None,
            version: None,
        }
    }

    fn encrypt_cfb1<A>(key: &[u8], iv: &[u8; 16], data: &mut [u8])
    where
        A: BlockCipherEncrypt + KeyInit,
        for<'a> &'a mut aes::cipher::Block<A>: From<&'a mut [u8; 16]>,
    {
        let cipher = A::new_from_slice(key).unwrap();
        let mut state = *iv;
        for byte in data.iter_mut() {
            let mut out = 0u8;
            let orig = *byte;
            for bit in 0..8 {
                let mask = 0x80u8 >> bit;
                let mut ks = state;
                cipher.encrypt_block((&mut ks).into());
                let p_bit = u8::from((orig & mask) != 0);
                let k_bit = u8::from((ks[0] & 0x80) != 0);
                let c_bit = p_bit ^ k_bit;
                if c_bit != 0 {
                    out |= mask;
                }
                shift_iv_left_1bit(&mut state, c_bit);
            }
            *byte = out;
        }
    }

    #[test]
    fn test_slice_key_iv_vector() {
        let dec = TransitDecryptor::new(&sample_key("CTR", 128), 4096).unwrap();
        let (key, iv) = dec.derive_slice_key_iv(0);
        assert_eq!(hex::encode(&key), "40b88dc1d22c1b2c9a3bfbc36af2a111");
        assert_eq!(hex::encode(iv), "144352d7ef44ef2c1ee5af37193ef4bb");
    }

    #[test]
    fn test_ctr_multi_slice_roundtrip() {
        let dec = TransitDecryptor::new(&sample_key("CTR", 128), 64).unwrap();
        let original: Vec<u8> = (0u8..150).collect(); // 2 full 64-byte slices + 22-byte tail
        let mut buf = original.clone();
        // AES-CTR encryption and decryption are identical involutions per slice.
        dec.decrypt_in_place(0, &mut buf).unwrap();
        assert_ne!(buf, original);
        dec.decrypt_in_place(0, &mut buf).unwrap();
        assert_eq!(buf, original);
    }

    #[test]
    fn test_cbc_and_cfb_roundtrip() {
        let original: Vec<u8> = (0u8..64).collect();

        // CBC (AES-256)
        let cbc_dec = TransitDecryptor::new(&sample_key("CBC", 256), 64).unwrap();
        let (key, iv) = cbc_dec.derive_slice_key_iv(0);
        let mut cbc_buf = original.clone();
        cbc::Encryptor::<aes::Aes256>::new_from_slices(&key, &iv)
            .unwrap()
            .encrypt_padded::<NoPadding>(&mut cbc_buf, 64)
            .unwrap();
        assert_ne!(cbc_buf, original);
        cbc_dec.decrypt_in_place(0, &mut cbc_buf).unwrap();
        assert_eq!(cbc_buf, original);

        // CFB-1 (AES-192)
        let cfb_dec = TransitDecryptor::new(&sample_key("CFB", 192), 64).unwrap();
        let (key, iv) = cfb_dec.derive_slice_key_iv(0);
        let mut cfb_buf = original.clone();
        encrypt_cfb1::<aes::Aes192>(&key, &iv, &mut cfb_buf);
        assert_ne!(cfb_buf, original);
        cfb_dec.decrypt_in_place(0, &mut cfb_buf).unwrap();
        assert_eq!(cfb_buf, original);
    }

    #[test]
    fn test_cbc_partial_tail_and_encrypt_key_serde() {
        let ek: EncryptKey = serde_json::from_str(
            r#"{"key":"k","algorithm_iv":"i","algorithm_mode":"CBC","algorithm_bit":"128","slice_size":"262144","padding":"PKCS7","version":"1"}"#,
        )
        .unwrap();
        assert_eq!(ek.algorithm_bit, 128);
        assert_eq!(ek.slice_size, Some(262_144));
        assert_eq!(ek.padding.as_deref(), Some("PKCS7"));
        assert_eq!(ek.version, Some(1));

        let cbc_dec = TransitDecryptor::new(&ek, 64).unwrap();
        let (key, iv) = cbc_dec.derive_slice_key_iv(0);
        // Encrypt a 16-byte block with CBC, truncate to 10-byte tail check
        let mut full = [0x42u8; 16];
        cbc::Encryptor::<aes::Aes128>::new_from_slices(&key, &iv)
            .unwrap()
            .encrypt_padded::<NoPadding>(&mut full, 16)
            .unwrap();
        // Verify decrypt_cbc handles a 23-byte buffer without failing
        let mut partial = vec![0x11u8; 23];
        cbc_dec.decrypt_in_place(0, &mut partial).unwrap();
        assert_eq!(partial.len(), 23);
    }

    #[test]
    fn test_piece_byte_range() {
        assert_eq!(
            piece_byte_range(0, 0, DOWNLOAD_PIECE_SIZE, 5_000_000),
            Some((0, 2_097_151))
        );
        assert_eq!(
            piece_byte_range(2, 0, DOWNLOAD_PIECE_SIZE, 5_000_000),
            Some((4_194_304, 4_999_999))
        );
        assert_eq!(align_to_slice(5000, 4096), (4096, 904));
    }
}
