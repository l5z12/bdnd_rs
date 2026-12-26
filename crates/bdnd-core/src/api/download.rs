//! PCS download URL location (`locatedownload` v4.0) with optional transit encryption metadata.
//!
//! # Workflow: PCS Multi-Range Download (+ Optional Transit Decryption)
//!
//! Locate CDN URLs via `kernel_rand` and stream `2 MiB` aligned byte ranges.
//!
//! 1. **Locate CDN URLs** ([`LocateDownload`]): GET `locatedownload` (`ver=4.0`, `eck=0|1`). Check `url.encrypt`, `encrypt_key`, and `slice_size`. Produces: `cdn_url`, `encrypt_key`.
//! 2. **Fetch 2 MiB Aligned Ranges**: GET `cdn_url` with P2SP kernel `User-Agent` and `Range: bytes=<start>-<end>` (preserving headers on 302). Produces: `bytes`.
//! 3. **Decrypt Slices (if encrypt == 1)**: Align offset to `slice_size`, derive per-slice raw SHA-256 key/IV, and decrypt via AES-CTR/CBC/CFB. Produces: `plaintext`.

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::transit::EncryptKey;
use crate::types::{
    AppId, BinaryStreamResponse, RemotePath, VipType, deserialize_i32_or_string_or_null,
    deserialize_opt_i64_or_string, deserialize_opt_u8_or_string, deserialize_opt_u32_or_string,
    deserialize_opt_u64_or_string, deserialize_opt_usize_or_string,
    deserialize_u8_or_string_or_null, deserialize_vec_or_null,
};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Resolves ranked CDN download URLs and optional per-slice AES `encrypt_key`/`slice_size`.
///
/// Automatically appends the PCS kernel query suffix (`kernel_rand`). When `urls[].encrypt == 1`,
/// decrypt slices using [`crate::transit::TransitDecryptor::derive_slice_key_iv`].
///
/// Ref: `kernel.dll @ 0x180764450, 0x1807664b0, 0x1807554e0`.
///
/// # Responses
/// - `0`: Success - returns ranked `urls[]`, optional `bakurls[]`, `encrypt_key`, `encrypt_key_list`, `slice_size`, and tuning hints.
/// - `4xx/5xx`: Request or upstream edge error; retry or fall back to backup URLs.
/// - `!= 0`: PCS `error_code`: server error response describing why URL location failed.
///
/// # Example
/// ```ignore
/// let loc = client.execute(&download::LocateDownload::personal(path, 1)).await?;
/// ```
///
/// # See also
/// - [`crate::crypto::compute_kernel_rand`]
/// - [`crate::transit::TransitDecryptor::derive_slice_key_iv`]
#[derive(Debug, Clone)]
pub struct LocateDownload {
    /// Personal/Enterprise/OSTP `app_id`.
    pub app_id: AppId,
    /// Remote file path.
    pub path: RemotePath,
    /// `1`=enable transit slice encryption (`TransitDecryptor`), `0`=plaintext CDN.
    pub eck: u8,
    /// HTTPS locate flag (`0` default).
    pub ehps: u8,
    /// Account membership tier (`0`=normal, `1`=VIP, `2`=SVIP).
    pub vip: VipType,
    /// P2P/proxy mode flag (`0` default).
    pub open_pflag: u8,
    /// Optional target file size in bytes (`dsize`) sent by P2SP kernel when known.
    pub dsize: Option<u64>,
}

impl LocateDownload {
    pub fn personal(path: RemotePath, eck: u8) -> Self {
        Self {
            app_id: AppId::Personal,
            path,
            eck,
            ehps: 0,
            vip: VipType::Normal,
            open_pflag: 0,
            dsize: None,
        }
    }
}

/// Single CDN URL entry returned by [`LocateDownload`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocateDownloadUrl {
    /// Signed CDN download URL (preserve `User-Agent` and `Range` across `302` redirects).
    pub url: String,
    /// Server-assigned priority rank (lower is preferred).
    #[serde(default, deserialize_with = "deserialize_i32_or_string_or_null")]
    pub rank: i32,
    /// `1` if the byte stream is per-slice AES encrypted (see [`crate::transit::TransitDecryptor`]).
    #[serde(default, deserialize_with = "deserialize_u8_or_string_or_null")]
    pub encrypt: u8,
}

