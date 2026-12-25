//! Verified cryptographic signing, identifier generation, and upload checksum calculations.
//!
//! Every algorithm in this module matches the official Windows x64 client (`v8.11.2.101`)
//! byte-for-byte and is verified by unit tests against the reference test vectors.

use crate::error::{Error, Result};
use crate::types::{HexMd5Lower, percent_encode_utf8};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use md5::{Digest as Md5Digest, Md5};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use std::fmt;

/// Static salt mixed into desktop `rand2` SHA-1 calculation.
///
/// Ref: `browserengine.dll @ 0x1805c39a0, bnusdk.dll @ 0x18028ac20`.
pub const RAND2_SALT: &str = "Nd2lU17rnks8U0A3YK5xScrE8PC7Vwhv";

/// Fallback secret key for `d.pcs.baidu.com` `kernel_rand` when `sign_key` is empty.
///
/// Ref: `kernel.dll @ 0x18140496b`.
pub const KERNEL_DEFAULT_SK: &str = "P7Fs7XWt0G1G0ZqmSVAXfYqt4K87xWnz";

/// Secondary `c_pcs_host` signing key.
///
/// Ref: `kernel.dll @ 0x180818680`.
pub const PCS_SECONDARY_SK: &str = "4b46bd51702ba7473f2bcf906519e013";

/// Secret key appended as `&sign_key=` for Passport `/v3/login/api/auth/` MD5 `sig`.
///
/// Ref: `browserengine.dll @ 0x180296160, logonbd.dll @ 0x180492528`.
pub const PASSPORT_SIGN_KEY: &str = "0c2d71b9d3aee3947c59a7480df05e85";

/// Salt concatenated between `BDUSS` and `time` for document preview `rand`.
///
/// Ref: `core.asar @ 1093754`.
pub const PREVIEW_RAND_SALT: &str = "vfDeNX3gzCIcghw3HkZL0e6xlvtRXF71";

/// Static salt appended to `"10{timestamp}"` for `/rest/2.0/xpan/fx/product` MD5 `sign`.
///
/// Ref: `browserengine.dll @ 0x180e456d0`.
pub const XPAN_FX_SIGN_SALT: &str = "wwtBgEbUKS";

/// Static salt appended to `"{timestamp}"` for `/videowall/manage/start` MD5 `sign`.
///
/// Ref: `browserengine.dll @ 0x180ecf600`.
pub const VIDEOWALL_SIGN_SALT: &str = "3df5ie";

/// Static suffix appended to `"{device_id}_{st}"` for `/rest/2.0/dss/collaborativepush` MD5 `sign`.
///
/// Ref: `browserengine.dll @ 0x18065be70`.
pub const DSS_COLLAB_SIGN_SALT: &str = "_netdisk_dss";

/// Static salt appended to `"{task_id}_{uk}_{rand}_{time}_"` for `/api/taskscore/tasksave` MD5 `token`.
///
/// Ref: `core.asar:2842.js @ 2161451`.
pub const TASKSCORE_SIGN_SALT: &str = "ae82c240578eb391de93c2f4c3dfc3ba";

/// Static HMAC-SHA1 key used to sign `/api/report/device` form payloads.
///
/// Ref: `util.dll @ 0x18004ba70`.
pub const REPORT_DEVICE_HMAC_KEY: &str = "B8ec24caf34ef7227c66767d29ffd3fb";

/// Slice size used to compute `slice-md5` during rapid upload / precreate (`256 KiB`).
///
/// Ref: `bnusdk.dll @ 0x180223ce0`.
pub const SLICE_MD5_BYTES: usize = 256 * 1024;

/// Initial upload chunk size (`4 MiB`), doubled while `file_size > block_size * 1024`.
///
/// Ref: `bnusdk.dll @ 0x18021ded0`.
pub const INITIAL_UPLOAD_BLOCK_SIZE: u64 = 4 * 1024 * 1024;

/// Maximum upload chunk count before doubling chunk size.
///
/// Ref: `bnusdk.dll @ 0x18021ded0`.
pub const MAX_UPLOAD_PARTS: u64 = 1024;

