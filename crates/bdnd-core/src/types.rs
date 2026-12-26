//! Strongly typed domain values and wire-encoding helpers.
//!
//! These types replace ambiguous placeholders such as `<enc_kw>`, `<enc_path>`, `<md5>`, or
//! `<json_array>` with explicit validation and wire-encoding rules.

use crate::error::{Error, Result};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fmt;

fn parse_i64_value(value: serde_json::Value) -> std::result::Result<i64, String> {
    match value {
        serde_json::Value::Number(n) => n
            .as_i64()
            .ok_or_else(|| format!("expected i64 number, got {n}")),
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Ok(0)
            } else {
                trimmed
                    .parse::<i64>()
                    .map_err(|e| format!("invalid integer `{s}`: {e}"))
            }
        }
        serde_json::Value::Null => Ok(0),
        other => Err(format!("expected integer or numeric string, got {other}")),
    }
}

pub(crate) fn deserialize_i64_or_string<'de, D>(
    deserializer: D,
) -> std::result::Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    parse_i64_value(value).map_err(serde::de::Error::custom)
}

pub(crate) fn deserialize_opt_i64_or_string<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<i64>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(value) => parse_i64_value(value)
            .map(Some)
            .map_err(serde::de::Error::custom),
    }
}

pub(crate) fn deserialize_u64_or_string_or_null<'de, D>(
    deserializer: D,
) -> std::result::Result<u64, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        None | Some(serde_json::Value::Null) => Ok(0),
        Some(serde_json::Value::Number(n)) => n
            .as_u64()
            .ok_or_else(|| serde::de::Error::custom(format!("expected u64 number, got {n}"))),
        Some(serde_json::Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Ok(0)
            } else {
                trimmed
                    .parse::<u64>()
                    .map_err(|e| serde::de::Error::custom(format!("invalid u64 `{s}`: {e}")))
            }
        }
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected u64, numeric string, or null, got {other}"
        ))),
    }
}

pub(crate) fn deserialize_i32_or_string_or_null<'de, D>(
    deserializer: D,
) -> std::result::Result<i32, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        None | Some(serde_json::Value::Null) => Ok(0),
        Some(value) => {
            let v = parse_i64_value(value).map_err(serde::de::Error::custom)?;
            i32::try_from(v).map_err(|_| serde::de::Error::custom(format!("i32 overflow: {v}")))
        }
    }
}

pub(crate) fn deserialize_string_or_null<'de, D>(
    deserializer: D,
) -> std::result::Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<String>::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

pub(crate) fn deserialize_opt_string_or_number<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(s)) => Ok(Some(s)),
        Some(serde_json::Value::Number(n)) => Ok(Some(n.to_string())),
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected string, number, or null, got {other}"
        ))),
    }
}

pub(crate) fn deserialize_vec_or_null<'de, D, T>(
    deserializer: D,
) -> std::result::Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let opt = Option::<Vec<T>>::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

pub(crate) fn deserialize_vec_or_map_values_or_null<'de, D>(
    deserializer: D,
) -> std::result::Result<Vec<serde_json::Value>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        None | Some(serde_json::Value::Null) => Ok(Vec::new()),
        Some(serde_json::Value::Array(arr)) => Ok(arr),
        Some(serde_json::Value::Object(map)) => {
            let mut out = Vec::with_capacity(map.len());
            for (k, v) in map {
                match v {
                    serde_json::Value::Object(mut obj) => {
                        if !obj.contains_key("path") {
                            obj.insert("path".to_owned(), serde_json::Value::String(k));
                        }
                        out.push(serde_json::Value::Object(obj));
                    }
                    other => out.push(other),
                }
            }
            Ok(out)
        }
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected array, object, or null, got {other}"
        ))),
    }
}

fn parse_u64_value(value: serde_json::Value) -> std::result::Result<Option<u64>, String> {
    match value {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::Number(n) => n
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("expected u64 number, got {n}")),
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                trimmed
                    .parse::<u64>()
                    .map(Some)
                    .map_err(|e| format!("invalid u64 `{s}`: {e}"))
            }
        }
        other => Err(format!(
            "expected u64, numeric string, or null, got {other}"
        )),
    }
}