/// Response payload from [`LocateDownload`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocateDownloadResponse {
    /// Optional PCS error code (`0` or absent on success).
    #[serde(
        default,
        alias = "errno",
        deserialize_with = "deserialize_opt_i64_or_string"
    )]
    pub error_code: Option<i64>,
    /// Optional PCS error message when `locatedownload` fails.
    #[serde(default, alias = "errmsg")]
    pub error_msg: Option<String>,
    /// Ranked primary CDN download URLs.
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub urls: Vec<LocateDownloadUrl>,
    /// Backup CDN download URLs (append `&antdown=ssl` for SSL backup downloads when used).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub bakurls: Vec<LocateDownloadUrl>,
    /// Optional per-slice AES encryption key metadata (`eck=1`), containing `key`, `algorithm_iv`, `algorithm_mode`, `slice_size`, `algorithm_bit`, `padding`, and `version`.
    #[serde(default)]
    pub encrypt_key: Option<EncryptKey>,
    /// Optional multi-key list for slice decryption; entries include `key_index` alongside the same cipher fields as `encrypt_key`.
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub encrypt_key_list: Vec<EncryptKey>,
    /// Slice alignment boundary in bytes (typically `262144` = 256 KiB).
    #[serde(default, deserialize_with = "deserialize_opt_usize_or_string")]
    pub slice_size: Option<usize>,
    /// Caller's public IP address observed by the PCS edge server.
    #[serde(default)]
    pub client_ip: Option<String>,
    /// Server-provided download rate hint (`-1` when unset/unlimited; `kernel.dll @ 0x1807554e0`).
    #[serde(default, deserialize_with = "deserialize_opt_i64_or_string")]
    pub sl: Option<i64>,
    /// Recommended concurrent HTTP connection count.
    #[serde(default, deserialize_with = "deserialize_opt_u32_or_string")]
    pub max_conn: Option<u32>,
    /// Server-provided URL ranking and retry tuning object (includes `max_continuous_failure` and `bak_rank_slice_num`).
    #[serde(default)]
    pub rank_param: Option<serde_json::Value>,
    /// Fallback/secondary download speed limit hint (`-1` when unset/unlimited; `kernel.dll @ 0x1807554e0`).
    #[serde(default, deserialize_with = "deserialize_opt_i64_or_string")]
    pub fsl: Option<i64>,
    /// Rate-restriction ratio (`-1` when unset; `kernel.dll @ 0x1807554e0`).
    #[serde(default, deserialize_with = "deserialize_opt_i64_or_string")]
    pub sr: Option<i64>,
    /// Minimum CDN request timeout hint.
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub min_timeout: Option<u64>,
    /// Maximum CDN request timeout hint.
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub max_timeout: Option<u64>,
    /// Server Unix timestamp.
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub timestamp: Option<u64>,
    /// Enterprise organization-scoped P2P flag (`0` when absent).
    #[serde(default, deserialize_with = "deserialize_opt_u8_or_string")]
    pub cid_p2p: Option<u8>,
}

impl Endpoint for LocateDownload {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PcsKernel;
    const PATH: &'static str = "/rest/2.0/pcs/file";
    type Response = LocateDownloadResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("path", &self.path)
            .push("app_id", self.app_id)
            .push("method", "locatedownload")
            .push("check_blue", 1)
            .push("es", 1)
            .push("esl", 1)
            .push("ant", 1)
            .push("ver", "4.0")
            .push("dtype", 1)
            .push("err_ver", "1.0")
            .push("ehps", self.ehps)
            .push("eck", self.eck)
            .push("vip", self.vip)
            .push("open_pflag", self.open_pflag)
            .push_opt("dsize", self.dsize);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/x-www-form-urlencoded",
            bytes: b" ".to_vec(),
        })
    }
}

