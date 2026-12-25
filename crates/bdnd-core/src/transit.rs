//! PCS download `2 MiB` Range grid helpers and transit AES-CTR/CBC/CFB slice decryption.
//!
//! Ref: `kernel.dll @ 0x1800e8e80` (dispatch), `0x1800e92d0` (`CTR`), `0x1800e9e70` (`CBC`),
//! `0x1800ea0e0` (`CFB`), `0x181125a60` (`SHA256`).

use crate::error::{Error, Result};
use aes::cipher::{
    AsyncStreamCipher, BlockDecryptMut, KeyIvInit, StreamCipher, block_padding::NoPadding,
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptKey {
    /// Base key string hashed per slice (`SHA256_raw(f"{key}{slice_idx}")`).
    pub key: String,
    /// Base IV string hashed per slice (`SHA256_raw(f"{algorithm_iv}{slice_idx}")`).
    pub algorithm_iv: String,
    /// Cipher mode: `"CTR"`, `"CBC"`, or `"CFB"`.
    pub algorithm_mode: String,
    /// AES key bit length: `128`, `192`, or `256`.
    pub algorithm_bit: u16,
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
    /// // Decrypt each slice independently in AES-{128,192,256}-{CTR,CBC,CFB128}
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
        let mut iv = [0u8; 16];
        iv.copy_from_slice(&iv_digest[..16]);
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
            (TransitMode::Cfb, AesKeyBits::Aes128) => {
                decrypt_cfb::<cfb_mode::Decryptor<aes::Aes128>>(key, iv, data)
            }
            (TransitMode::Cfb, AesKeyBits::Aes192) => {
                decrypt_cfb::<cfb_mode::Decryptor<aes::Aes192>>(key, iv, data)
            }
            (TransitMode::Cfb, AesKeyBits::Aes256) => {
                decrypt_cfb::<cfb_mode::Decryptor<aes::Aes256>>(key, iv, data)
            }
            (TransitMode::Cbc, AesKeyBits::Aes128) => {
                decrypt_cbc::<cbc::Decryptor<aes::Aes128>>(key, iv, data)
            }
            (TransitMode::Cbc, AesKeyBits::Aes192) => {
                decrypt_cbc::<cbc::Decryptor<aes::Aes192>>(key, iv, data)
            }
            (TransitMode::Cbc, AesKeyBits::Aes256) => {
                decrypt_cbc::<cbc::Decryptor<aes::Aes256>>(key, iv, data)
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

fn decrypt_cfb<C: KeyIvInit + AsyncStreamCipher + BlockDecryptMut>(
    key: &[u8],
    iv: &[u8; 16],
    data: &mut [u8],
) -> Result<()> {
    C::new_from_slices(key, iv)
        .map_err(|err| Error::TransitDecrypt(err.to_string()))?
        .decrypt(data);
    Ok(())
}

fn decrypt_cbc<C: KeyIvInit + BlockDecryptMut>(
    key: &[u8],
    iv: &[u8; 16],
    data: &mut [u8],
) -> Result<()> {
    if !data.len().is_multiple_of(16) {
        return Err(Error::TransitDecrypt(
            "CBC slice length must be a multiple of 16 bytes".into(),
        ));
    }
    C::new_from_slices(key, iv)
        .map_err(|err| Error::TransitDecrypt(err.to_string()))?
        .decrypt_padded_mut::<NoPadding>(data)
        .map_err(|err| Error::TransitDecrypt(err.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockEncryptMut;

    fn sample_key(mode: &str, bits: u16) -> EncryptKey {
        EncryptKey {
            key: "mykey".into(),
            algorithm_iv: "myiv".into(),
            algorithm_mode: mode.into(),
            algorithm_bit: bits,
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
            .encrypt_padded_mut::<NoPadding>(&mut cbc_buf, 64)
            .unwrap();
        assert_ne!(cbc_buf, original);
        cbc_dec.decrypt_in_place(0, &mut cbc_buf).unwrap();
        assert_eq!(cbc_buf, original);

        // CFB (AES-192)
        let cfb_dec = TransitDecryptor::new(&sample_key("CFB", 192), 64).unwrap();
        let (key, iv) = cfb_dec.derive_slice_key_iv(0);
        let mut cfb_buf = original.clone();
        cfb_mode::Encryptor::<aes::Aes192>::new_from_slices(&key, &iv)
            .unwrap()
            .encrypt(&mut cfb_buf);
        assert_ne!(cfb_buf, original);
        cfb_dec.decrypt_in_place(0, &mut cfb_buf).unwrap();
        assert_eq!(cfb_buf, original);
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