pub(crate) fn deserialize_opt_u64_or_string<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<u64>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        None => Ok(None),
        Some(v) => parse_u64_value(v).map_err(serde::de::Error::custom),
    }
}

pub(crate) fn deserialize_opt_u32_or_string<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = deserialize_opt_u64_or_string(deserializer)?;
    match opt {
        None => Ok(None),
        Some(v) => u32::try_from(v)
            .map(Some)
            .map_err(|_| serde::de::Error::custom(format!("u32 overflow: {v}"))),
    }
}

pub(crate) fn deserialize_opt_u8_or_string<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<u8>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = deserialize_opt_u64_or_string(deserializer)?;
    match opt {
        None => Ok(None),
        Some(v) => u8::try_from(v)
            .map(Some)
            .map_err(|_| serde::de::Error::custom(format!("u8 overflow: {v}"))),
    }
}

pub(crate) fn deserialize_opt_usize_or_string<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<usize>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = deserialize_opt_u64_or_string(deserializer)?;
    match opt {
        None => Ok(None),
        Some(v) => usize::try_from(v)
            .map(Some)
            .map_err(|_| serde::de::Error::custom(format!("usize overflow: {v}"))),
    }
}

pub(crate) fn deserialize_u16_or_string_or_null<'de, D>(
    deserializer: D,
) -> std::result::Result<u16, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = deserialize_opt_u64_or_string(deserializer)?;
    match opt {
        None => Ok(0),
        Some(v) => {
            u16::try_from(v).map_err(|_| serde::de::Error::custom(format!("u16 overflow: {v}")))
        }
    }
}

pub(crate) fn deserialize_u8_or_string_or_null<'de, D>(
    deserializer: D,
) -> std::result::Result<u8, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = deserialize_opt_u64_or_string(deserializer)?;
    match opt {
        None => Ok(0),
        Some(v) => {
            u8::try_from(v).map_err(|_| serde::de::Error::custom(format!("u8 overflow: {v}")))
        }
    }
}

pub(crate) fn deserialize_bool_or_int_or_null<'de, D>(
    deserializer: D,
) -> std::result::Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        None | Some(serde_json::Value::Null) => Ok(false),
        Some(serde_json::Value::Bool(b)) => Ok(b),
        Some(serde_json::Value::Number(n)) => Ok(n.as_i64().unwrap_or(0) != 0),
        Some(serde_json::Value::String(s)) => {
            let t = s.trim();
            Ok(matches!(t, "1" | "true" | "TRUE" | "True"))
        }
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected bool, int, string, or null, got {other}"
        ))),
    }
}

pub(crate) fn deserialize_u32_vec_or_null<'de, D>(
    deserializer: D,
) -> std::result::Result<Vec<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<Vec<serde_json::Value>>::deserialize(deserializer)?;
    let Some(items) = opt else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if let Some(v) = parse_u64_value(item).map_err(serde::de::Error::custom)? {
            let n = u32::try_from(v)
                .map_err(|_| serde::de::Error::custom(format!("u32 overflow: {v}")))?;
            out.push(n);
        }
    }
    Ok(out)
}

pub(crate) fn deserialize_string_map_or_empty_seq_or_null<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<HashMap<String, String>>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Array(arr)) if arr.is_empty() => Ok(Some(HashMap::new())),
        Some(serde_json::Value::Object(map)) => {
            let mut out = HashMap::with_capacity(map.len());
            for (k, v) in map {
                let s = match v {
                    serde_json::Value::String(s) => s,
                    serde_json::Value::Number(n) => n.to_string(),
                    serde_json::Value::Bool(b) => b.to_string(),
                    serde_json::Value::Null => String::new(),
                    other => other.to_string(),
                };
                out.insert(k, s);
            }
            Ok(Some(out))
        }
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected string map, empty array, or null, got {other}"
        ))),
    }
}