/// Generates or fetches a scaled thumbnail image on `pcsdata.baidu.com`.
///
/// Returns raw JPEG/PNG image bytes on HTTP `200`, or a JSON PCS error envelope on failure.
/// Desktop callers request `app_id=250528`, `method=generate`, `ec=1`, `quality=80`, and
/// `width`/`height` of `144` (grid) or `1600` (preview); enterprise callers additionally send
/// `product_type=enterprisespace&cid=<cid>` (`app_id=24029990` when `cid > 0`).
///
/// Ref: `browserengine.dll @ 0x180942b20, core.asar::renderer.js @ 8238702, 8377996, video_player.asar::renderer.js @ 1653381`.
///
/// # Responses
/// - `0`: HTTP `200` / `errno: 0`: raw scaled thumbnail image bytes (`image/jpeg` or `image/png`).
/// - `400/404`: Or `errno: -9`: invalid request, missing thumbnail, or error page response.
/// - `403`: Or `error_code: 31045`: authentication or access denied.
/// - `31066`: File does not exist or thumbnail cannot be generated.
#[derive(Debug, Clone)]
pub struct PcsThumbnailGenerate {
    /// Subsystem application ID (`Personal` or `Enterprise`).
    pub app_id: AppId,
    /// Remote file path.
    pub path: RemotePath,
    /// JPEG output quality (1–100; desktop callers pass `80`).
    pub quality: u32,
    /// Requested thumbnail height in pixels (`144` grid, `1600` preview).
    pub height: u32,
    /// Requested thumbnail width in pixels (`144` grid, `1600` preview).
    pub width: u32,
    /// Optional enterprise organization ID.
    pub cid: Option<String>,
}

/// Response payload from [`PcsThumbnailGenerate`] when returning a JSON error envelope.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcsThumbnailGenerateResponse {
    /// PCS error code returned as JSON when thumbnail generation fails (`error_code`).
    #[serde(default, alias = "errno")]
    pub error_code: Option<i64>,
    /// Human-readable PCS error message returned as JSON on failure (`error_msg`).
    #[serde(default, alias = "errmsg")]
    pub error_msg: Option<String>,
    /// Additional PCS JSON error fields when thumbnail generation fails.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for PcsThumbnailGenerate {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PcsKernel;
    const PATH: &'static str = "/rest/2.0/pcs/thumbnail";
    type Response = PcsThumbnailGenerateResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://pcsdata.baidu.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", self.app_id)
            .push("method", "generate")
            .push("ec", 1)
            .push("path", &self.path)
            .push("quality", self.quality)
            .push("height", self.height)
            .push("width", self.width)
            .push_opt("cid", self.cid.as_deref());
        Ok(query.into_vec())
    }
}

/// Direct PCS file download request (`method=download`).
///
/// Fallback direct stream endpoint that returns raw file bytes
/// (or a `302` redirect to a CDN edge) on HTTP `200`/`206`, or a JSON PCS error on failure.
///
/// `util.dll` (`PanDownloadManager::get_download_url`) sends `fslimit=0` with `app_id=250528`.
/// `EntBaiduNetdiskImageViewer.exe` sends `app_id=24029990`, `fslimit=0`, `cid`, and
/// `product_type=enterprisespace` against `https://d.pcs.baidu.com/rest/2.0/pcs/file`.
///
/// Ref: `kernel.dll @ 0x180769b80, browserengine.dll @ 0x181843dc0, util.dll @ 0x18004de10, EntBaiduNetdiskImageViewer.exe @ 0x140026440`.
///
/// # Responses
/// - `200/206`: Raw binary file bytes (supports `Range: bytes=<start>-<end>`).
/// - `302`: Redirect to signed CDN edge URL (preserve `User-Agent` and `Range`).
/// - `31066`: Target file does not exist.
#[derive(Debug, Clone)]
pub struct PcsFileDownload {
    /// Subsystem application ID.
    pub app_id: AppId,
    /// Remote file path to stream.
    pub path: RemotePath,
    /// Account membership tier (`0`=normal, `1`=VIP, `2`=SVIP).
    pub vip: VipType,
    /// P2P/proxy flag (`0` default).
    pub open_pflag: u8,
    /// Optional speed-limit bypass/control flag (`fslimit=0` in `util.dll` and `EntBaiduNetdiskImageViewer.exe`).
    pub fslimit: Option<u8>,
    /// Optional enterprise organization ID.
    pub cid: Option<String>,
    /// Optional product scope (`"enterprisespace"` in `EntBaiduNetdiskImageViewer.exe`).
    pub product_type: Option<String>,
}

