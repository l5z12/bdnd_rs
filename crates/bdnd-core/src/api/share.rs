//! Sharing, passcode verification, share-to-drive transfer, and async task polling.
//!
//! # Workflow: Share Passcode Verification & Save to Drive
//!
//! Unlock a password-protected share link, browse files, transfer them, and poll completion.
//!
//! 1. **Verify Share Passcode** ([`ShareVerify`]): POST `/share/verify?surl=<slug>` with `pwd` to receive `randsk` (`sekey`). Produces: `randsk`.
//! 2. **List Shared Directory** ([`ShareList`]): GET `/share/list` with `shareid`, `uk`, and `sekey` to obtain `fs_id` values. Produces: `fs_id`.
//! 3. **Transfer Files** ([`ShareTransfer`]): POST `/share/transfer` with `fsidlist` and destination `RemotePath`. Produces: `taskid`.
//! 4. **Poll Async Task** ([`ShareTaskQuery`]): Poll `/share/taskquery` every 2000 ms until `status == "success"`.

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::{Host, TransportProfile};
use crate::types::{
    AppId, AsyncMode, GenericPanResponse, OnDup, RemotePath, SharePeriod, SortDirection, SortOrder,
    deserialize_i64_or_string, deserialize_opt_i64_or_string, deserialize_opt_u64_or_string,
    deserialize_string_or_null, deserialize_u64_or_string_or_null, deserialize_vec_or_null,
    percent_decode_once,
};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Creates a share link with optional 4-char password and expiration window.
///
/// Ref: `core.asar @ 28545055, 78730908`.
///
/// # Responses
///
/// - `0`: Share created — returns `shareid`, `link`, `shorturl`, and `ctime`.
/// - `115`: File prohibited from sharing (policy/copyright restriction).
/// - `-6`: Authentication failed.
///
/// # Example
/// ```ignore
/// let link = client.execute(&share::ShareSet {
///     fid_list: vec![fs_id],
///     pwd: "a1b2".into(),
///     period: SharePeriod::SevenDays,
///     public: false,
///     view_cnt: None,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct ShareSet {
    /// JSON array of `fs_id` values.
    pub fid_list: Vec<u64>,
    /// 4-character alphanumeric extraction password (empty string for public shares).
    pub pwd: String,
    /// Days: `0` (permanent), `1`, `7`, or `30`.
    pub period: SharePeriod,
    /// Public share flag.
    pub public: bool,
    /// Optional view count limit.
    pub view_cnt: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareSetResponse {
    /// API status code (`0` = share link created).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Numeric share identifier (`shareid`).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub shareid: u64,
    /// Full share URL (`https://pan.baidu.com/s/...`).
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub link: String,
    /// Short share URL or slug (`shorturl`).
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub shorturl: String,
    /// Share creation Unix timestamp in seconds (`ctime`).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub ctime: u64,
}

impl Endpoint for ShareSet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/pset";
    type Response = ShareSetResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fid_list", &self.fid_list)?
            .push("schannel", 4)
            .push("channel_list", "[]")
            .push("pwd", &self.pwd)
            .push("period", self.period)
            .push("shorturl", 1)
            .push_bool("public", self.public)
            .push("eflag_disable", "true")
            .push_opt("view_cnt", self.view_cnt);
        Ok(form.into_form())
    }
}

/// Verifies a share extraction password and returns `randsk` (`sekey`).
///
/// Pass the returned `randsk` as `sekey` to [`ShareList`] and [`ShareTransfer`].
///
/// Ref: `browserengine.dll @ 0x180e37bb0, 0x180e37920, core.asar @ 30849828`.
///
/// # Responses
///
/// - `0`: Passcode verified — returns a non-empty `randsk` token.
/// - `-9`: Wrong extraction password.
/// - `-62`: CAPTCHA required (submit `vcode` and `vcode_str`).
///
/// # Example
/// ```ignore
/// let v = client.execute(&share::ShareVerify {
///     surl,
///     pwd,
///     vcode: None,
///     vcode_str: None,
/// }).await?;
/// ```
///
/// # See also
/// - [`ShareList`]
/// - [`ShareTransfer`]
#[derive(Debug, Clone)]
pub struct ShareVerify {
    /// Short URL slug.
    pub surl: String,
    /// 4-char passcode.
    pub pwd: String,
    /// Optional captcha answer.
    pub vcode: Option<String>,
    /// Optional captcha token from [`crate::api::auth::GetCaptcha`].
    pub vcode_str: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareVerifyResponse {
    /// API status code (`0` = passcode verified; `-9` = wrong password; `-62` = CAPTCHA required).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Passcode-verified share access token passed as `sekey` or `BDCLND` cookie.
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub randsk: String,
}

impl ShareVerifyResponse {
    /// Return `randsk` percent-decoded once so callers passing it as `sekey` do not double-encode it.
    pub fn decoded_randsk(&self) -> String {
        percent_decode_once(&self.randsk)
    }
}

impl Endpoint for ShareVerify {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/verify";
    type Response = ShareVerifyResponse;

    fn include_bdstoken(&self) -> bool {
        true
    }

    fn extra_headers(&self) -> Vec<(String, String)> {
        vec![(
            "Referer".to_owned(),
            format!("https://pan.baidu.com/share/init?surl={}", self.surl),
        )]
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("surl", &self.surl);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("pwd", &self.pwd)
            .push_opt("vcode", self.vcode.as_deref())
            .push_opt("vcode_str", self.vcode_str.as_deref());
        Ok(form.into_form())
    }
}

/// Lists files inside a share link using `shareid`, owner `uk`, and `randsk`/`sekey`.
///
/// Ref: `browserengine.dll @ 0x180e34c10, core.asar`.
///
/// # Responses
///
/// - `0`: Success — returns shared entries in `list[]`.
/// - `-9`: Share passcode required or expired `sekey`.
/// - `-7/105`: Share link canceled or expired.
///
/// # Example
/// ```ignore
/// let list = client.execute(&share::ShareList {
///     shareid,
///     uk,
///     dir: None,
///     page: 1,
///     num: 100,
///     sekey: Some(v.randsk),
/// }).await?;
/// ```
///
/// # See also
/// - [`ShareTransfer`]
#[derive(Debug, Clone)]
pub struct ShareList {
    /// Share ID.
    pub shareid: u64,
    /// Share owner `uk`.
    pub uk: u64,
    /// Optional subdirectory path inside the share.
    pub dir: Option<RemotePath>,
    /// 1-based page.
    pub page: u32,
    /// Items per page.
    pub num: u32,
    /// `randsk` returned by [`ShareVerify`].
    pub sekey: Option<String>,
}

/// Paginated file listing inside a shared link returned by [`ShareList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareListResponse {
    /// API status code (`0` = success; `-9` = passcode required/invalid).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Shared file and directory entries (`fs_id`, `path`, `server_filename`, `size`, `isdir`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub list: Vec<serde_json::Value>,
    /// Share owner display title or metadata.
    #[serde(default)]
    pub title: Option<String>,
    /// Additional share listing metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShareList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/list";
    type Response = ShareListResponse;

    fn extra_headers(&self) -> Vec<(String, String)> {
        match &self.sekey {
            Some(sk) if !sk.is_empty() => vec![("Cookie".to_owned(), format!("BDCLND={sk}"))],
            _ => Vec::new(),
        }
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("shareid", self.shareid)
            .push("uk", self.uk)
            .push("page", self.page)
            .push("num", self.num)
            .push_opt("dir", self.dir.as_ref());
        if let Some(sk) = self.sekey.as_deref().filter(|s| !s.is_empty()) {
            query.push("sekey", percent_decode_once(sk));
        }
        Ok(query.into_vec())
    }
}

/// Copies selected `fs_id`s from a share into a target directory in your drive.
///
/// Ref: `browserengine.dll @ 0x180e3a110, 0x180e39b50, core.asar @ 2290614`.
///
/// # Responses
///
/// - `0`: Transfer completed or queued (poll `taskid` / `task_id` via [`ShareTaskQuery`] when positive).
/// - `4`: Duplicate file already exists at the destination (`duplicated.total > 0`).
/// - `12`: Batch/partial transfer error — inspect `info[].errno` (sub-codes `-33`, `120`, and `130` indicate file-count limits against `target_file_nums`).
/// - `20025`: Session or page expired; refresh and retry.
/// - `-9`: Invalid or expired `sekey`.
///
/// # Example
/// ```ignore
/// let tx = client.execute(&share::ShareTransfer {
///     shareid,
///     from_uk,
///     force: false,
///     sekey,
///     fsidlist,
///     dest_path,
///     ondup: OnDup::NewCopy,
///     async_mode: AsyncMode::Adaptive,
/// }).await?;
/// ```
///
/// # See also
/// - [`ShareTaskQuery`]
#[derive(Debug, Clone)]
pub struct ShareTransfer {
    /// Share ID.
    pub shareid: u64,
    /// Share owner `uk`.
    pub from_uk: u64,
    /// Force transfer flag (`0`=normal, `1`=force).
    pub force: bool,
    /// `randsk` returned by [`ShareVerify`].
    pub sekey: Option<String>,
    /// JSON array of shared `fs_id`s from [`ShareList`].
    pub fsidlist: Vec<u64>,
    /// Destination directory.
    pub dest_path: RemotePath,
    /// Duplicate filename conflict policy.
    pub ondup: OnDup,
    /// Execution mode.
    pub async_mode: AsyncMode,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareTransferResponse {
    /// API status code (`0` = transfer queued or completed; `4` = duplicate; `12` = batch/partial error).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Asynchronous task ID (`task_id` / `taskid`) when `async=1`; poll via [`ShareTaskQuery`].
    #[serde(
        default,
        alias = "task_id",
        deserialize_with = "deserialize_opt_u64_or_string"
    )]
    pub taskid: Option<u64>,
    /// Additional per-file transfer results (`extra.list[]`).
    #[serde(default)]
    pub extra: Option<serde_json::Value>,
}