/// Hardware fingerprint components used in `devuid` (`CreatePCGuid::get_pc_guid`,
/// `browserengine.dll @ 0x180f7bbe0`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PcGuid {
    /// CPUID serial (`24` uppercase hex if CPUID bit `0x40000` is set; `"0"` on modern CPUs).
    pub cpu: String,
    /// System drive hardware serial (uppercase alphanumeric, spaces stripped; fallback `"0"`).
    pub disk: String,
    /// First non-virtual adapter MAC as 12 uppercase hex chars (no separators; fallback `"0"`).
    pub mac: String,
    /// System volume serial as 8 uppercase hex chars (fallback `"0"`).
    pub vol: String,
}

impl PcGuid {
    /// Format as `"C_<cpu>-D_<disk>-M_<mac>-V_<vol>"`.
    pub fn format(&self) -> String {
        format!(
            "C_{}-D_{}-M_{}-V_{}",
            self.cpu, self.disk, self.mac, self.vol
        )
    }
}

/// Persisted Baidu desktop device identifier with embedded IEEE 802.3 CRC-32 checksum.
///
/// Format: `BDIMXV2-O_<24_hex><CRC32_8_hex>-C_<cpu>-D_<disk>-M_<mac>-V_<vol>`
///
/// Ref: `AppUtil.dll @ 0x180039220`, `browserengine.dll @ 0x180292130`, `0x180f7bbe0`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DevUid(String);

impl DevUid {
    /// Generates a persisted desktop device identifier with an embedded IEEE 802.3 CRC-32 checksum
    /// over the hardware fingerprint.
    ///
    /// # Formula
    ///
    /// ```text
    /// pc_guid = f"C_{cpu}-D_{disk}-M_{mac}-V_{vol}"
    /// placeholder = f"BDIMXV2-O_{pc_code[0:24]}00000000-{pc_guid}"
    /// crc32 = CRC32_IEEE(ascii(placeholder))
    /// devuid = f"BDIMXV2-O_{pc_code[0:24]}{crc32:08X}-{pc_guid}"
    /// ```
    ///
    /// Ref: `AppUtil.dll @ 0x180039220, browserengine.dll @ 0x180292130, 0x180f7bbe0`.
    pub fn generate(pc_code: &str, pc_guid: &PcGuid) -> Result<Self> {
        if pc_code.len() != 32
            || !pc_code
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F'))
        {
            return Err(Error::InvalidPcCode(pc_code.to_owned()));
        }
        let prefix24 = &pc_code[..24];
        let guid_str = pc_guid.format();
        let placeholder = format!("BDIMXV2-O_{prefix24}00000000-{guid_str}");
        let crc = crc32fast::hash(placeholder.as_bytes());
        Ok(Self(format!("BDIMXV2-O_{prefix24}{crc:08X}-{guid_str}")))
    }

    /// Wrap an already-persisted `devuid` string without recomputing it.
    pub fn from_raw(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    /// Verify that the embedded 8-hex IEEE CRC-32 checksum matches the `BDIMXV2-O_` payload.
    pub fn verify_crc32(&self) -> bool {
        let raw = self.0.as_str();
        if !raw.starts_with("BDIMXV2-O_") || raw.len() < 45 || !raw[42..].starts_with("-C_") {
            return false;
        }
        let prefix24 = &raw[10..34];
        let stored_crc = &raw[34..42];
        let rest = &raw[43..];
        let placeholder = format!("BDIMXV2-O_{prefix24}00000000-{rest}");
        let expected = format!("{:08X}", crc32fast::hash(placeholder.as_bytes()));
        stored_crc == expected
    }

    /// Borrow the full `devuid` string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DevUid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Standard RC4 stream cipher (KSA + PRGA, no drop-N) used by `browserengine.dll @ 0x1811275b0`.
pub fn rc4_apply(key: &[u8], data: &[u8]) -> Vec<u8> {
    assert!(!key.is_empty(), "RC4 key must be non-empty");
    let mut s = [0u8; 256];
    for (idx, slot) in s.iter_mut().enumerate() {
        #[allow(clippy::cast_possible_truncation)]
        {
            *slot = idx as u8;
        }
    }
    let mut j: u8 = 0;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, usize::from(j));
    }
    let mut out = Vec::with_capacity(data.len());
    let mut i: u8 = 0;
    j = 0;
    for &byte in data {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[usize::from(i)]);
        s.swap(usize::from(i), usize::from(j));
        let k = s[usize::from(s[usize::from(i)].wrapping_add(s[usize::from(j)]))];
        out.push(byte ^ k);
    }
    out
}