impl Endpoint for PcsFileDownload {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PcsKernel;
    const PATH: &'static str = "/rest/2.0/pcs/file";
    type Response = BinaryStreamResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", self.app_id)
            .push("method", "download")
            .push("check_blue", 1)
            .push("ec", 1)
            .push("path", &self.path)
            .push("vip", self.vip)
            .push("open_pflag", self.open_pflag)
            .push_opt("fslimit", self.fslimit)
            .push_opt("cid", self.cid.as_deref())
            .push_opt("product_type", self.product_type.as_deref());
        Ok(query.into_vec())
    }
}

/// Multi-file ZIP batch download (`POST https://pcs.baidu.com/rest/2.0/pcs/file?method=batchdownload`).
///
/// Used by the embedded web/IM downloader via a hidden `application/x-www-form-urlencoded` form
/// targeting an iframe. `awesome-jsbridge` enforces web-side limits of at most 99 files, no
/// directories (`isdir == 1`), and at most 3072 MiB (3 GB) total size.
///
/// Ref: `core.asar::renderer.js @ 13539, 14179, app.asar::node_modules/@baidu/awesome-jsbridge/dist/awesome-jsbridge.min.js @ 146230`.
///
/// # Responses
/// - `200`: Raw ZIP archive byte stream (`application/zip` / `application/octet-stream`).
/// - `4xx/5xx`: Or JSON PCS error envelope (`error_code`, `error_msg`) when archive generation fails.
#[derive(Debug, Clone)]
pub struct PcsBatchDownload {
    /// Subsystem application ID (`AppId::Personal` = `250528` in web/IM callers).
    pub app_id: AppId,
    /// Form-encoded batch file manifest (`zipcontent`).
    pub zipcontent: String,
    /// Requested output archive filename (`zipname`).
    pub zipname: String,
}

impl Endpoint for PcsBatchDownload {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPcs;
    const PATH: &'static str = "/rest/2.0/pcs/file";
    type Response = BinaryStreamResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://pcs.baidu.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "batchdownload")
            .push("app_id", self.app_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("method", "batchdownload")
            .push("zipcontent", &self.zipcontent)
            .push("zipname", &self.zipname);
        Ok(form.into_form())
    }
}

/// Locates/streams media via PCS `method=streaming`.
///
/// Returns an HLS/M3U8 playlist or binary media stream on HTTP `200`/`206`, or a JSON PCS error
/// envelope on failure.
///
/// Ref: `kernel.dll`.
///
/// # Responses
/// - `200/206`: Raw media/HLS stream bytes.
/// - `31066`: Target media file not found.
#[derive(Debug, Clone)]
pub struct PcsFileStreaming {
    /// Subsystem application ID.
    pub app_id: AppId,
    /// Remote media path.
    pub path: RemotePath,
    /// Transit slice encryption flag (`1` enabled, `0` plaintext).
    pub eck: u8,
    /// HTTPS flag (`0` default).
    pub ehps: u8,
    /// P2P/proxy flag (`0` default).
    pub open_pflag: u8,
    /// Optional enterprise organization ID.
    pub cid: Option<String>,
}

impl Endpoint for PcsFileStreaming {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PcsKernel;
    const PATH: &'static str = "/rest/2.0/pcs/file";
    type Response = BinaryStreamResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", self.app_id)
            .push("method", "streaming")
            .push("check_blue", 1)
            .push("ec", 1)
            .push("path", &self.path)
            .push("eck", self.eck)
            .push("ehps", self.ehps)
            .push("open_pflag", self.open_pflag)
            .push_opt("cid", self.cid.as_deref());
        Ok(query.into_vec())
    }
}

/// Resolves PCS upload edge server IPs with ports and protocols (`method=uploadip`).
///
/// Ref: `kernel.dll @ 0x18092225d`.
///
/// # Responses
/// - `0`: Success - returns edge server list (`servers`, `server_tree`), `client_ip`, `expire`, and `sl`.
#[derive(Debug, Clone)]
pub struct PcsUploadIp {
    /// Subsystem application ID.
    pub app_id: AppId,
    /// HTTPS flag (`0` default).
    pub ehps: u8,
    /// Optional enterprise organization ID.
    pub cid: Option<String>,
}