pub(crate) fn deserialize_value_map_or_empty_seq_or_null<'de, D>(
    deserializer: D,
) -> std::result::Result<BTreeMap<String, serde_json::Value>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        None | Some(serde_json::Value::Null) => Ok(BTreeMap::new()),
        Some(serde_json::Value::Array(arr)) if arr.is_empty() => Ok(BTreeMap::new()),
        Some(serde_json::Value::Object(map)) => Ok(map.into_iter().collect()),
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected object map, empty array, or null, got {other}"
        ))),
    }
}

pub(crate) fn deserialize_opt_string_vec_or_json_string<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<Vec<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    let extract_vec = |arr: Vec<serde_json::Value>| -> Vec<String> {
        arr.into_iter()
            .filter_map(|item| match item {
                serde_json::Value::String(s) => Some(s),
                serde_json::Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .collect()
    };
    match opt {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Array(arr)) => Ok(Some(extract_vec(arr))),
        Some(serde_json::Value::String(raw)) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            let parsed: serde_json::Value =
                serde_json::from_str(trimmed).map_err(serde::de::Error::custom)?;
            match parsed {
                serde_json::Value::Array(arr) => Ok(Some(extract_vec(arr))),
                serde_json::Value::Null => Ok(None),
                other => Err(serde::de::Error::custom(format!(
                    "expected JSON array string for string vec, got {other}"
                ))),
            }
        }
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected string array, JSON array string, or null, got {other}"
        ))),
    }
}

/// Percent-decode a string once (leaving invalid `%` sequences intact) so server-supplied
/// pre-encoded tokens like `randsk`/`sekey` are not double-encoded when added to query params.
pub(crate) fn percent_decode_once(input: &str) -> String {
    percent_encoding::percent_decode_str(input)
        .decode_utf8_lossy()
        .into_owned()
}

/// RFC 3986 unreserved character set (`ALPHA / DIGIT / "-" / "." / "_" / "~"`).
///
/// Everything outside this set is percent-encoded as `%XX` (uppercase hex) over UTF-8 bytes.
pub const RFC3986_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// Percent-encode a UTF-8 string using RFC 3986 unreserved characters (`space` → `%20`, `/` → `%2F`).
///
/// This is the exact encoding used for query values such as search keywords (`key`), remote paths
/// (`dir`, `path`), and `logid`.
pub fn percent_encode_utf8(input: &str) -> String {
    utf8_percent_encode(input, RFC3986_ENCODE_SET).to_string()
}

/// Absolute POSIX path inside Baidu Netdisk (always starts with `/`, no NUL bytes),
/// RFC 3986 percent-encoded in query/form fields.
///
/// # Example
///
/// ```text
/// /My Docs/2026 report.pdf -> %2FMy%20Docs%2F2026%20report.pdf
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RemotePath(String);

impl RemotePath {
    /// Construct and validate an absolute Baidu Netdisk path.
    pub fn new(path: impl Into<String>) -> Result<Self> {
        let path = path.into();
        if !path.starts_with('/') || path.contains('\0') {
            return Err(Error::InvalidRemotePath(path));
        }
        Ok(Self(path))
    }

    /// Root directory `"/"`.
    pub fn root() -> Self {
        Self("/".to_owned())
    }

    /// Raw unencoded UTF-8 path (e.g. `"/My Docs"`).
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// RFC 3986 percent-encoded representation (e.g. `"%2FMy%20Docs"`).
    pub fn to_percent_encoded(&self) -> String {
        percent_encode_utf8(&self.0)
    }
}

impl fmt::Display for RemotePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Exactly 32 lowercase ASCII hexadecimal MD5 digits (`[0-9a-f]{32}`).
///
/// # Example
///
/// ```text
/// 16 raw MD5 bytes -> d41d8cd98f00b204e9800998ecf8427e
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HexMd5Lower(String);

impl HexMd5Lower {
    /// Validate and normalize an MD5 hex string into lowercase.
    pub fn new(md5: impl Into<String>) -> Result<Self> {
        let normalized = md5.into().to_ascii_lowercase();
        if normalized.len() != 32
            || !normalized
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(Error::InvalidMd5(normalized));
        }
        Ok(Self(normalized))
    }

    /// Format a 16-byte raw MD5 digest as lowercase hex.
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(hex::encode(bytes))
    }

    /// Borrow the 32-char lowercase hex string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HexMd5Lower {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Wrapper for parameters transmitted as a JSON-encoded string inside a URL query parameter or