impl Endpoint for ShareTransfer {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/transfer";
    type Response = ShareTransferResponse;

    fn include_bdstoken(&self) -> bool {
        true
    }

    fn extra_headers(&self) -> Vec<(String, String)> {
        match &self.sekey {
            Some(sk) if !sk.is_empty() => vec![("Cookie".to_owned(), format!("BDCLND={sk}"))],
            _ => Vec::new(),
        }
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("shareid", self.shareid)
            .push("from", self.from_uk)
            .push_bool("force", self.force)
            .push("ondup", self.ondup)
            .push("async", self.async_mode);
        if let Some(sk) = self.sekey.as_deref().filter(|s| !s.is_empty()) {
            query.push("sekey", percent_decode_once(sk));
        }
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fsidlist", &self.fsidlist)?
            .push("path", &self.dest_path);
        Ok(form.into_form())
    }
}

/// Polls an async share transfer or filemanager `taskid` (typical interval: 2000 ms).
///
/// Keep polling while `status` is `"pending"` or `"running"`. `"success"` and `"failed"` are
/// terminal states; inspect `task_errno` when `status == "failed"`.
///
/// Ref: `core.asar @ 88255877`.
///
/// # Responses
///
/// - `0`: Poll succeeded — check `status` (`"pending"`, `"running"`, `"success"`, or `"failed"`) and `task_errno`.
///
/// # Example
/// ```ignore
/// let st = client.execute(&share::ShareTaskQuery { taskid }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct ShareTaskQuery {
    /// Task ID to poll.
    pub taskid: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareTaskQueryResponse {
    /// API status code (`0` = task status retrieved).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Task state: `"pending"` or `"running"` (continue polling), `"success"`, or `"failed"`.
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub status: String,
    /// Inner task result error code when `status == "failed"` (`0` on success).
    #[serde(default, deserialize_with = "deserialize_opt_i64_or_string")]
    pub task_errno: Option<i64>,
    /// Per-file result entries returned when the async task completes.
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub list: Vec<serde_json::Value>,
    /// Optional completion progress indicator.
    #[serde(default)]
    pub progress: Option<serde_json::Value>,
}

impl Endpoint for ShareTaskQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/taskquery";
    type Response = ShareTaskQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("taskid", self.taskid);
        Ok(query.into_vec())
    }
}

/// Lists active shares created by the current user.
///
/// Ref: `core.asar @ 94674931`.
///
/// # Responses
///
/// - `0`: Success — returns active share entries in `list[]`.
///
/// # Example
/// ```ignore
/// let rec = client.execute(&share::ShareRecord { page: 1, num: 50 }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct ShareRecord {
    /// 1-based page number.
    pub page: u32,
    /// Items per page.
    pub num: u32,
}

/// Paginated list of active shares created by the current user ([`ShareRecord`]).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareRecordResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Active share record objects (`shareId`, `shortlink`, `passwd`, `fsIds`, `ctime`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub list: Vec<serde_json::Value>,
    /// Additional pagination metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShareRecord {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/record";
    type Response = ShareRecordResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("page", self.page)
            .push("num", self.num)
            .push("order", "ctime")
            .push("desc", 1)
            .push("is_batch", 1);
        Ok(query.into_vec())
    }
}

/// Cancels one or more active shares created by the current user.
///
/// Ref: `core.asar @ 94675331`.
///
/// # Responses
///
/// - `0`: Shares revoked.
///
/// # Example
/// ```ignore
/// client.execute(&share::ShareCancel { shareid_list: vec![shareid] }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct ShareCancel {
    /// JSON array of `shareid` values from [`ShareSet`] to revoke.
    pub shareid_list: Vec<u64>,
}

/// Response returned by [`ShareCancel`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareCancelResponse {
    /// API status code (`0` = all listed shares revoked).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Optional human-readable error message when `errno != 0`.
    #[serde(default)]
    pub err_msg: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShareCancel {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/cancel";
    type Response = ShareCancelResponse;

    fn include_bdstoken(&self) -> bool {
        true
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("shareid_list", &self.shareid_list)?;
        Ok(form.into_form())
    }
}

/// Inspects share metadata for a short URL slug (`root=1`).
///
/// Ref: `browserengine.dll @ 0x180e36950`.
///
/// # Responses
///
/// - `0`: Success — returns share metadata (`shareid`, `uk`, `list[]`).
///
/// # Example
/// ```ignore
/// let info = client.execute(&share::ShortUrlInfo { shorturl: "1AbCdEfG".into() }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct ShortUrlInfo {
    /// Short share URL slug.
    pub shorturl: String,
}

/// Share metadata returned by [`ShortUrlInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShortUrlInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Numeric share ID (`shareid`) used in [`ShareList`] and [`ShareTransfer`].
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub shareid: Option<u64>,
    /// Share owner's 64-bit Baidu user ID (`uk`).
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub uk: Option<u64>,
    /// Top-level shared file and directory entries (`list[]`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub list: Vec<serde_json::Value>,
    /// Additional share metadata fields (`title`, `expiredtype`, `ctime`).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShortUrlInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/shorturlinfo";
    type Response = ShortUrlInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("root", 1).push("shorturl", &self.shorturl);
        Ok(query.into_vec())
    }
}

/// Listing mode (`method`) for [`ShareDirList`] (`/sharedir/list`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShareDirListMethod {
    /// Shared directories received from other users (`"receive"`).
    #[default]
    Receive,
    /// Shared directories created by the current user (`"dircreate"`).
    DirCreate,
}

impl ShareDirListMethod {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Receive => "receive",
            Self::DirCreate => "dircreate",
        }
    }
}

impl std::fmt::Display for ShareDirListMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Lists received (`method=receive`) or created (`method=dircreate`) shared directories.
///
/// Note: `method=dircreate` is routed under `/api/sharedir/list`, while `method=receive` uses
/// `/sharedir/list` (with `sort_type=1` and `reverse`).
///
/// Ref: `browserengine.dll @ 0x1805e4000, 0x1805555f0`.
///
/// # Responses
///
/// - `0`: Success — returns shared directory entries in `list[]` and `has_more`.
#[derive(Debug, Clone)]
pub struct ShareDirList {
    /// 0-based offset.
    pub start: u32,
    /// Maximum shared directories per page.
    pub limit: u32,
    /// Listing mode.
    pub method: ShareDirListMethod,
    /// Reverse sort order (`0` or `1`).
    pub reverse: bool,
}

/// Response returned by [`ShareDirList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareDirListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Shared directory descriptors (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Whether additional shared directory pages exist (`has_more`, `0` or `1`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional shared-directory metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShareDirList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/sharedir/list";
    type Response = ShareDirListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("start", self.start)
            .push("limit", self.limit)
            .push("method", self.method)
            .push("sort_type", 1)
            .push_bool("reverse", self.reverse);
        Ok(query.into_vec())
    }
}

/// Lists files inside a received shared directory (`/sharedir/file/list`).
///
/// Requires a non-empty `dir` and `limit` in `1..=100`. Always sends `folder=0` and `show_empty=1`.
///
/// Ref: `browserengine.dll @ 0x181846070, 0x180559da0`.
///
/// # Responses
///
/// - `0`: Success — returns nested `data` with `list[]`, optional `names`, `has_more`, and `share`.
#[derive(Debug, Clone)]
pub struct ShareDirFileList {
    /// Target shared directory path (`dir`).
    pub dir: RemotePath,
    /// 0-based offset.
    pub start: u32,
    /// Max entries per page.
    pub limit: u32,
    /// Sort order (`name`, `time`, or `size`).
    pub order: SortOrder,
    /// Sort direction.
    pub by: SortDirection,
}

/// Nested listing payload returned inside [`ShareDirFileListResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareDirFileListData {
    /// Nested API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Files and folders inside the shared directory (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Optional member display name map associated with entries (`names`).
    #[serde(default)]
    pub names: Option<serde_json::Value>,
    /// Whether additional pages exist (`has_more`, `0` or `1`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Shared directory permission and ownership metadata (`share`, `0` or `1`).
    #[serde(default)]
    pub share: Option<serde_json::Value>,
    /// Additional nested response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`ShareDirFileList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareDirFileListResponse {
    /// Top-level API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Nested shared-directory payload (`data`).
    #[serde(default)]
    pub data: Option<ShareDirFileListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShareDirFileList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/sharedir/file/list";
    type Response = ShareDirFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("dir", &self.dir)
            .push("folder", 0)
            .push("show_empty", 1)
            .push("start", self.start)
            .push("limit", self.limit)
            .push("order", self.order)
            .push("by", self.by);
        Ok(query.into_vec())
    }
}