/// Response payload from [`PcsUploadIp`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcsUploadIpResponse {
    /// PCS status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Caller's public IP address observed by the PCS edge.
    #[serde(default)]
    pub client_ip: Option<String>,
    /// Unix timestamp when this server list expires.
    #[serde(default)]
    pub expire: Option<u64>,
    /// Server-assigned upload rate hint in bytes/sec (`0` = unrestricted).
    #[serde(default)]
    pub sl: Option<u64>,
    /// Ranked list of PCS upload server URLs/IPs (`with_protocol=1`, `with_port=1`).
    #[serde(default)]
    pub servers: Vec<serde_json::Value>,
    /// Hierarchical ISP/region edge server tree (`server_tree`).
    #[serde(default)]
    pub server_tree: Option<serde_json::Value>,
    /// Additional PCS edge selection fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for PcsUploadIp {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPcs;
    const PATH: &'static str = "/rest/2.0/pcs/file";
    type Response = PcsUploadIpResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", self.app_id)
            .push("method", "uploadip")
            .push("esl", 1)
            .push("ehps", self.ehps)
            .push("with_port", 1)
            .push("with_protocol", 1)
            .push_opt("cid", self.cid.as_deref());
        Ok(query.into_vec())
    }
}

/// Checks whether the user's account is allowed to download or is banned/frozen (`/api/checkapl/download`).
///
/// Freeze responses return a non-zero `errno` (`8102` or `8103`) alongside `freezetime`.
/// Shared-account ban checks return details under `anti`; when `anti.ban_status != 0`,
/// `user_operate_type == 1 && ban_times <= 3` represents a warning/restricted tier, while
/// `user_operate_type == 2` carries `ban_msg` and `end_time`.
///
/// Ref: `browserengine.dll @ 0x1805c1980, 0x1806b0c50, 0x1806aef20, 0x1806afe00`.
///
/// # Responses
/// - `0`: Success - inspect `anti` (`ban_status`, `ban_times`, `user_operate_type`, `ban_msg`, `end_time`) for ban status details.
/// - `8102/8103`: Account or download flagged/frozen; accompanied by `freezetime`.
///
/// # Example
/// ```ignore
/// let check = client.execute(&download::CheckAplDownload {
///     path: Some(RemotePath::new("/test.bin")?),
/// }).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct CheckAplDownload {
    /// Optional target remote file path (`path`).
    pub path: Option<RemotePath>,
}

/// Nested anti-abuse status object returned by [`CheckAplDownload`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheckAplAntiInfo {
    /// Account ban status flag (`0` when not banned).
    #[serde(default)]
    pub ban_status: Option<i64>,
    /// Cumulative ban count (for `user_operate_type == 1`, counts `<= 3` fall under the limited/warning tier).
    #[serde(default)]
    pub ban_times: Option<u32>,
    /// User remediation action type (`1` = limited/warning when `ban_times <= 3`, `2` = ban with `ban_msg` and `end_time`).
    #[serde(default)]
    pub user_operate_type: Option<i64>,
    /// Human-readable ban message (present when `ban_status != 0` and `user_operate_type == 2`).
    #[serde(default)]
    pub ban_msg: Option<String>,
    /// Ban end Unix timestamp (present when `ban_status != 0` and `user_operate_type == 2`).
    #[serde(default)]
    pub end_time: Option<u64>,
}

/// Response payload from [`CheckAplDownload`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheckAplDownloadResponse {
    /// API status code (`0` = success; `8102`/`8103` indicate account/download freeze or restriction).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Freeze expiration timestamp returned alongside non-zero freeze codes (such as `8102`/`8103`).
    #[serde(default)]
    pub freezetime: Option<i64>,
    /// Nested anti-abuse and shared-account ban status object.
    #[serde(default)]
    pub anti: Option<CheckAplAntiInfo>,
    /// Additional anti-abuse response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CheckAplDownload {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/checkapl/download";
    type Response = CheckAplDownloadResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_opt("path", self.path.as_ref());
        Ok(query.into_vec())
    }
}

/// Workspace download metadata/link endpoint (`/api/download?product_type=workspace`).
///
/// Ref: `browserengine.dll @ 0x1805eff70`.
///
/// # Responses
/// - `0`: Success - returns signed download links (`dlink[]`).
///
/// # Example
/// ```ignore
/// let dl = client.execute(&download::WorkspaceApiDownload {
///     fidlist: vec![123456],
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct WorkspaceApiDownload {
    /// Target file IDs (`fidlist`, JSON array).
    pub fidlist: Vec<u64>,
}