/// Unwraps the Base64+RC4-encrypted `uinfo` string from `POST /api/report/user` using `str(uk)`
/// as the RC4 key.
///
/// Standard KSA + PRGA with no drop-N (`browserengine.dll @ 0x1805bd940`, `0x1811275b0`).
///
/// # Formula
///
/// ```text
/// ciphertext = base64_std_decode(uinfo)
/// sign_key = ascii(RC4(key=ascii(str(uk)), data=ciphertext))
/// ```
///
/// Ref: `browserengine.dll @ 0x1805bd940, 0x1811275b0`.
pub fn decrypt_sign_key(uk: u64, uinfo_b64: &str) -> Result<String> {
    let ciphertext = BASE64_STD.decode(uinfo_b64)?;
    let key = uk.to_string();
    let plaintext = rc4_apply(key.as_bytes(), &ciphertext);
    Ok(String::from_utf8(plaintext)?)
}

/// Compute lowercase hex SHA-1 of an ASCII/UTF-8 byte slice.
pub fn sha1_hex_lower(input: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(input);
    hex::encode(hasher.finalize())
}

/// Compute lowercase hex RFC 2104 HMAC-SHA1 using the existing SHA-1 implementation.
pub fn hmac_sha1_hex_lower(key: &[u8], data: &[u8]) -> String {
    const BLOCK_SIZE: usize = 64;
    let mut key_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let mut h = Sha1::new();
        h.update(key);
        let digest = h.finalize();
        key_block[..20].copy_from_slice(&digest);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Sha1::new();
    inner.update(ipad);
    inner.update(data);
    let inner_digest = inner.finalize();

    let mut outer = Sha1::new();
    outer.update(opad);
    outer.update(inner_digest);
    hex::encode(outer.finalize())
}

/// Compute lowercase hex MD5 of a byte slice.
pub fn md5_hex_lower(input: &[u8]) -> HexMd5Lower {
    let mut hasher = Md5::new();
    hasher.update(input);
    let digest: [u8; 16] = hasher.finalize().into();
    HexMd5Lower::from_bytes(digest)
}

/// Primary per-request SHA-1 signature appended as `rand=` on `pan-desktop`, `bnusdk-pan`,
/// and `dss-push` requests.
///
/// # Formula
///
/// ```text
/// bduss_sha1 = hex_lower(SHA1(BDUSS))
/// rand = hex_lower(SHA1(bduss_sha1 + str(uk) + sign_key + str(time) + devuid))
/// ```
///
/// Ref: `browserengine.dll @ 0x1805c39a0, bnusdk.dll @ 0x18028ac20`.
pub fn compute_desktop_rand(
    bduss: &str,
    uk: u64,
    sign_key: &str,
    time: u64,
    devuid: &DevUid,
) -> String {
    let bduss_sha1 = sha1_hex_lower(bduss.as_bytes());
    let payload = format!("{bduss_sha1}{uk}{sign_key}{time}{devuid}");
    sha1_hex_lower(payload.as_bytes())
}

/// Salted SHA-1 signature binding `clienttype` and `app_ver`, appended as `rand2=` on
/// `pan-desktop`, `bnusdk-pan`, and `dss-push` requests.
///
/// # Formula
///
/// ```text
/// bduss_sha1 = hex_lower(SHA1(BDUSS))
/// rand2 = hex_lower(SHA1(bduss_sha1 + str(uk) + sign_key + str(time) + devuid + str(clienttype) + RAND2_SALT + app_ver))
/// ```
///
/// Ref: `browserengine.dll @ 0x1805c39a0, bnusdk.dll @ 0x18028ac20`.
pub fn compute_desktop_rand2(
    bduss: &str,
    uk: u64,
    sign_key: &str,
    time: u64,
    devuid: &DevUid,
    clienttype: u8,
    app_ver: &str,
) -> String {
    let bduss_sha1 = sha1_hex_lower(bduss.as_bytes());
    let payload =
        format!("{bduss_sha1}{uk}{sign_key}{time}{devuid}{clienttype}{RAND2_SALT}{app_ver}");
    sha1_hex_lower(payload.as_bytes())
}

/// Compute per-request `logid` / `dp-logid` (`browserengine.dll @ 0x1805dffe0`).
///
/// Returns the raw (un-percent-encoded) Base64 string `base64_std(f"{time},{rand_u32}")`.
/// Use [`compute_logid_encoded`] for direct URL query interpolation.
pub fn compute_logid_raw(time: u64, rand_u32: u32) -> String {
    BASE64_STD.encode(format!("{time},{rand_u32}"))
}