/// Starts a shared-directory recursive size calculation (`owner_uk`, `fsid_list`, `sign`).
///
/// Requires a positive request `time` parameter and a 32-character `sign`.
///
/// Ref: `browserengine.dll @ 0x181846148`.
///
/// # Responses
///
/// - `0`: Request succeeded; dynamic fields are captured in [`GenericPanResponse::extra`].
#[derive(Debug, Clone)]
pub struct ShareDirFileDirSize {
    /// Owner's 64-bit Baidu user ID (`owner_uk`).
    pub owner_uk: u64,
    /// JSON array of target `fs_id` values (`fsid_list`).
    pub fsid_list: Vec<u64>,
    /// Shared-directory access signature (`sign`).
    pub sign: String,
}

impl Endpoint for ShareDirFileDirSize {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/sharedir/file/dirsize";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("owner_uk", self.owner_uk)
            .push_json("fsid_list", &self.fsid_list)?
            .push("sign", &self.sign);
        Ok(query.into_vec())
    }
}

/// Polls an async shared-directory size calculation task (`owner_uk`, `taskid`, `sign`).
///
/// Requires a positive request `time` parameter and a 32-character `sign`.
///
/// Ref: `browserengine.dll @ 0x1818461c0`.
///
/// # Responses
///
/// - `0`: Request succeeded; dynamic fields are captured in [`GenericPanResponse::extra`].
#[derive(Debug, Clone)]
pub struct ShareDirFileDirSizeTask {
    /// Owner's 64-bit Baidu user ID (`owner_uk`).
    pub owner_uk: u64,
    /// Size calculation task ID (`taskid`).
    pub taskid: u64,
    /// Shared-directory access signature (`sign`).
    pub sign: String,
}

impl Endpoint for ShareDirFileDirSizeTask {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/sharedir/file/dirsizetask";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("owner_uk", self.owner_uk)
            .push("taskid", self.taskid)
            .push("sign", &self.sign);
        Ok(query.into_vec())
    }
}

/// Cancels one or more shared directories (`fid=...` for single, `method=batch&fidlist=[...]` for multiple).
///
/// Ref: `browserengine.dll @ 0x18055c2e0, 0x18055c8c0`.
///
/// # Responses
///
/// - `0`: Shared directory cancellation succeeded.
#[derive(Debug, Clone)]
pub struct ShareDirCancel {
    /// Shared directory `fs_id` values to cancel.
    pub fids: Vec<u64>,
}

/// Response returned by [`ShareDirCancel`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareDirCancelResponse {
    /// API status code (`0` = cancelled).
    #[serde(default)]
    pub errno: i64,
    /// Optional server error code returned on failure (`error_code`).
    #[serde(default)]
    pub error_code: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShareDirCancel {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/sharedir/cancel";
    type Response = ShareDirCancelResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        if self.fids.len() == 1 {
            form.push("fid", self.fids[0]);
        } else {
            form.push("method", "batch")
                .push_json("fidlist", &self.fids)?;
        }
        Ok(form.into_form())
    }
}

/// Leaves a shared directory as a member, optionally deleting synced copies (`delete_files`).
///
/// Ref: `browserengine.dll @ 0x18055d1a0, 0x18055d990`.
///
/// # Responses
///
/// - `0`: Member left shared directory.
#[derive(Debug, Clone)]
pub struct ShareDirMemberLeave {
    /// Shared directory `fs_id` (`fid`).
    pub fid: u64,
    /// Member's 64-bit Baidu user ID (`uk`).
    pub uk: u64,
    /// `true` to also delete local/cloud files (`1`), `false` to keep (`0`).
    pub delete_files: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareDirMemberLeaveResponse {
    /// API status code (`0` = member left shared directory).
    #[serde(default)]
    pub errno: i64,
    /// Server-assigned trace/request identifier (`request_id`).
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Optional async cleanup task ID when `delete_files=1` (`task_id`).
    #[serde(default)]
    pub task_id: Option<u64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShareDirMemberLeave {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/sharedir/member/leave";
    type Response = ShareDirMemberLeaveResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("fid", self.fid)
            .push("uk", self.uk)
            .push_bool("delete_files", self.delete_files);
        Ok(form.into_form())
    }
}

/// Single share URL + password pair submitted to [`ShareBatchParse`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchParseItem {
    /// Full Baidu Netdisk share URL (e.g. `https://pan.baidu.com/s/1AbCdEfG`).
    pub share_url: String,
    /// Optional 4-character share extraction password (`""` if public).
    pub pwd: String,
}

/// Parses a batch of Baidu Netdisk share URLs and extraction passwords via JSON body.
///
/// Ref: `browserengine.dll @ 0x180e4c6a0, 0x180e4cce0`.
///
/// # Responses
///
/// - `0`: Parse succeeded.
#[derive(Debug, Clone)]
pub struct ShareBatchParse {
    /// JSON array of `{ share_url, pwd }` descriptors.
    pub items: Vec<BatchParseItem>,
}

impl Endpoint for ShareBatchParse {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/batchparse";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::to_value(&self.items)?))
    }
}

/// Target share descriptor in [`ShareSubscribe`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareSubscribeItem {
    /// Sharer's 64-bit Baidu user ID (`uk`).
    pub uk: u64,
    /// Numeric share identifier (`share_id`).
    pub share_id: u64,
}

/// Subscribes to or manages auto-transfer subscriptions for shared links (`/share/subscribe`).
///
/// Ref: `browserengine.dll @ 0x180e42c90, 0x180e43e10`.
///
/// # Responses
///
/// - `0`: Success.
#[derive(Debug, Clone)]
pub struct ShareSubscribe {
    /// Subscription operation (`method` query param).
    pub method: String,
    /// JSON array of `{ uk, share_id }` targets (`list`).
    pub list: Vec<ShareSubscribeItem>,
    /// Destination directory in Netdisk (`transfer_path`).
    pub transfer_path: RemotePath,
}

/// Response returned by [`ShareSubscribe`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareSubscribeResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Optional server error code returned on failure (`error_code`).
    #[serde(default)]
    pub error_code: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShareSubscribe {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/subscribe";
    type Response = ShareSubscribeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", &self.method);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("list", &self.list)?
            .push("transfer_path", &self.transfer_path);
        Ok(form.into_form())
    }
}

/// Searches shared files across IM chat groups (`basembox/group/multisearch`).
///
/// Ref: `browserengine.dll @ 0x180db2eb0, 0x180db5930`.
///
/// # Responses
///
/// - `0`: Success — returns grouped entries in `result[]` tagged by `ptype` (`""` standalone, `"cluster_start"`, `"cluster"`, `"cluster_end"`).
#[derive(Debug, Clone)]
pub struct GroupMultiSearch {
    /// UTF-8 search keyword (`key_word`).
    pub key_word: String,
    /// Search signature (`sign`).
    pub sign: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GroupMultiSearchResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Top-level group search result summary (`result`).
    #[serde(default)]
    pub result: Option<serde_json::Value>,
    /// Result payload classification type (`ptype`).
    #[serde(default)]
    pub ptype: Option<serde_json::Value>,
    /// Start offset of the returned search cluster (`cluster_start`).
    #[serde(default)]
    pub cluster_start: Option<serde_json::Value>,
    /// Matched group-file cluster metadata (`cluster`).
    #[serde(default)]
    pub cluster: Option<serde_json::Value>,
    /// End offset of the returned search cluster (`cluster_end`).
    #[serde(default)]
    pub cluster_end: Option<serde_json::Value>,
    /// Individual matched group file entries (`children[]`).
    #[serde(default)]
    pub children: Vec<serde_json::Value>,
    /// Additional search response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for GroupMultiSearch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/basembox/group/multisearch";
    type Response = GroupMultiSearchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("key_word", &self.key_word)
            .push("type", 2)
            .push("sign", &self.sign);
        Ok(query.into_vec())
    }
}