/// Response payload from [`WorkspaceApiDownload`] and [`EnterpriseWorkspaceDownload`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApiDownloadResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Returned download link entries (`dlink[]`).
    #[serde(default)]
    pub dlink: Vec<serde_json::Value>,
    /// Additional download response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WorkspaceApiDownload {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/download";
    type Response = ApiDownloadResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fidlist", &self.fidlist)?;
        Ok(form.into_form())
    }
}

/// Resolves direct download links for shared-link files (`/api/sharedownload`).
///
/// Requests are signed over `%s_%s_%u` using `share_sign_key = B8ec24caf34ef7227c66767d29ffd3fb`
/// to produce a 20-byte digest (`SHA-1`/`HMAC-SHA1`).
///
/// Ref: `browserengine.dll @ 0x1805e24a0, 0x1809788c0`.
///
/// # Responses
/// - `0`: Success - returns `list[]` containing temporary `dlink` URLs.
///
/// # Example
/// ```ignore
/// let dl = client.execute(&download::ShareDownload {
///     start: Some(0),
///     limit: Some(100),
///     timestamp: 1_700_000_000,
///     sign: "<20byte_sha1_hmac_sign>".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct ShareDownload {
    /// Optional 0-based start offset (`start`).
    pub start: Option<u32>,
    /// Optional maximum item count (`limit`).
    pub limit: Option<u32>,
    /// Request Unix timestamp in seconds (`timestamp`).
    pub timestamp: u64,
    /// Shared-download signature (`sign`): URL-encoded 20-byte digest (`SHA-1`/`HMAC-SHA1`) keyed with `B8ec24caf34ef7227c66767d29ffd3fb`.
    pub sign: String,
}

/// Response payload from [`ShareDownload`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareDownloadResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Shared file entries with `dlink` URLs (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional shared download metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShareDownload {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/sharedownload";
    type Response = ShareDownloadResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push_opt("start", self.start)
            .push_opt("limit", self.limit)
            .push("timestamp", self.timestamp)
            .push("sign", &self.sign);
        Ok(query.into_vec())
    }
}

/// Enterprise direct PCS file download (`/mid_enterprise_v2/rest/2.0/pcs/file?method=download`).
///
/// Uses `app_id=24029990&check_blue=1&ec=1` on `pan.baidu.com`. For the direct
/// `d.pcs.baidu.com/rest/2.0/pcs/file` variant used by `EntBaiduNetdiskImageViewer.exe`
/// (with `fslimit=0&product_type=enterprisespace`), use [`PcsFileDownload`].
///
/// Ref: `browserengine.dll @ 0x1805ceb30`.
///
/// # Responses
/// - `200/206`: Raw file bytes (or `302` redirect to CDN).
///
/// # Example
/// ```ignore
/// let resp = client.execute(&download::EnterprisePcsFileDownload {
///     path: RemotePath::new("/org/doc.pdf")?,
///     cid: "org_1".into(),
///     open_pflag: 0,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EnterprisePcsFileDownload {
    /// Remote enterprise file path (`path`).
    pub path: RemotePath,
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// P2P/proxy flag (`open_pflag`, default `0`).
    pub open_pflag: u8,
}

impl Endpoint for EnterprisePcsFileDownload {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/rest/2.0/pcs/file";
    type Response = BinaryStreamResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("method", "download")
            .push("check_blue", 1)
            .push("ec", 1)
            .push("path", &self.path)
            .push("cid", &self.cid)
            .push("open_pflag", self.open_pflag);
        Ok(query.into_vec())
    }
}

/// Enterprise workspace file download link endpoint (`/mid_enterprise_v2/api/download`).
///
/// Queries with `product_type=workspace`.
///
/// Ref: `entsyncengine.dll @ 0x1800e9cf0`.
///
/// # Responses
/// - `0`: Success - returns enterprise workspace download metadata.
///
/// # Example
/// ```ignore
/// let dl = client.execute(&download::EnterpriseWorkspaceDownload {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct EnterpriseWorkspaceDownload {}

impl Endpoint for EnterpriseWorkspaceDownload {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/download";
    type Response = ApiDownloadResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }
}