/// Per-request Base64 trace identifier combining Unix seconds and a random 32-bit unsigned integer.
///
/// # Formula
///
/// ```text
/// logid = percent_encode(base64_std(f"{time},{rand_u32}"))
/// ```
///
/// Ref: `browserengine.dll @ 0x1805dffe0`.
pub fn compute_logid_encoded(time: u64, rand_u32: u32) -> String {
    percent_encode_utf8(&compute_logid_raw(time, rand_u32))
}

/// Per-request SHA-1 signature for `d.pcs.baidu.com` `locatedownload` requests, with default
/// fallback secret key (`KERNEL_DEFAULT_SK`; secondary `PCS_SECONDARY_SK`).
///
/// # Formula
///
/// ```text
/// sk = sign_key if non_empty else KERNEL_DEFAULT_SK
/// kernel_rand = hex_lower(SHA1(hex_lower(SHA1(BDUSS)) + str(uk) + sk + str(time) + devuid))
/// ```
///
/// Ref: `kernel.dll @ 0x1800c7b50, 0x18140496b`.
pub fn compute_kernel_rand(
    bduss: &str,
    uk: u64,
    sign_key: Option<&str>,
    time: u64,
    devuid: &DevUid,
) -> String {
    let sk = sign_key
        .filter(|s| !s.is_empty())
        .unwrap_or(KERNEL_DEFAULT_SK);
    compute_desktop_rand(bduss, uk, sk, time, devuid)
}

/// MD5 signature over sorted raw form parameters for `POST /v3/login/api/auth/`.
///
/// # Formula
///
/// ```text
/// sig = hex_lower(MD5(f"appid=1&bduss={bduss}&ptoken={ptoken}&return_type=1&tpl=netdisk&tpl_list={tpl_list}&sign_key={PASSPORT_SIGN_KEY}"))
/// ```
///
/// Ref: `browserengine.dll @ 0x180296160, logonbd.dll @ 0x180492528`.
pub fn compute_passport_sig(bduss: &str, ptoken: &str, tpl_list: &str) -> String {
    let payload = format!(
        "appid=1&bduss={bduss}&ptoken={ptoken}&return_type=1&tpl=netdisk&tpl_list={tpl_list}&sign_key={PASSPORT_SIGN_KEY}"
    );
    md5_hex_lower(payload.as_bytes()).as_str().to_owned()
}

/// Salted MD5 signature used by online document preview endpoints.
///
/// # Formula
///
/// ```text
/// preview_rand = hex_lower(MD5(BDUSS + PREVIEW_RAND_SALT + str(time)))
/// ```
///
/// Ref: `core.asar @ 1093754`.
pub fn compute_preview_rand(bduss: &str, time: u64) -> String {
    let payload = format!("{bduss}{PREVIEW_RAND_SALT}{time}");
    md5_hex_lower(payload.as_bytes()).as_str().to_owned()
}

/// SHA-1 signature over `thirdticket_secret_key + timestamp + thirdticket_ak` for
/// `POST /rest/2.0/mirror/ticket/thirdcreate`.
///
/// # Formula
///
/// ```text
/// sign = hex_lower(SHA1(thirdticket_secret_key + str(timestamp) + thirdticket_ak))
/// ```
///
/// Ref: `browserengine.dll @ 0x180f21010`.
pub fn compute_third_ticket_sign(
    thirdticket_ak: &str,
    timestamp: u64,
    thirdticket_secret_key: &str,
) -> String {
    let payload = format!("{thirdticket_secret_key}{timestamp}{thirdticket_ak}");
    sha1_hex_lower(payload.as_bytes())
}

/// Salted MD5 signature for `POST /rest/2.0/xpan/fx/product` (`bussid=10`).
///
/// # Formula
///
/// ```text
/// sign = hex_lower(MD5("10" + str(timestamp) + XPAN_FX_SIGN_SALT))
/// ```
///
/// Ref: `browserengine.dll @ 0x180e456d0`.
pub fn compute_xpan_fx_sign(timestamp: u64) -> String {
    let payload = format!("10{timestamp}{XPAN_FX_SIGN_SALT}");
    md5_hex_lower(payload.as_bytes()).as_str().to_owned()
}