/// Queries media metadata for a file inside a shared link (`/share/mediainfo`).
///
/// Signs `%d%s%s%lld` with `share_sign_key` (`B8ec24caf34ef7227c66767d29ffd3fb`).
/// `sign` is a 20-byte digest (not MD5).
///
/// Ref: `browserengine.dll @ 0x1805e2a10, 0x180a347a0, 0x180a4ac90`.
///
/// # Responses
///
/// - `0`: Success — returns media codec/duration/stream metadata.
///
/// # Example
/// ```ignore
/// let info = client.execute(&share::ShareMediaInfo {
///     uk: 123456,
///     fid: 100001,
///     shareid: 88888,
///     stream_type: "M3U8_MP4_265_480".into(),
///     media_type: None,
///     timestamp: 1_700_000_000,
///     sign: "<share_sign>".into(),
///     bdstoken: "<bdstoken>".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`ShareStreaming`]
#[derive(Debug, Clone)]
pub struct ShareMediaInfo {
    /// Share owner's 64-bit user ID (`uk`).
    pub uk: u64,
    /// Shared file ID (`fid`).
    pub fid: u64,
    /// Numeric share ID (`shareid`).
    pub shareid: u64,
    /// Target stream profile (`stream_type`, e.g. `M3U8_MP4_265_480`).
    pub stream_type: String,
    /// Optional subtitle/media type override (`type`, e.g. `M3U8_SUBTITLE_SRT`).
    pub media_type: Option<String>,
    /// Request Unix timestamp in seconds (`timestamp`).
    pub timestamp: u64,
    /// Share media signature (`sign`, 20-byte digest — not MD5 — keyed with `B8ec24caf34ef7227c66767d29ffd3fb`).
    pub sign: String,
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareMediaInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Returned media metadata payload (`info`).
    #[serde(default)]
    pub info: Option<serde_json::Value>,
    /// Additional share media metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShareMediaInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/mediainfo";
    type Response = ShareMediaInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("uk", self.uk)
            .push("fid", self.fid)
            .push("shareid", self.shareid)
            .push_opt("type", self.media_type.as_deref())
            .push("stream_type", &self.stream_type)
            .push("timestamp", self.timestamp)
            .push("sign", &self.sign)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }
}

/// Streams video/audio/subtitles from a shared link (`/share/streaming`).
///
/// Always sends `ehps=0&isplayer=1`. Uses `share_sign_key` (`B8ec24caf34ef7227c66767d29ffd3fb`);
/// `sign` is a 20-byte digest (not MD5).
///
/// Ref: `browserengine.dll @ 0x1805e31a0, 0x180a35110, 0x180a4a950`.
///
/// # Responses
///
/// - `200`: HLS playlist / subtitle stream bytes (or JSON error envelope on failure).
///
/// # Example
/// ```ignore
/// let stream = client.execute(&share::ShareStreaming {
///     media_type: "M3U8_AUTO_720".into(),
///     uk: 123456,
///     fid: 100001,
///     shareid: 88888,
///     stream_type: "M3U8_MP4_265_480".into(),
///     timestamp: 1_700_000_000,
///     sign: "<share_sign>".into(),
///     bdstoken: "<bdstoken>".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`ShareMediaInfo`]
#[derive(Debug, Clone)]
pub struct ShareStreaming {
    /// Requested HLS/subtitle profile (`type`, e.g. `M3U8_AUTO_720` or `M3U8_SUBTITLE_SRT`).
    pub media_type: String,
    /// Share owner's 64-bit user ID (`uk`).
    pub uk: u64,
    /// Shared file ID (`fid`).
    pub fid: u64,
    /// Numeric share ID (`shareid`).
    pub shareid: u64,
    /// Target stream container profile (`stream_type`, e.g. `M3U8_MP4_265_480`).
    pub stream_type: String,
    /// Request Unix timestamp in seconds (`timestamp`).
    pub timestamp: u64,
    /// Share streaming signature (`sign`, 20-byte digest — not MD5 — keyed with `B8ec24caf34ef7227c66767d29ffd3fb`).
    pub sign: String,
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareStreamingResponse {
    /// API status code (`0` = success when JSON envelope is returned).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional streaming payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional streaming response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ShareStreaming {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/streaming";
    type Response = ShareStreamingResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("type", &self.media_type)
            .push("ehps", 0)
            .push("isplayer", 1)
            .push("uk", self.uk)
            .push("fid", self.fid)
            .push("shareid", self.shareid)
            .push("stream_type", &self.stream_type)
            .push("timestamp", self.timestamp)
            .push("sign", &self.sign)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }
}

/// Nested counters returned by [`ApaasShareRecordInfo`] (`/apaas/1.0/share/recordinfo`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApaasShareRecordInfoData {
    /// Total share link count (`Cnt`, capped at `"99999"` in the client UI).
    #[serde(default, rename = "Cnt")]
    pub cnt: Option<serde_json::Value>,
    /// Total share view/download count (`VCnt`, capped at `"99999"` in the client UI).
    #[serde(default, rename = "VCnt")]
    pub vcnt: Option<serde_json::Value>,
    /// Additional nested counter fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`ApaasShareRecordInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApaasShareRecordInfoResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Nested share and download counters (`data`).
    #[serde(default)]
    pub data: Option<ApaasShareRecordInfoData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries aggregate enterprise share and download counters for admins (`/apaas/1.0/share/recordinfo`).
///
/// Ref: `core.asar/renderer.js @ 8408602, core.asar/6254.js @ 384365`.
///
/// # Responses
///
/// - `0`: Success — returns `data.Cnt` (share count) and `data.VCnt` (view/download count).
#[derive(Debug, Clone)]
pub struct ApaasShareRecordInfo {
    /// Product identifier (`product`, e.g. `"saas"`).
    pub product: String,
    /// Application ID (`appid`, e.g. `24029990`).
    pub appid: AppId,
    /// Enterprise organization ID (`aps_thirdtoken`, sourced from `companyInfo.cid`).
    pub aps_thirdtoken: String,
}

impl Endpoint for ApaasShareRecordInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/apaas/1.0/share/recordinfo";
    type Response = ApaasShareRecordInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("product", &self.product)
            .push("appid", self.appid)
            .push("aps_thirdtoken", &self.aps_thirdtoken);
        Ok(query.into_vec())
    }
}

/// Nested link payload returned by [`ApaasShareRetentionPublish`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApaasShareRetentionPublishData {
    /// Published retention share URL (`link`).
    #[serde(default)]
    pub link: Option<String>,
    /// Share expiration period (`period`).
    #[serde(default)]
    pub period: Option<serde_json::Value>,
    /// Short share URL slug (`short_url`).
    #[serde(default)]
    pub short_url: Option<String>,
    /// Optional extraction passcode (`pwd`).
    #[serde(default)]
    pub pwd: Option<String>,
    /// Additional published link metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`ApaasShareRetentionPublish`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApaasShareRetentionPublishResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Published retention share payload (`data`).
    #[serde(default)]
    pub data: Option<ApaasShareRetentionPublishData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Publishes an enterprise lead-capture / retention share link (`/apaas/1.0/share/retention/publish`).
///
/// Always sends `appid=24029990` in the query string and serializes `fsid_list` as a JSON array of
/// decimal strings in the form body.
///
/// Ref: `core.asar/renderer.js @ 8402303, 8408714, core.asar/2739.js @ 116254`.
///
/// # Responses
///
/// - `0`: Success — returns `data.link`, `data.period`, `data.short_url`, and optional `data.pwd`.
#[derive(Debug, Clone)]
pub struct ApaasShareRetentionPublish {
    /// Enterprise organization ID (`aps_thirdtoken`, sourced from `cid`).
    pub aps_thirdtoken: String,
    /// Auto-follow enterprise flag (`auto_follow_enterprise`).
    pub auto_follow_enterprise: u8,
    /// Disable retention preview flag (`retention_preview_disable`, default `0`).
    pub retention_preview_disable: u8,
    /// Expiration period (`period`).
    pub period: i64,
    /// Target `fs_id` values (serialized as a JSON array of strings in `fsid_list`).
    pub fsid_list: Vec<u64>,
}

impl Endpoint for ApaasShareRetentionPublish {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/apaas/1.0/share/retention/publish";
    type Response = ApaasShareRetentionPublishResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("aps_thirdtoken", &self.aps_thirdtoken)
            .push("auto_follow_enterprise", self.auto_follow_enterprise)
            .push("retention_preview_disable", self.retention_preview_disable)
            .push("appid", AppId::Enterprise);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let string_ids: Vec<String> = self.fsid_list.iter().map(u64::to_string).collect();
        let mut form = Params::new();
        form.push("period", self.period)
            .push_json("fsid_list", &string_ids)?;
        Ok(form.into_form())
    }
}

/// Sends an SMS verification code for enterprise consultation/share forms (`/apaas/1.0/share/snsvcode/send`).
///
/// Ref: `app.asar/node_modules/@baidu/enterprise-components/dist/web-component/enterprise-components-wc.umd.cjs @ 1049994`.
///
/// # Responses
///
/// - `0`: Verification SMS dispatched.
/// - `!= 0`: Request failed; check `errno` and `extra`.
#[derive(Debug, Clone)]
pub struct ApaasShareSnsVcodeSend {
    /// Application ID (`appid`).
    pub appid: String,
    /// Third-party / enterprise token (`aps_thirdtoken`).
    pub aps_thirdtoken: String,
    /// Optional session CSRF token (`bdstoken`).
    pub bdstoken: Option<String>,
    /// Optional trace identifier (`dp-logid`).
    pub dp_logid: Option<String>,
    /// Business number identifier (`busno`).
    pub busno: String,
    /// Target phone number (`phone`).
    pub phone: String,
    /// Optional phone source identifier (`phone_from`).
    pub phone_from: Option<String>,
}

impl Endpoint for ApaasShareSnsVcodeSend {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/apaas/1.0/share/snsvcode/send";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("appid", &self.appid)
            .push("aps_thirdtoken", &self.aps_thirdtoken)
            .push_opt("bdstoken", self.bdstoken.as_deref())
            .push_opt("dp-logid", self.dp_logid.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("busno", &self.busno)
            .push("phone", &self.phone)
            .push_opt("phone_from", self.phone_from.as_deref());
        Ok(form.into_form())
    }
}