/// Fetches PCS ad/promotion payloads (`/rest/2.0/pcs/adx`).
///
/// Ref: `browserengine.dll @ 0x180adfdf0`.
///
/// # Responses
/// - `0`: Success - returns ad payload configuration.
///
/// # Example
/// ```ignore
/// let ad = client.execute(&download::PcsAdx {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct PcsAdx {}

/// Response payload from [`PcsAdx`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcsAdxResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional ad payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional ad response metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for PcsAdx {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/pcs/adx";
    type Response = PcsAdxResponse;
}

/// Queries PCS rewarded-ad / offline-download remaining video-play quota (`/rest/2.0/pcs/adv`).
///
/// `core.asar` builds `s` as `"{timestamp_ms}:{md5_hex(sk + timestamp_ms + pid)}"` using
/// `application.offline_download_pid` and `application.offline_download_sk`, passing
/// `m="left"`, `ot=3`, and `sid="10045"`.
///
/// Ref: `core.asar::2484.js @ 18820, core.asar::1975.js, core.asar::3679.js, core.asar::renderer.js @ 6333392`.
///
/// # Responses
/// - `0`: `err_code: 0` - returns `task_status.left_step_cnt` indicating remaining plays/steps.
/// - `!= 0`: Non-zero `err_code` when quota check fails or signature is rejected.
#[derive(Debug, Clone)]
pub struct PcsAdv {
    /// Action/method selector (`m`, e.g. `"left"`).
    pub m: String,
    /// Operation/order type integer (`ot`, e.g. `3`).
    pub ot: u32,
    /// Scene/service identifier (`sid`, e.g. `"10045"`).
    pub sid: String,
    /// Partner/product identifier (`pid`, from `application.offline_download_pid`).
    pub pid: String,
    /// Account user key (`uk`).
    pub uk: u64,
    /// Signed request token (`s`, formatted as `"{timestamp_ms}:{md5_hex(sk + timestamp_ms + pid)}"`).
    pub s: String,
    /// Secret key parameter (`sk`, from `application.offline_download_sk`).
    pub sk: String,
}

/// Nested task status object returned by [`PcsAdv`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcsAdvTaskStatus {
    /// Remaining rewarded-ad / video-play step count (`left_step_cnt`).
    #[serde(default)]
    pub left_step_cnt: Option<i64>,
    /// Additional task status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload from [`PcsAdv`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcsAdvResponse {
    /// PCS adv status code (`err_code`, `0` = success).
    #[serde(default, alias = "errno", alias = "error_code")]
    pub err_code: i64,
    /// Task quota status containing `left_step_cnt`.
    #[serde(default)]
    pub task_status: Option<PcsAdvTaskStatus>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for PcsAdv {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/pcs/adv";
    type Response = PcsAdvResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("m", &self.m)
            .push("ot", self.ot)
            .push("sid", &self.sid)
            .push("pid", &self.pid)
            .push("uk", self.uk)
            .push("s", &self.s)
            .push("sk", &self.sk);
        Ok(query.into_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::LocateDownloadResponse;

    #[test]
    fn locate_download_response_handles_negative_sentinels_and_encrypt_key() {
        let json = r#"{
            "timestamp": 1700000000,
            "client_ip": "198.51.100.1",
            "rank_param": {"max_continuous_failure": 5, "bak_rank_slice_num": 30},
            "sl": 120,
            "fsl": -1,
            "sr": -1,
            "max_timeout": 30,
            "min_timeout": 20,
            "urls": [{"url": "https://example.baidupcs.com/file/abc", "rank": 1}],
            "bakurls": null,
            "encrypt_key": {
                "algorithm_bit": 256,
                "algorithm_iv": "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff",
                "algorithm_mode": "CTR",
                "key": "ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221100",
                "padding": "NoPadding",
                "slice_size": 8192,
                "version": 1
            }
        }"#;
        let resp: LocateDownloadResponse = serde_json::from_str(json).unwrap();
        assert_eq!(resp.sl, Some(120));
        assert_eq!(resp.fsl, Some(-1));
        assert_eq!(resp.sr, Some(-1));
        assert!(resp.bakurls.is_empty());
        let key = resp.encrypt_key.unwrap();
        assert_eq!(key.algorithm_mode, "CTR");
        assert_eq!(key.algorithm_bit, 256);
        assert_eq!(key.slice_size, Some(8192));
        assert_eq!(key.version, Some(1));
    }
}