/// `application/x-www-form-urlencoded` field (e.g. `block_list`, `filelist`, `fid_list`, `fields`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonString<T>(pub T);

impl<T: Serialize> JsonString<T> {
    /// Serialize the inner value to a compact JSON string.
    pub fn to_json_string(&self) -> Result<String> {
        Ok(serde_json::to_string(&self.0)?)
    }
}

/// Baidu Netdisk numeric `app_id` / `appid` values across subsystems.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u64)]
pub enum AppId {
    /// Personal Baidu Netdisk application ID (`app_id=250528`).
    ///
    /// Ref: `browserengine.dll @ 0x181842d24, kernel.dll @ 0x180764450`.
    Personal = 250_528,
    /// Enterprise Netdisk (`mid_enterprise_v2`) application ID (`app_id=24029990`).
    ///
    /// Ref: `browserengine.dll @ 0x181842d30`.
    Enterprise = 24_029_990,
    /// OSTP / multi-user shared space (`mid_mucw`) application ID (`app_id=118511220`).
    OstpSharedSpace = 118_511_220,
    /// DSS Push & remote command channel `appid=1981342`.
    DssPush = 1_981_342,
    /// Ticket & combo subsystem app ID (`tkappid=10000`).
    Ticket = 10_000,
}

impl AppId {
    /// Numeric value as `u64`.
    pub const fn as_u64(self) -> u64 {
        self as u64
    }

    /// Decimal ASCII representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Personal => "250528",
            Self::Enterprise => "24029990",
            Self::OstpSharedSpace => "118511220",
            Self::DssPush => "1981342",
            Self::Ticket => "10000",
        }
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Desktop client platform type (`clienttype` query parameter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
/// Ref: `core.asar @ 78886250`.
#[repr(u8)]
pub enum ClientType {
    /// Windows PC desktop (`clienttype=8`).
    Windows = 8,
    /// macOS desktop (`clienttype=21`).
    MacOs = 21,
    /// Linux / UOS / `LoongArch` / OHOS desktop (`clienttype=35`).
    Linux = 35,
}

impl ClientType {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl fmt::Display for ClientType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u8())
    }
}

/// Desktop platform identifier used in `channel` and `User-Agent`.
///
/// Ref: `core.asar @ 78885400`, `78886060`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Platform {
    /// Windows desktop (`clienttype=8`).
    Windows,
    /// macOS desktop (`clienttype=21`).
    Mac,
    /// Linux `x86_64` desktop (`clienttype=35`).
    Linux,
    /// Linux `aarch64` desktop (`clienttype=35`).
    LinuxAarch64,
    /// Linux `LoongArch64` desktop (`clienttype=35`).
    LinuxLoong64,
    /// Linux `MIPS64EL` desktop (`clienttype=35`).
    LinuxMips64el,
}

impl Platform {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Mac => "Mac",
            Self::Linux => "Linux",
            Self::LinuxAarch64 => "Linux-aarch64",
            Self::LinuxLoong64 => "Linux-loong64",
            Self::LinuxMips64el => "Linux-mips64el",
        }
    }

    pub const fn client_type(self) -> ClientType {
        match self {
            Self::Windows => ClientType::Windows,
            Self::Mac => ClientType::MacOs,
            Self::Linux | Self::LinuxAarch64 | Self::LinuxLoong64 | Self::LinuxMips64el => {
                ClientType::Linux
            }
        }
    }

    pub const fn default_channel_id(self) -> &'static str {
        match self {
            Self::Windows => "00000000000000000000000040000001",
            Self::Mac => "1099a",
            Self::Linux | Self::LinuxAarch64 | Self::LinuxMips64el => "00000000",
            Self::LinuxLoong64 => "00000011",
        }
    }

    /// Product suffix appended to `User-Agent` headers (`core.asar @ 78886361`).
    pub const fn product_tag(self) -> &'static str {
        match self {
            Self::Windows => "WindowsBaiduYunGuanJia",
            Self::Mac
            | Self::Linux
            | Self::LinuxAarch64
            | Self::LinuxLoong64
            | Self::LinuxMips64el => "UniBaiduYunGuanJia",
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// User membership tier (`vip` / `vip_flag` / `vip_type`).
///
/// Computed from `GET /rest/2.0/membership/user?method=query`.
/// Ref: `core.asar @ 2217878`, `78755100`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum VipType {
    /// Non-VIP user (`0`).
    #[default]
    Normal = 0,
    /// Standard VIP (`1`, `vip_member` active).
    Vip = 1,
    /// Super VIP (`2`, `svip_member` active).
    Svip = 2,
}