/// Permission entry in `permit_list` for [`EntShareDirBatchAddUser`] and [`EntShareDirBatchDelUser`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntShareDirPermitEntry {
    /// Target user or department identifier (`permit_object`, typically user `uk`).
    pub permit_object: u64,
    /// Permission object type (`permit_type`, defaults to `1` for user).
    pub permit_type: u32,
}

/// Shared response envelope for enterprise shared-directory mutation endpoints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntShareDirOperationResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Optional server error message (`err_msg` or `show_msg`).
    #[serde(default, alias = "show_msg")]
    pub err_msg: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Batch-adds users or permission entries to enterprise shared directories (`/mid_enterprise_v2/api/enterprise/sharedir/batchadduser`).
///
/// Ref: `core.asar/9899.js @ 1014529, 1025668`.
///
/// # Responses
///
/// - `0`: Members added.
/// - `80009`: Partial/warning error (see `err_msg`).
#[derive(Debug, Clone, Default)]
pub struct EntShareDirBatchAddUser {
    /// Optional target `fs_id` values (`fs_ids`, JSON array).
    pub fs_ids: Option<Vec<u64>>,
    /// Optional target directory paths (`paths`, JSON array).
    pub paths: Option<Vec<RemotePath>>,
    /// Optional permission entries (`permit_list`, JSON array).
    pub permit_list: Option<Vec<EntShareDirPermitEntry>>,
    /// Optional user `uk` values (`uks`, JSON array).
    pub uks: Option<Vec<u64>>,
}

impl Endpoint for EntShareDirBatchAddUser {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/sharedir/batchadduser";
    type Response = EntShareDirOperationResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        if let Some(ref fs_ids) = self.fs_ids {
            form.push_json("fs_ids", fs_ids)?;
        }
        if let Some(ref paths) = self.paths {
            form.push_json("paths", paths)?;
        }
        if let Some(ref permit_list) = self.permit_list {
            form.push_json("permit_list", permit_list)?;
        }
        if let Some(ref uks) = self.uks {
            form.push_json("uks", uks)?;
        }
        Ok(form.into_form())
    }
}

/// Batch-removes users or permission entries from enterprise shared directories (`/mid_enterprise_v2/api/enterprise/sharedir/batchdeluser`).
///
/// Ref: `core.asar/9899.js @ 1014580, 1025323`.
///
/// # Responses
///
/// - `0`: Members removed.
/// - `80011`: Partial/warning error (see `err_msg`).
#[derive(Debug, Clone, Default)]
pub struct EntShareDirBatchDelUser {
    /// Optional target `fs_id` values (`fs_ids`, JSON array).
    pub fs_ids: Option<Vec<u64>>,
    /// Optional target directory paths (`paths`, JSON array).
    pub paths: Option<Vec<RemotePath>>,
    /// Optional permission entries (`permit_list`, JSON array).
    pub permit_list: Option<Vec<EntShareDirPermitEntry>>,
    /// Optional permission object type (`permit_type`, sent together with `permit_object`).
    pub permit_type: Option<u32>,
    /// Optional target user/object IDs (`permit_object`, JSON array).
    pub permit_object: Option<Vec<u64>>,
    /// Optional user `uk` values (`uks`, JSON array).
    pub uks: Option<Vec<u64>>,
}

impl Endpoint for EntShareDirBatchDelUser {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/sharedir/batchdeluser";
    type Response = EntShareDirOperationResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        if let Some(ref fs_ids) = self.fs_ids {
            form.push_json("fs_ids", fs_ids)?;
        }
        if let Some(ref paths) = self.paths {
            form.push_json("paths", paths)?;
        }
        if let Some(ref permit_list) = self.permit_list {
            form.push_json("permit_list", permit_list)?;
        }
        if let Some(permit_type) = self.permit_type {
            form.push("permit_type", permit_type);
            if let Some(ref permit_object) = self.permit_object {
                form.push_json("permit_object", permit_object)?;
            }
        }
        if let Some(ref uks) = self.uks {
            form.push_json("uks", uks)?;
        }
        Ok(form.into_form())
    }
}

/// Transfers ownership/admin rights of enterprise shared directories to another user (`/mid_enterprise_v2/api/enterprise/sharedir/transadmin`).
///
/// Ref: `core.asar/renderer.js @ 8406127, core.asar/1707.js @ 52122`.
///
/// # Responses
///
/// - `0`: Ownership transferred.
/// - `!= 0`: Transfer failed; inspect `err_msg` (aliased from `show_msg`).
#[derive(Debug, Clone)]
pub struct EntShareDirTransAdmin {
    /// New admin's 64-bit Baidu user ID (`to_uk`).
    pub to_uk: u64,
    /// Shared directory paths to transfer (`paths`, JSON array).
    pub paths: Vec<RemotePath>,
}

impl Endpoint for EntShareDirTransAdmin {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/sharedir/transadmin";
    type Response = EntShareDirOperationResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("to_uk", self.to_uk);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("paths", &self.paths)?;
        Ok(form.into_form())
    }
}

/// Adds users to an enterprise shared directory (`/mid_enterprise_v2/api/enterprise/sharedir/adduser`).
///
/// Ref: `core.asar/renderer.js @ 8405407, core.asar/9899.js @ 712768`.
///
/// # Responses
///
/// - `0`: Users added.
/// - `80006`: Enterprise shared folder limit reached (200).
#[derive(Debug, Clone)]
pub struct EntShareDirAddUser {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Enterprise application ID (`app_id`, `24029990`).
    pub app_id: AppId,
    /// Target shared directory path (`path`).
    pub path: RemotePath,
    /// User `uk` values to add (`uks`, JSON array).
    pub uks: Vec<u64>,
}

impl Endpoint for EntShareDirAddUser {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/sharedir/adduser";
    type Response = EntShareDirOperationResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", self.app_id).push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("cid", &self.cid)
            .push("app_id", self.app_id)
            .push("path", &self.path)
            .push_json("uks", &self.uks)?;
        Ok(form.into_form())
    }
}

/// Removes users or permission objects from an enterprise shared directory (`/mid_enterprise_v2/api/enterprise/sharedir/deluser`).
///
/// Ref: `core.asar/renderer.js @ 8405381, core.asar/9899.js @ 713174`.
///
/// # Responses
///
/// - `0`: Users removed.
/// - `!= 0`: Removal failed.
#[derive(Debug, Clone)]
pub struct EntShareDirDelUser {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Enterprise application ID (`app_id`, `24029990`).
    pub app_id: AppId,
    /// Target shared directory path (`path`).
    pub path: RemotePath,
    /// Permission object type (`permit_type`).
    pub permit_type: u32,
    /// User/object IDs to remove (`permit_object`, JSON array).
    pub permit_object: Vec<u64>,
}

impl Endpoint for EntShareDirDelUser {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/sharedir/deluser";
    type Response = EntShareDirOperationResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid).push("app_id", self.app_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("cid", &self.cid)
            .push("app_id", self.app_id)
            .push("path", &self.path)
            .push("permit_type", self.permit_type)
            .push_json("permit_object", &self.permit_object)?;
        Ok(form.into_form())
    }
}

/// Response returned by [`EntShareDirGetUser`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntShareDirGetUserResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Members with access to the enterprise shared directory (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists members of an enterprise shared directory (`/mid_enterprise_v2/api/enterprise/sharedir/getuser`).
///
/// Ref: `core.asar/renderer.js @ 6302477, 7878032`.
///
/// # Responses
///
/// - `0`: Success — returns member entries in `list[]`.
#[derive(Debug, Clone)]
pub struct EntShareDirGetUser {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Enterprise application ID (`app_id`, `24029990`).
    pub app_id: AppId,
    /// Target shared directory path (`path`).
    pub path: RemotePath,
}

impl Endpoint for EntShareDirGetUser {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/sharedir/getuser";
    type Response = EntShareDirGetUserResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("app_id", self.app_id)
            .push("path", &self.path);
        Ok(query.into_vec())
    }
}

/// Quits an enterprise shared directory (`/mid_enterprise_v2/api/enterprise/sharedir/quit`).
///
/// Ref: `core.asar/renderer.js @ 8405433, core.asar/9899.js @ 711794`.
///
/// # Responses
///
/// - `0`: Left shared directory.
/// - `!= 0`: Request failed; check `err_msg`.
#[derive(Debug, Clone)]
pub struct EntShareDirQuit {
    /// Shared directory `fs_id` (`fs_id`).
    pub fs_id: u64,
}

impl Endpoint for EntShareDirQuit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/sharedir/quit";
    type Response = EntShareDirOperationResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("fs_id", self.fs_id);
        Ok(form.into_form())
    }
}