/// Salted MD5 signature for `POST /videowall/manage/start`.
///
/// # Formula
///
/// ```text
/// sign = hex_lower(MD5(str(timestamp) + VIDEOWALL_SIGN_SALT))
/// ```
///
/// Ref: `browserengine.dll @ 0x180ecf600`.
pub fn compute_videowall_sign(timestamp: u64) -> String {
    let payload = format!("{timestamp}{VIDEOWALL_SIGN_SALT}");
    md5_hex_lower(payload.as_bytes()).as_str().to_owned()
}

/// Salted MD5 signature for `POST /rest/2.0/dss/collaborativepush?method=report`.
///
/// # Formula
///
/// ```text
/// sign = hex_lower(MD5(device_id + "_" + str(st) + DSS_COLLAB_SIGN_SALT))
/// ```
///
/// Ref: `browserengine.dll @ 0x18065be70`.
pub fn compute_dss_collab_sign(device_id: &str, st: u64) -> String {
    let payload = format!("{device_id}_{st}{DSS_COLLAB_SIGN_SALT}");
    md5_hex_lower(payload.as_bytes()).as_str().to_owned()
}

/// MD5 request signature for Passport `/v2/sapi/*` and `/v3/ucenter/checkusername` form bodies.
///
/// # Formula
///
/// ```text
/// filtered = [(k, v) for (k, v) in sorted_by_key(params) if k != "sign_key"]
/// preimage = join(f"{k}={v}&" for k, v in filtered) + f"sign_key={sign_key}"
/// sig = hex_lower(MD5(preimage))
/// ```
///
/// Ref: `logonbd.dll @ 0x18036f0f0, 0x18037bb40`.
pub fn compute_sapi_sig(pairs: &[(String, String)], sign_key: &str) -> String {
    let mut sorted: Vec<(&str, &str)> = pairs
        .iter()
        .filter(|(k, _)| k != "sign_key")
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    sorted.sort_by_key(|(a, _)| *a);

    let mut preimage = String::new();
    for (k, v) in sorted {
        preimage.push_str(k);
        preimage.push('=');
        preimage.push_str(v);
        preimage.push('&');
    }
    preimage.push_str("sign_key=");
    preimage.push_str(sign_key);
    md5_hex_lower(preimage.as_bytes()).as_str().to_owned()
}

/// Signed request token (`s`) for `GET /rest/2.0/pcs/adv`.
///
/// # Formula
///
/// ```text
/// s = f"{timestamp_ms}:{hex_lower(MD5(sk + str(timestamp_ms) + pid))}"
/// ```
///
/// Ref: `core.asar:2484.js @ 19107`.
pub fn compute_pcs_adv_sign(sk: &str, timestamp_ms: u64, pid: &str) -> String {
    let payload = format!("{sk}{timestamp_ms}{pid}");
    let digest = md5_hex_lower(payload.as_bytes());
    format!("{timestamp_ms}:{digest}")
}

/// Salted MD5 `rand` query parameter for non-Windows `GET /act/api/activityentry`.
///
/// # Formula
///
/// ```text
/// rand = hex_lower(MD5(bduss + PREVIEW_RAND_SALT + str(unix_secs)))
/// ```
///
/// Ref: `core.asar:renderer.js @ 7891578`.
pub fn compute_activity_entry_rand(bduss: &str, unix_secs: u64) -> String {
    let payload = format!("{bduss}{PREVIEW_RAND_SALT}{unix_secs}");
    md5_hex_lower(payload.as_bytes()).as_str().to_owned()
}

/// Salted MD5 `token` form field for `POST /api/taskscore/tasksave`.
///
/// # Formula
///
/// ```text
/// token = hex_lower(MD5(f"{task_id}_{uk}_{desktop_rand}_{unix_secs}_{TASKSCORE_SIGN_SALT}"))
/// ```
///
/// Ref: `core.asar:2842.js @ 2161451`.
pub fn compute_taskscore_token(
    task_id: &str,
    uk: u64,
    desktop_rand: &str,
    unix_secs: u64,
) -> String {
    let payload = format!("{task_id}_{uk}_{desktop_rand}_{unix_secs}_{TASKSCORE_SIGN_SALT}");
    md5_hex_lower(payload.as_bytes()).as_str().to_owned()
}