impl VipType {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl fmt::Display for VipType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u8())
    }
}

/// Privilege/ticket category enum for `/rest/2.0/membership/priviledge` & `privilege`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum PrivilegeType {
    /// Download acceleration ticket category (`type=16`, `0x10`) for `/rest/2.0/membership/priviledge`.
    ///
    /// Ref: `browserengine.dll @ 0x18092b3c0`.
    DownloadSpeedup = 16,
    /// Video playback / HD privilege category (`type=28`) for `/rest/2.0/membership/privilege`.
    VideoPlayback = 28,
}

impl PrivilegeType {
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

impl fmt::Display for PrivilegeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u32())
    }
}

/// File category enum used by `/api/categorylist`, `/api/search`, and `FileMeta.category`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum FileCategory {
    /// Video files (`1`).
    Video = 1,
    /// Audio files (`2`).
    Audio = 2,
    /// Image files (`3`).
    Image = 3,
    /// Documents (`4`).
    Document = 4,
    /// Applications / installers (`5`).
    Application = 5,
    /// Other files (`6`).
    Other = 6,
    /// `BitTorrent` `.torrent` files (`7`).
    BitTorrent = 7,
}

impl FileCategory {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl fmt::Display for FileCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u8())
    }
}

/// Directory listing sort order (`/api/list`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SortOrder {
    /// Sort alphabetically by filename (`"name"`).
    #[default]
    Name,
    /// Sort by modification timestamp (`"time"`).
    Time,
    /// Sort by file size in bytes (`"size"`).
    Size,
}

impl SortOrder {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Time => "time",
            Self::Size => "size",
        }
    }
}

impl fmt::Display for SortOrder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Duplicate filename resolution strategy (`rtype`) for upload endpoints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum UploadRtype {
    /// Fail if a file already exists at the target path (`0`).
    Fail = 0,
    /// Auto-rename if a file exists (`1`, desktop default).
    #[default]
    Rename = 1,
    /// Auto-rename only when `block_list` differs (`2`).
    RenameOnDiff = 2,
    /// Overwrite existing file (`3`).
    Overwrite = 3,
}

impl UploadRtype {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl fmt::Display for UploadRtype {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u8())
    }
}

/// Share link expiration window in days (`/share/set`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u16)]
pub enum SharePeriod {
    /// Permanent (`0`).
    Permanent = 0,
    /// 1 day (`1`).
    OneDay = 1,
    /// 7 days (`7`).
    #[default]
    SevenDays = 7,
    /// 30 days (`30`).
    ThirtyDays = 30,
}

impl SharePeriod {
    pub const fn as_u16(self) -> u16 {
        self as u16
    }
}

impl fmt::Display for SharePeriod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u16())
    }
}

/// Duplicate filename conflict policy (`ondup`) used by filemanager, transfer, revision, and OSTP APIs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OnDup {
    /// Fail when a conflicting file exists (`"fail"`).
    Fail,
    /// Create a renamed copy on conflict (`"newcopy"`).
    #[default]
    NewCopy,
    /// Overwrite the existing file (`"overwrite"`).
    Overwrite,
    /// Skip conflicting entries (`"skip"`).
    Skip,
}

impl OnDup {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fail => "fail",
            Self::NewCopy => "newcopy",
            Self::Overwrite => "overwrite",
            Self::Skip => "skip",
        }
    }
}

impl fmt::Display for OnDup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Execution mode (`async`) for batch filemanager, share transfer, and recycle bin operations.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum AsyncMode {
    /// Execute synchronously and wait for immediate completion (`0`).
    Sync = 0,
    /// Execute synchronously for small batches or asynchronously for larger ones (`1`).
    Adaptive = 1,
    /// Execute asynchronously and return a pollable `taskid` (`2`).
    #[default]
    Async = 2,
}