/// Response returned by [`EntShareSet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntShareSetResponse {
    /// API status code (`0` = enterprise share link created).
    #[serde(default)]
    pub errno: i64,
    /// Short share URL (`shorturl`).
    #[serde(default)]
    pub shorturl: Option<String>,
    /// Full share URL (`link`).
    #[serde(default)]
    pub link: Option<String>,
    /// Optional share tip template (`createsharetips_ldlj`).
    #[serde(default)]
    pub createsharetips_ldlj: Option<String>,
    /// Optional trailing message (`tailmsg`).
    #[serde(default)]
    pub tailmsg: Option<String>,
    /// Optional leading message (`aheadmsg`).
    #[serde(default)]
    pub aheadmsg: Option<String>,
    /// Optional error message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Creates an enterprise share link (`/mid_enterprise_v2/share/set`).
///
/// Always sends `channel_list=[]` and `schannel=4`. Dialog-specific optional parameters (such as
/// `card_type`, `ticket`, `protect_level`, `view_cnt`) can be supplied via `extra_fields`.
///
/// Ref: `core.asar/renderer.js @ 8404230, 8407495, core.asar/2739.js @ 124073`.
///
/// # Responses
///
/// - `0`: Success — returns `shorturl` or `link`, `createsharetips_ldlj`, `tailmsg`, and `aheadmsg`.
/// - `!= 0`: Creation failed; inspect `show_msg`.
#[derive(Debug, Clone)]
pub struct EntShareSet {
    /// Paths to share (`path_list`, JSON array).
    pub path_list: Vec<RemotePath>,
    /// Extraction passcode (`pwd`).
    pub pwd: String,
    /// Share expiration period (`period`).
    pub period: i64,
    /// Public share flag (`public`).
    pub public: bool,
    /// Optional card style (`card_type`).
    pub card_type: Option<i64>,
    /// Optional download ticket JSON payload (`ticket`).
    pub ticket: Option<String>,
    /// Optional content protection level (`protect_level`).
    pub protect_level: Option<u32>,
    /// Optional view count limit (`view_cnt`).
    pub view_cnt: Option<u32>,
    /// Additional dialog form fields forwarded verbatim.
    pub extra_fields: BTreeMap<String, String>,
}

impl Endpoint for EntShareSet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/share/set";
    type Response = EntShareSetResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.extend_map(&self.extra_fields)
            .push("channel_list", "[]")
            .push("schannel", 4)
            .push_json("path_list", &self.path_list)?
            .push("pwd", &self.pwd)
            .push("period", self.period)
            .push_bool("public", self.public)
            .push_opt("card_type", self.card_type)
            .push_opt("ticket", self.ticket.as_deref())
            .push_opt("protect_level", self.protect_level)
            .push_opt("view_cnt", self.view_cnt);
        Ok(form.into_form())
    }
}

/// Response returned by [`EntShareTaskQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntShareTaskQueryResponse {
    /// API status code (`0` = status retrieved).
    #[serde(default)]
    pub errno: i64,
    /// Task state (`"pending"`, `"running"`, `"success"`, or `"failed"`).
    #[serde(default)]
    pub status: String,
    /// Inner task error code (`0` on success).
    #[serde(default)]
    pub task_errno: Option<i64>,
    /// Optional completion percentage (`0..=100`).
    #[serde(default)]
    pub progress: Option<serde_json::Value>,
    /// Additional task status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Polls an async enterprise share transfer task (`/mid_enterprise_v2/share/taskquery`).
///
/// Ref: `core.asar/renderer.js @ 6302577, core.asar/3601.js @ 22254, core.asar/1468.js @ 335958`.
///
/// # Responses
///
/// - `0`: Success — check `status`, `task_errno`, and `progress`.
#[derive(Debug, Clone)]
pub struct EntShareTaskQuery {
    /// Task ID to poll (`taskid`).
    pub taskid: u64,
    /// Enterprise application ID (`app_id`, `24029990`).
    pub app_id: AppId,
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

impl Endpoint for EntShareTaskQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/share/taskquery";
    type Response = EntShareTaskQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("taskid", self.taskid)
            .push("app_id", self.app_id)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Response returned by [`EntShareTransfer`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntShareTransferResponse {
    /// API status code (`0` = success/queued; `12` = batch/partial error).
    #[serde(default)]
    pub errno: i64,
    /// Async enterprise transfer task ID (`task_id`) when positive; poll via [`EntShareTaskQuery`].
    #[serde(default)]
    pub task_id: Option<u64>,
    /// Optional server error message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Per-item error entries when `errno == 12` (`info[]`).
    #[serde(default)]
    pub info: Vec<serde_json::Value>,
    /// Total target file count (`target_file_nums`).
    #[serde(default)]
    pub target_file_nums: Option<u64>,
    /// Duplicate conflict descriptor (`duplicated`).
    #[serde(default)]
    pub duplicated: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Transfers files from a share link into an Enterprise Netdisk directory (`/mid_enterprise_v2/share/transfer`).
///
/// Ref: `core.asar/renderer.js @ 6303048, core.asar/3601.js @ 22488, core.asar/1468.js @ 331826`.
///
/// # Responses
///
/// - `0`: Transfer completed or queued (poll `task_id` via [`EntShareTaskQuery`] when positive).
/// - `12`: Batch/partial error — inspect `info[].errno` (`-33`, `120`, `130` for file limits against `target_file_nums`).
#[derive(Debug, Clone)]
pub struct EntShareTransfer {
    /// Share ID (`shareid`).
    pub shareid: u64,
    /// Share owner's `uk` (`from`).
    pub from: u64,
    /// Enterprise application ID (`app_id`, `24029990`).
    pub app_id: AppId,
    /// Target enterprise organization ID (`cid`).
    pub cid: String,
    /// Destination organization ID (`tocid`).
    pub tocid: String,
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
    /// Optional decoded share access token (`sekey`).
    pub sekey: Option<String>,
    /// Optional duplicate policy (`ondup`).
    pub ondup: Option<OnDup>,
    /// Optional async execution mode (`async`).
    pub async_mode: Option<AsyncMode>,
    /// Shared `fs_id` values to transfer (`fsidlist`, JSON array).
    pub fsidlist: Vec<u64>,
    /// Destination directory path (`path`).
    pub path: RemotePath,
}

impl Endpoint for EntShareTransfer {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/share/transfer";
    type Response = EntShareTransferResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("shareid", self.shareid)
            .push("from", self.from)
            .push("app_id", self.app_id)
            .push("cid", &self.cid)
            .push("tocid", &self.tocid)
            .push("bdstoken", &self.bdstoken)
            .push_opt("sekey", self.sekey.as_deref())
            .push_opt("ondup", self.ondup)
            .push_opt("async", self.async_mode);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fsidlist", &self.fsidlist)?
            .push("path", &self.path);
        Ok(form.into_form())
    }
}

/// Cancels one or more external share links in an OSTP shared space (`/mid_mucw/api/ostp/share/cancel`).
///
/// Always sends `web=false` in the query string.
///
/// Ref: `core.asar/renderer.js @ 6299512, core.asar/9931.js @ 151332`.
///
/// # Responses
///
/// - `0`: Share links cancelled.
#[derive(Debug, Clone)]
pub struct OstpShareCancel {
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Share IDs to revoke (`shareid_list`, JSON array).
    pub shareid_list: Vec<u64>,
}

impl Endpoint for OstpShareCancel {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/share/cancel";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("web", "false")
            .push("bdstoken", &self.bdstoken)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("shareid_list", &self.shareid_list)?;
        Ok(form.into_form())
    }
}

/// Response returned by [`OstpShareTransfer`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpShareTransferResponse {
    /// API status code (`0` = success/queued; `12` = space limit exceeded).
    #[serde(default)]
    pub errno: i64,
    /// Async transfer task ID (`task_id`) when positive; poll via [`OstpShareTaskQuery`].
    #[serde(default)]
    pub task_id: Option<u64>,
    /// Optional server error message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Sub-error code returned when `errno == 12` (`newno`).
    #[serde(default)]
    pub newno: Option<i64>,
    /// Total target file count (`target_file_nums`).
    #[serde(default)]
    pub target_file_nums: Option<u64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Transfers files from a share link into an OSTP shared space (`/mid_mucw/api/ostp/share/sstransfer`).
///
/// Ref: `core.asar/renderer.js @ 6299025, core.asar/1468.js @ 276659, 353000`.
///
/// # Responses
///
/// - `0`: Transfer completed or queued (poll `task_id` via [`OstpShareTaskQuery`] when positive).
/// - `12`: Space limit exceeded (inspect `newno`, `show_msg`, and `target_file_nums`).
#[derive(Debug, Clone)]
pub struct OstpShareTransfer {
    /// Share ID (`shareid`).
    pub shareid: u64,
    /// Share owner's `uk` (`from`).
    pub from: u64,
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Destination OSTP `tosharedSpaceId`.
    pub to_shared_space_id: String,
    /// OSTP shared space application ID (`app_id`, `118511220`).
    pub app_id: AppId,
    /// Duplicate filename conflict policy (`ondup`).
    pub ondup: OnDup,
    /// Share access token (`sekey`).
    pub sekey: String,
    /// Optional async execution mode (`async`).
    pub async_mode: Option<AsyncMode>,
    /// Force transfer flag (`force=1` when `true`).
    pub force: bool,
    /// Shared `fs_id` values to transfer (`fsidlist`, JSON array).
    pub fsidlist: Vec<u64>,
    /// Destination directory path inside the shared space (`path`).
    pub path: RemotePath,
}

impl Endpoint for OstpShareTransfer {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/share/sstransfer";
    type Response = OstpShareTransferResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("shareid", self.shareid)
            .push("from", self.from)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("tosharedSpaceId", &self.to_shared_space_id)
            .push("app_id", self.app_id)
            .push("ondup", self.ondup)
            .push("sekey", &self.sekey)
            .push_opt("async", self.async_mode);
        if self.force {
            query.push("force", 1);
        }
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fsidlist", &self.fsidlist)?
            .push("path", &self.path);
        Ok(form.into_form())
    }
}