/// HMAC-SHA1 `sign` form field for `POST /api/report/device` (`util.dll` reporter mode `1`).
///
/// # Formula
///
/// ```text
/// sign = hex_lower(HMAC_SHA1(key=REPORT_DEVICE_HMAC_KEY, msg=f"{clienttype}{channel}{device_id}{timestamp}"))
/// ```
///
/// Ref: `util.dll @ 0x18004ba70, 0x18007d720`.
pub fn compute_report_device_sign(
    clienttype: u8,
    channel: &str,
    device_id: &str,
    timestamp: u64,
) -> String {
    let payload = format!("{clienttype}{channel}{device_id}{timestamp}");
    hmac_sha1_hex_lower(REPORT_DEVICE_HMAC_KEY.as_bytes(), payload.as_bytes())
}

/// Computes exact `bnusdk` chunk size (`INITIAL_UPLOAD_BLOCK_SIZE` doubling while
/// `file_size > block_size * MAX_UPLOAD_PARTS`), `SLICE_MD5_BYTES` `slice-md5`, and
/// IEEE CRC-32 `part_crc32`.
///
/// # Formula
///
/// ```text
/// block_size = 4 MiB
/// while file_size > block_size * 1024:
///     block_size *= 2
/// slice_md5  = hex_lower(MD5(file[0 : min(len, 256 KiB)]))
/// part_crc32 = CRC32_IEEE(chunk_bytes)
/// ```
///
/// Ref: `bnusdk.dll @ 0x18021ded0`.
pub fn compute_upload_chunk_size(file_size: u64) -> u64 {
    let mut block_size = INITIAL_UPLOAD_BLOCK_SIZE;
    while file_size > block_size.saturating_mul(MAX_UPLOAD_PARTS) {
        block_size = block_size.saturating_mul(2);
    }
    block_size
}

/// Compute `slice-md5` (MD5 of the first `min(file.len(), 256 KiB)` bytes).
pub fn compute_slice_md5(file_prefix: &[u8]) -> HexMd5Lower {
    let end = file_prefix.len().min(SLICE_MD5_BYTES);
    md5_hex_lower(&file_prefix[..end])
}