impl AsyncMode {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl fmt::Display for AsyncMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u8())
    }
}

/// Sort direction flag (`0` = ascending, `1` = descending).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum SortDirection {
    /// Ascending order (`0`).
    #[default]
    Asc = 0,
    /// Descending order (`1`).
    Desc = 1,
}

impl SortDirection {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl fmt::Display for SortDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u8())
    }
}

/// Generic Baidu Netdisk JSON response envelope for endpoints whose dynamic response fields are
/// captured in `extra`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GenericPanResponse {
    /// API status code (`0` = success; non-zero = error code).
    #[serde(
        default,
        alias = "error_code",
        alias = "err_no",
        deserialize_with = "deserialize_i64_or_string"
    )]
    pub errno: i64,
    /// Optional human-readable error message when `errno != 0`.
    #[serde(default, alias = "error_msg", alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Server-assigned trace/request identifier (`request_id`).
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Endpoint-specific dynamic fields returned alongside the standard envelope.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response descriptor for binary/media streaming endpoints (`method=download`, `method=streaming`,
/// thumbnails).
///
/// On HTTP `200`/`206` (or `302` redirect to CDN), the response body is a raw binary/media byte
/// stream rather than JSON; on error, PCS returns a JSON error envelope containing `error_code`
/// and `error_msg`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BinaryStreamResponse {
    /// PCS error code returned as JSON when the binary download/stream fails (`0` or absent on success).
    #[serde(
        default,
        alias = "errno",
        deserialize_with = "deserialize_opt_i64_or_string"
    )]
    pub error_code: Option<i64>,
    /// PCS error message returned as JSON on failure.
    #[serde(default, alias = "errmsg")]
    pub error_msg: Option<String>,
    /// Server request trace ID (`request_id`) returned in JSON error responses.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional error or metadata fields if the server returned JSON instead of raw bytes.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Common Baidu `pan.baidu.com` response envelope (`errno` + optional `request_id`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanEnvelope<T> {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Optional error message when `errno != 0`.
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Flattened endpoint-specific response payload.
    #[serde(flatten)]
    pub payload: T,
}

impl<T> PanEnvelope<T> {
    /// Convert into `Result<T>`, failing with [`Error::Api`] when `errno != 0`.
    pub fn into_result(self) -> Result<T> {
        if self.errno == 0 {
            Ok(self.payload)
        } else {
            Err(Error::Api {
                code: self.errno,
                message: self
                    .errmsg
                    .unwrap_or_else(|| format!("pan api errno {}", self.errno)),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::deserialize_vec_or_map_values_or_null;
    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    struct Wrapper {
        #[serde(default, deserialize_with = "deserialize_vec_or_map_values_or_null")]
        entries: Vec<serde_json::Value>,
    }

    #[test]
    fn vec_or_map_values_handles_null_seq_and_path_map() {
        let w_null: Wrapper = serde_json::from_str(r#"{"entries":null}"#).unwrap();
        assert!(w_null.entries.is_empty());

        let w_empty: Wrapper = serde_json::from_str(r#"{"entries":[]}"#).unwrap();
        assert!(w_empty.entries.is_empty());

        let w_seq: Wrapper =
            serde_json::from_str(r#"{"entries":[{"path":"/a.txt","size":1}]}"#).unwrap();
        assert_eq!(w_seq.entries.len(), 1);
        assert_eq!(w_seq.entries[0]["path"], "/a.txt");

        let w_map: Wrapper = serde_json::from_str(
            r#"{"entries":{"/from_key.txt":{"size":2},"/kept.txt":{"path":"/embedded.txt","size":3}}}"#,
        )
        .unwrap();
        assert_eq!(w_map.entries.len(), 2);
        let paths: Vec<&str> = w_map
            .entries
            .iter()
            .filter_map(|v| v["path"].as_str())
            .collect();
        assert!(paths.contains(&"/from_key.txt"));
        assert!(paths.contains(&"/embedded.txt"));
    }
}