/// Response returned by [`OstpShareRecord`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpShareRecordResponse {
    /// API status code (`0` = success; `-6` = session expired).
    #[serde(default)]
    pub errno: i64,
    /// Active shared-space share link records (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Optional share tip template (`createsharetips_ldlj`).
    #[serde(default)]
    pub createsharetips_ldlj: Option<String>,
    /// Additional pagination metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists active external share links created in an OSTP shared space (`/mid_mucw/share/record`).
///
/// Always sends `web=1` and `is_batch=1`.
///
/// Ref: `core.asar/renderer.js @ 6299121, core.asar/9931.js @ 137229, 138431`.
///
/// # Responses
///
/// - `0`: Success — returns active share records in `list[]`.
/// - `-6`: Session expired / login required.
#[derive(Debug, Clone)]
pub struct OstpShareRecord {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Items per page (`num`, default `30`).
    pub num: u32,
    /// Sort order (`order`, e.g. `"ctime"`).
    pub order: String,
    /// Sort descending (`desc=1` when `true`).
    pub desc: bool,
}

impl Endpoint for OstpShareRecord {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/share/record";
    type Response = OstpShareRecordResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("page", self.page)
            .push("num", self.num)
            .push("web", 1)
            .push("order", &self.order)
            .push_bool("desc", self.desc)
            .push("is_batch", 1);
        Ok(query.into_vec())
    }
}

/// Response returned by [`OstpShareSet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpShareSetResponse {
    /// API status code (`0` = share link created).
    #[serde(default)]
    pub errno: i64,
    /// Short share URL (`shorturl`).
    #[serde(default)]
    pub shorturl: Option<String>,
    /// Full share URL (`link`).
    #[serde(default)]
    pub link: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Creates a share link for files inside an OSTP shared space (`/mid_mucw/share/set`).
///
/// Ref: `core.asar/renderer.js @ 6299092, mod568695, core.asar/7345.js @ 68448`.
///
/// # Responses
///
/// - `0`: Success — returns `shorturl` or `link`.
#[derive(Debug, Clone)]
pub struct OstpShareSet {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// OSTP shared space application ID (`app_id`, `118511220`).
    pub app_id: AppId,
    /// Extraction passcode (`pwd`).
    pub pwd: String,
    /// Share channel (`schannel`, typically `4`).
    pub schannel: u32,
    /// Expiration period (`period`).
    pub period: i64,
    /// Shared file paths (`path_list`, JSON array).
    pub path_list: Vec<RemotePath>,
    /// Channel list (`channel_list`, typically `"[]"`).
    pub channel_list: String,
    /// Public share flag (`public`).
    pub public: bool,
    /// Optional share memo (`memo`).
    pub memo: Option<String>,
    /// Optional view count limit (`view_cnt`).
    pub view_cnt: Option<u32>,
    /// Optional `eflag_disable` flag.
    pub eflag_disable: Option<bool>,
    /// Optional `shorturl` flag (typically `1`).
    pub shorturl: Option<u32>,
    /// Optional `is_shared_space` flag.
    pub is_shared_space: Option<u32>,
    /// Optional comment permission flag (`allow_comment_for_space`).
    pub allow_comment_for_space: Option<u32>,
    /// Optional download/transfer permission flag (`download_trans_auth_space`).
    pub download_trans_auth_space: Option<u32>,
    /// Optional watermark type (`water_mark`).
    pub water_mark: Option<String>,
    /// Optional custom watermark text (`water_mark_text`).
    pub water_mark_text: Option<String>,
}

impl Endpoint for OstpShareSet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/share/set";
    type Response = OstpShareSetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("app_id", self.app_id)
            .push_opt("download_trans_auth_space", self.download_trans_auth_space);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("pwd", &self.pwd)
            .push("schannel", self.schannel)
            .push("period", self.period)
            .push_json("path_list", &self.path_list)?
            .push("channel_list", &self.channel_list)
            .push_bool("public", self.public)
            .push_opt("memo", self.memo.as_deref())
            .push_opt("view_cnt", self.view_cnt)
            .push_opt("eflag_disable", self.eflag_disable)
            .push_opt("shorturl", self.shorturl)
            .push_opt("is_shared_space", self.is_shared_space)
            .push_opt("allow_comment_for_space", self.allow_comment_for_space)
            .push_opt("download_trans_auth_space", self.download_trans_auth_space)
            .push_opt("water_mark", self.water_mark.as_deref())
            .push_opt("water_mark_text", self.water_mark_text.as_deref());
        Ok(form.into_form())
    }
}

/// Response returned by [`OstpShareSurlInfoInRecord`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpShareSurlInfoInRecordResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Extraction password (`pwd`, `"0"` when absent).
    #[serde(default)]
    pub pwd: Option<String>,
    /// Additional share info fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Retrieves share passcode/info for a recorded OSTP shared-space share link (`/mid_mucw/share/surlinfoinrecord`).
///
/// The desktop client computes `sign = MD5("{shareid}_sharesurlinfo!@#")` (lowercase hex).
///
/// Ref: `core.asar/renderer.js @ 6299270, core.asar/9931.js`.
///
/// # Responses
///
/// - `0`: Success — returns `pwd`.
#[derive(Debug, Clone)]
pub struct OstpShareSurlInfoInRecord {
    /// Share ID (`shareid`).
    pub shareid: u64,
    /// Request signature (`sign`, lowercase hex MD5 of `"{shareid}_sharesurlinfo!@#"`).
    pub sign: String,
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
}

impl Endpoint for OstpShareSurlInfoInRecord {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/share/surlinfoinrecord";
    type Response = OstpShareSurlInfoInRecordResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("shareid", self.shareid)
            .push("sign", &self.sign)
            .push("bdstoken", &self.bdstoken)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }
}

/// Response returned by [`OstpShareTaskQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpShareTaskQueryResponse {
    /// API status code (`0` = status retrieved).
    #[serde(default)]
    pub errno: i64,
    /// Task state (`"pending"`, `"running"`, `"success"`, or `"failed"`).
    #[serde(default)]
    pub status: String,
    /// Inner task error code (`0` on success).
    #[serde(default)]
    pub task_errno: Option<i64>,
    /// Optional completion percentage (`0..=100`).
    #[serde(default)]
    pub progress: Option<serde_json::Value>,
    /// Additional task status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Polls an async OSTP shared-space share transfer task (`/mid_mucw/share/taskquery`).
///
/// Ref: `core.asar/renderer.js @ 6299368, core.asar/1468.js @ 276790, 354549`.
///
/// # Responses
///
/// - `0`: Success — check `status`, `task_errno`, and `progress`.
#[derive(Debug, Clone)]
pub struct OstpShareTaskQuery {
    /// Task ID to poll (`taskid`).
    pub taskid: u64,
    /// OSTP shared space application ID (`app_id`, `118511220`).
    pub app_id: AppId,
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
}

impl Endpoint for OstpShareTaskQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/share/taskquery";
    type Response = OstpShareTaskQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("taskid", self.taskid)
            .push("app_id", self.app_id)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }
}

/// Response returned by [`ShareBatchStreaming`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareBatchStreamingResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Returned batch streaming payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional batch streaming response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Requests batch streaming playlists for shared files (`POST /share/batch/streaming`).
///
/// `kernel.dll @ 0x1804ad250` builds `https://pan.baidu.com/share/batch/streaming?check_blue=1&type=<type>`,
/// appends the `PcsKernelRand` signing suffix via `sub_1807E3A80`, appends `&vip=2&esl=1&isplayer=1`,
/// and sends a form body containing `fsids=[...]&shareid=<id>&pwd=<pwd>|sekey=<sekey>&uk=<uk>`.
/// Uses [`TransportProfile::PcsKernel`] with `host_override` set to `https://pan.baidu.com`.
///
/// Ref: `kernel.dll @ 0x1804ad250, 0x1807e3a80`.
///
/// # Responses
///
/// - `0`: Success — returns streaming entries or metadata.
#[derive(Debug, Clone)]
pub struct ShareBatchStreaming {
    /// Requested streaming profile (`type`).
    pub stream_type: String,
    /// Shared file IDs (`fsids`, JSON array).
    pub fsids: Vec<u64>,
    /// Numeric share ID (`shareid`).
    pub shareid: u64,
    /// Extraction password (`pwd`). When non-empty, `pwd` is sent instead of `sekey`.
    pub pwd: Option<String>,
    /// Share access token (`sekey`). Sent when `pwd` is `None` or empty.
    pub sekey: Option<String>,
    /// Share owner's 64-bit user ID (`uk`).
    pub uk: u64,
}