/// Compute IEEE 802.3 CRC-32 (`part_crc32`) for an upload chunk.
pub fn compute_part_crc32(chunk: &[u8]) -> u32 {
    crc32fast::hash(chunk)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_PC_CODE: &str = "A1B2C3D4E5F6478990123456789ABCDE";
    const TEST_BDUSS: &str = "EXAMPLE_BDUSS_VALUE";
    const TEST_UK: u64 = 1_234_567_890;
    const TEST_SIGN_KEY: &str = "example_session_sign_key";
    const TEST_TIME: u64 = 1_700_000_000;

    fn test_devuid() -> DevUid {
        let guid = PcGuid {
            cpu: "0".into(),
            disk: "0".into(),
            mac: "001122334455".into(),
            vol: "1A2B3C4D".into(),
        };
        DevUid::generate(TEST_PC_CODE, &guid).expect("valid pc_code")
    }

    #[test]
    fn test_devuid_vector() {
        let devuid = test_devuid();
        assert_eq!(
            devuid.as_str(),
            "BDIMXV2-O_A1B2C3D4E5F64789901234567AE1AFD8-C_0-D_0-M_001122334455-V_1A2B3C4D"
        );
        assert!(devuid.verify_crc32());
    }

    #[test]
    fn test_rc4_sign_key_vector() {
        let key = decrypt_sign_key(TEST_UK, "r1SUbCg2dx637GoaYd61fmMXwVgR8aXO").unwrap();
        assert_eq!(key, TEST_SIGN_KEY);
    }

    #[test]
    fn test_desktop_rand_rand2_logid_vectors() {
        let devuid = test_devuid();
        assert_eq!(
            sha1_hex_lower(TEST_BDUSS.as_bytes()),
            "2c8117d3d9f8fe559d00cf7c5654f91c0e71f3f9"
        );
        assert_eq!(
            compute_desktop_rand(TEST_BDUSS, TEST_UK, TEST_SIGN_KEY, TEST_TIME, &devuid),
            "fe41e1f626ddd73b6b1a354f4ea5ecbafa8b6c99"
        );
        assert_eq!(
            compute_desktop_rand2(
                TEST_BDUSS,
                TEST_UK,
                TEST_SIGN_KEY,
                TEST_TIME,
                &devuid,
                8,
                "8.11.2.101"
            ),
            "e31df5cc884c567c96cf01334821a2d871e20703"
        );
        assert_eq!(
            compute_logid_encoded(TEST_TIME, 123_456),
            "MTcwMDAwMDAwMCwxMjM0NTY%3D"
        );
    }

    #[test]
    fn test_kernel_rand_vector() {
        let devuid = test_devuid();
        assert_eq!(
            compute_kernel_rand(TEST_BDUSS, TEST_UK, None, TEST_TIME, &devuid),
            "e1d9c7826be9d9bbb033d4db78702ac4b37e3e6b"
        );
    }

    #[test]
    fn test_passport_sig_vector() {
        assert_eq!(
            compute_passport_sig(TEST_BDUSS, "EXAMPLE_PTOKEN", "netdisk"),
            "f848ecf7add9c4ff58342d9b51e3d0fc"
        );
    }

    #[test]
    fn test_preview_rand_vector() {
        assert_eq!(
            compute_preview_rand(TEST_BDUSS, TEST_TIME),
            "64688eac51cf03cd4420d4aa5194f60d"
        );
    }

    #[test]
    fn test_third_ticket_sign_vector() {
        assert_eq!(
            compute_third_ticket_sign("EXAMPLE_AK", TEST_TIME, "EXAMPLE_SECRET"),
            "1d90d02671ba8c9758db09ff579a9bd45f4632cd"
        );
    }

    #[test]
    fn test_xpan_fx_videowall_and_dss_collab_sign_vectors() {
        assert_eq!(
            compute_xpan_fx_sign(TEST_TIME),
            "d5772a4c9081d84c823284ad2e3630f3"
        );
        assert_eq!(
            compute_videowall_sign(TEST_TIME),
            "1435e922b79399b3d2709381d01e049c"
        );
        assert_eq!(
            compute_dss_collab_sign("dev_987654", TEST_TIME),
            "ec96650b3aadd6d65550fe685e5629af"
        );
    }

    #[test]
    fn test_sapi_pcs_adv_and_activity_sign_vectors() {
        let pairs = vec![
            ("tpl".to_owned(), "netdisk".to_owned()),
            ("appid".to_owned(), "1".to_owned()),
            ("sign_key".to_owned(), "ignored".to_owned()),
        ];
        assert_eq!(
            compute_sapi_sig(&pairs, "EXAMPLE_SAPI_KEY"),
            "4653e0a3d340d4dfd45c3442fcf8d4d1"
        );
        assert_eq!(
            compute_pcs_adv_sign("EXAMPLE_SK", 1_700_000_000_000, "10045"),
            "1700000000000:0429841ae9b929df17c6ab8124c7e837"
        );
        assert_eq!(
            compute_activity_entry_rand(TEST_BDUSS, TEST_TIME),
            "64688eac51cf03cd4420d4aa5194f60d"
        );
        assert_eq!(
            compute_taskscore_token("task_1", TEST_UK, "RAND_HEX", TEST_TIME),
            "64a093fa249a7b3ae43634229cc44e50"
        );
    }

    #[test]
    fn test_hmac_sha1_rfc2202_vector() {
        assert_eq!(
            hmac_sha1_hex_lower(b"Jefe", b"what do ya want for nothing?"),
            "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"
        );
    }

    #[test]
    fn test_report_device_sign_vector() {
        assert_eq!(
            compute_report_device_sign(
                8,
                "Windows_10.0.22631_Uniyunguanjia_netdisk_00000000000000000000000040000001",
                "BDIMXV2-O_A1B2C3D4E5F64789901234567AE1AFD8-C_0-D_0-M_001122334455-V_1A2B3C4D",
                TEST_TIME,
            ),
            "4e2c95073adcbf2c21ac759865c32644af96a2eb"
        );
    }

    #[test]
    fn test_upload_chunk_sizing() {
        const MIB: u64 = 1024 * 1024;
        const GIB: u64 = 1024 * MIB;
        assert_eq!(compute_upload_chunk_size(100 * MIB), 4 * MIB);
        assert_eq!(compute_upload_chunk_size(4 * GIB), 4 * MIB);
        assert_eq!(compute_upload_chunk_size(4 * GIB + 1), 8 * MIB);
        assert_eq!(compute_upload_chunk_size(8 * GIB), 8 * MIB);
        assert_eq!(compute_upload_chunk_size(8 * GIB + 1), 16 * MIB);
        assert_eq!(compute_upload_chunk_size(16 * GIB + 1), 32 * MIB);
    }
}