impl Endpoint for ShareBatchStreaming {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PcsKernel;
    const PATH: &'static str = "/share/batch/streaming";
    type Response = ShareBatchStreamingResponse;

    fn host_override(&self) -> Option<&str> {
        Some(Host::Pan.base_url())
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("check_blue", 1)
            .push("type", &self.stream_type)
            .push("vip", 2)
            .push("esl", 1)
            .push("isplayer", 1);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fsids", &self.fsids)?
            .push("shareid", self.shareid);
        match self.pwd.as_deref() {
            Some(pwd) if !pwd.is_empty() => {
                form.push("pwd", pwd);
            }
            _ => {
                form.push("sekey", self.sekey.as_deref().unwrap_or_default());
            }
        }
        form.push("uk", self.uk);
        Ok(form.into_form())
    }
}

/// Nested payload returned by [`FcbNoteShareCreate`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FcbNoteShareCreateData {
    /// Generated note share URL (`link`).
    #[serde(default)]
    pub link: Option<String>,
    /// Share text ready for clipboard copy (`sharetips`).
    #[serde(default)]
    pub sharetips: Option<String>,
    /// Additional note share fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`FcbNoteShareCreate`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FcbNoteShareCreateResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Nested note share payload (`data`).
    #[serde(default)]
    pub data: Option<FcbNoteShareCreateData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Creates a share link for an AI/FCB note (`/fcbnote/share/create`).
///
/// Ref: `core.asar/main.js @ 77060, core.asar/4451.js @ 20250, video_player.asar/renderer.js @ 1561128`.
///
/// # Responses
///
/// - `0`: Success — returns `data.link` and `data.sharetips`.
#[derive(Debug, Clone)]
pub struct FcbNoteShareCreate {
    /// Note file ID (`nfsid`).
    pub nfsid: u64,
}

impl Endpoint for FcbNoteShareCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/fcbnote/share/create";
    type Response = FcbNoteShareCreateResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("nfsid", self.nfsid);
        Ok(form.into_form())
    }
}

/// Nested payload returned by [`FcbNoteShareEstablish`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FcbNoteShareEstablishData {
    /// Published target URL (`link`).
    #[serde(default)]
    pub link: Option<String>,
    /// Additional establish metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`FcbNoteShareEstablish`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FcbNoteShareEstablishResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Nested publish payload (`data`).
    #[serde(default)]
    pub data: Option<FcbNoteShareEstablishData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Establishes/publishes an AI/FCB note share to an external target (`/fcbnote/share/establish`).
///
/// Ref: `core.asar/main.js @ 77110, core.asar/4451.js @ 19655, video_player.asar/renderer.js @ 1561169`.
///
/// # Responses
///
/// - `0`: Success — returns `data.link`.
#[derive(Debug, Clone)]
pub struct FcbNoteShareEstablish {
    /// Note file ID (`nfsid`).
    pub nfsid: u64,
    /// Publish target (`to`, e.g. `"k"` for Wenku).
    pub to: String,
}

impl Endpoint for FcbNoteShareEstablish {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/fcbnote/share/establish";
    type Response = FcbNoteShareEstablishResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("nfsid", self.nfsid).push("to", &self.to);
        Ok(form.into_form())
    }
}

/// Response returned by [`SharePset`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SharePsetResponse {
    /// API status code (`0` = share created).
    #[serde(default)]
    pub errno: i64,
    /// Full share URL (`link`).
    #[serde(default)]
    pub link: Option<String>,
    /// Short share URL (`shorturl`).
    #[serde(default)]
    pub shorturl: Option<String>,
    /// Additional response fields (including server-returned `shareid` when present).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Creates a share link via the legacy/private `/share/pset` endpoint.
///
/// Ref: `core.asar/main.js @ 69314, core.asar/renderer.js @ 6308228, video_player.asar/main.js @ 94445`.
///
/// # Responses
///
/// - `0`: Success — returns `link`, `shorturl`, and optional `shareid` in `extra`.
#[derive(Debug, Clone)]
pub struct SharePset {
    /// JSON array of `fs_id` values (`fid_list`).
    pub fid_list: Vec<u64>,
    /// Share channel (`schannel`).
    pub schannel: u32,
    /// Channel list (`channel_list`, typically `"[]"`).
    pub channel_list: String,
    /// Extraction passcode (`pwd`).
    pub pwd: String,
    /// Expiration period (`period`).
    pub period: i64,
    /// Short URL flag (`shorturl`, typically `1`).
    pub shorturl: u32,
}

impl Endpoint for SharePset {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/pset";
    type Response = SharePsetResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fid_list", &self.fid_list)?
            .push("schannel", self.schannel)
            .push("channel_list", &self.channel_list)
            .push("pwd", &self.pwd)
            .push("period", self.period)
            .push("shorturl", self.shorturl);
        Ok(form.into_form())
    }
}

/// Response returned by [`ShareRiskLabel`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareRiskLabelResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Risk detection flag (`0` = poll `taskid` from `extra`; `1` = risky).
    #[serde(default)]
    pub hit_risklabel: Option<i64>,
    /// Additional risk-label fields (including async `taskid` when `hit_risklabel == 0`).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Checks whether a shared link triggers a risk-label warning (`/share/risklabel`).
///
/// Ref: `core.asar/main.js @ 77691, core.asar/renderer.js @ 6314664, core.asar/1468.js @ 375918`.
///
/// # Responses
///
/// - `0`: Success — inspect `hit_risklabel` (`1` = show risk warning; `0` = poll `taskid` in `extra` via [`ShareTaskQuery`]).
#[derive(Debug, Clone)]
pub struct ShareRiskLabel {
    /// Share owner's 64-bit user ID (`uk`).
    pub uk: u64,
    /// Share identifier (`share_id`).
    pub share_id: u64,
    /// Optional extraction password (`pwd`).
    pub pwd: Option<String>,
}

impl Endpoint for ShareRiskLabel {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/risklabel";
    type Response = ShareRiskLabelResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("uk", self.uk)
            .push("share_id", self.share_id)
            .push_opt("pwd", self.pwd.as_deref());
        Ok(query.into_vec())
    }
}

/// Queries share tags (`/api/sharetag/query`).
///
/// The renderer wrapper (`core.asar/renderer.js @ 6313285`) hashes the incoming `sign` value with
/// MD5 before sending it alongside any forwarded caller parameters.
///
/// Ref: `core.asar/main.js @ 76579, core.asar/renderer.js @ 6313285, video_player.asar/main.js @ 100398`.
///
/// # Responses
///
/// - `0`: Success — dynamic fields are captured in [`GenericPanResponse::extra`].
#[derive(Debug, Clone)]
pub struct ShareTagQuery {
    /// Hex MD5 request signature (`sign`).
    pub sign: String,
    /// Additional query parameters forwarded by the caller.
    pub extra_params: BTreeMap<String, String>,
}

impl Endpoint for ShareTagQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/sharetag/query";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .extend_map(&self.extra_params)
            .push("sign", &self.sign);
        Ok(query.into_vec())
    }
}

/// Nested payload returned by [`ShareTransferLaunch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareTransferLaunchData {
    /// Whether auto-transfer has been launched for the current account (`has_launch`).
    #[serde(default)]
    pub has_launch: Option<bool>,
    /// Additional launch status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`ShareTransferLaunch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareTransferLaunchResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Nested auto-transfer launch status (`data`).
    #[serde(default)]
    pub data: Option<ShareTransferLaunchData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries whether SVIP auto-transfer has been launched for the user (`/share/transfer/launch`).
///
/// Ref: `core.asar/main.js @ 79097, core.asar/2842.js#m143908`.
///
/// # Responses
///
/// - `0`: Success — check `data.has_launch`.
#[derive(Debug, Clone, Default)]
pub struct ShareTransferLaunch;

impl Endpoint for ShareTransferLaunch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/transfer/launch";
    type Response = ShareTransferLaunchResponse;
}

/// Nested payload returned by [`ShareTransferSwitch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareTransferSwitchData {
    /// Updated auto-transfer state (`auto_transfer`).
    #[serde(default)]
    pub auto_transfer: Option<i64>,
    /// Additional switch metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`ShareTransferSwitch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareTransferSwitchResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Nested switch result (`data`).
    #[serde(default)]
    pub data: Option<ShareTransferSwitchData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Toggles auto-transfer for a shared link (`/share/transfer/switch`).
///
/// Ref: `core.asar/main.js @ 77771, core.asar/1468.js @ 369050`.
///
/// # Responses
///
/// - `0`: Success — returns `data.auto_transfer`.
#[derive(Debug, Clone)]
pub struct ShareTransferSwitch {
    /// Share identifier (`share_id`).
    pub share_id: u64,
    /// Share owner's 64-bit user ID (`share_uk`).
    pub share_uk: u64,
    /// Target auto-transfer toggle (`auto_transfer`).
    pub auto_transfer: i64,
}

impl Endpoint for ShareTransferSwitch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/share/transfer/switch";
    type Response = ShareTransferSwitchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("share_id", self.share_id)
            .push("share_uk", self.share_uk)
            .push("auto_transfer", self.auto_transfer);
        Ok(query.into_vec())
    }
}
