//! Enterprise Netdisk (`mid_enterprise_v2`, ACP permissions, and APAAS transcoding) endpoints.

use crate::api::fs::FileManagerOpera;
use crate::api::upload::{PartCommitEntry, PrecreateResponse, RapidUploadResponse};
use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{
    AppId, FileCategory, GenericPanResponse, HexMd5Lower, RemotePath, SortOrder, UploadRtype,
};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Lists files inside an Enterprise Netdisk directory (`/mid_enterprise_v2/api/list`).
///
/// Ref: `browserengine.dll @ 0x181843130, 0x180494ee0`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]` (or `data.list`), optional `errmsg`, and optional `has_more`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseList {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target enterprise directory path (`dir`).
    pub dir: RemotePath,
    /// 1-based page number.
    pub page: u32,
    /// Entries per page.
    pub num: u32,
    /// Optional workspace scope (`"workspace"`).
    pub product_type: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseFileListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional server error message (`errmsg` in list/search/sharedir; `err_msg` in categorylist/filesgetbytag).
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Enterprise file and directory entries (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Alternative file array key used by search/category endpoints (`filelist[]`).
    #[serde(default)]
    pub filelist: Vec<serde_json::Value>,
    /// Detailed file metadata entries (`info[]`, returned by `filemetas`).
    #[serde(default)]
    pub info: Vec<serde_json::Value>,
    /// Whether additional pages remain (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional enterprise pagination or permission metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/list";
    type Response = EnterpriseFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push("dir", &self.dir)
            .push("page", self.page)
            .push("num", self.num)
            .push_opt("product_type", self.product_type.as_deref());
        Ok(query.into_vec())
    }
}

/// Searches files inside an Enterprise Netdisk organization (`/mid_enterprise_v2/api/search`).
///
/// Ref: `browserengine.dll @ 0x181844c70, 0x1804a0b40`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]`, optional `errmsg`, and optional `has_more`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseSearch {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// UTF-8 search keyword (`key`).
    pub key: String,
    /// 1-based page number.
    pub page: u32,
    /// Entries per page.
    pub num: u32,
    /// Optional directory scope (`dir`).
    pub dir: Option<RemotePath>,
    /// Optional file category filter (`category`).
    pub category: Option<FileCategory>,
    /// Optional enterprise tag ID filter (`tag_id`).
    pub tag_id: Option<u64>,
}

impl Endpoint for EnterpriseSearch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/search";
    type Response = EnterpriseFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push("key", &self.key)
            .push("page", self.page)
            .push("num", self.num)
            .push_opt("dir", self.dir.as_ref())
            .push_opt("category", self.category)
            .push_opt("tag_id", self.tag_id);
        Ok(query.into_vec())
    }
}

/// Lists Enterprise Netdisk files by category (`/mid_enterprise_v2/api/categorylist`).
///
/// Returns entries under `info[]` (not `list[]` or `filelist[]`) and error messages under `err_msg` (not `errmsg`).
///
/// Ref: `browserengine.dll @ 0x1818431f0, 0x1805b7680`.
///
/// # Responses
///
/// - `0`: Success - returns `info[]` and optional `has_more`.
/// - `!= 0`: Request failed (message in `err_msg`).
#[derive(Debug, Clone)]
pub struct EnterpriseCategoryList {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target file category (`1`..`7`).
    pub category: FileCategory,
    /// 1-based page number.
    pub page: u32,
    /// Entries per page.
    pub num: u32,
}

impl Endpoint for EnterpriseCategoryList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/categorylist";
    type Response = EnterpriseFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push("page", self.page)
            .push("num", self.num)
            .push("category", self.category);
        Ok(query.into_vec())
    }
}

/// Lists Enterprise Netdisk files tagged with `tag_id` (`/mid_enterprise_v2/api/filesgetbytag`).
///
/// Returns entries under `list[]` and error messages under `err_msg` (not `errmsg`).
///
/// Ref: `browserengine.dll @ 0x181843250, 0x1805b5c70`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]` and optional `has_more`.
/// - `!= 0`: Request failed (message in `err_msg`).
#[derive(Debug, Clone)]
pub struct EnterpriseFilesGetByTag {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Enterprise tag ID (`tag_id`).
    pub tag_id: u64,
    /// 1-based page number.
    pub page: u32,
    /// Entries per page.
    pub num: u32,
}

impl Endpoint for EnterpriseFilesGetByTag {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/filesgetbytag";
    type Response = EnterpriseFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push("page", self.page)
            .push("num", self.num)
            .push("tag_id", self.tag_id);
        Ok(query.into_vec())
    }
}

/// Fetches basic file metadata by `fsids` inside Enterprise Netdisk (`/mid_enterprise_v2/api/basicfilemetas`).
///
/// Form body: `fsids=[...]`.
///
/// Ref: `browserengine.dll @ 0x1805b2940, 0x1805b2fd0`.
///
/// # Responses
///
/// - `0`: Success - returns basic metadata JSON payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseBasicFileMetas {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// JSON array of enterprise `fs_id` values (`fsids`).
    pub fsids: Vec<u64>,
}

impl Endpoint for EnterpriseBasicFileMetas {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/basicfilemetas";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fsids", &self.fsids)?;
        Ok(form.into_form())
    }
}

/// Performs batch copy, move, rename, or delete in Enterprise Netdisk (`/mid_enterprise_v2/api/filemanager`).
///
/// Ref: `browserengine.dll @ 0x1804b7aa0, 0x1805b43a0`.
///
/// # Responses
///
/// - `0`: Success - returns batch operation status.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseFileManager {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Batch operation (`copy`, `move`, `rename`, or `delete`).
    pub opera: FileManagerOpera,
    /// JSON-encoded array of paths or `{ path, dest, newname, ondup, base_revision }` descriptors.
    pub filelist: serde_json::Value,
    /// Optional JSON array of workspace file revisions (`filerevisionlist`).
    pub filerevisionlist: Option<serde_json::Value>,
}

impl Endpoint for EnterpriseFileManager {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/filemanager";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("opera", self.opera)
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("filelist", &self.filelist)?;
        if let Some(ref revs) = self.filerevisionlist {
            form.push_json("filerevisionlist", revs)?;
        }
        Ok(form.into_form())
    }
}

/// Commits an uploaded file or creates a directory in Enterprise Netdisk (`/mid_enterprise_v2/api/create?a=commit`).
///
/// Ref: `browserengine.dll @ 0x1804b4a80, 0x1804b4ed0`.
///
/// # Responses
///
/// - `0`: Success - returns `fs_id`, `ctime`, `mtime`, optional `cur_revision`, optional `category`, `status`, `isdir`, `path`, and optional `name`.
/// - `!= 0`: Request failed (optional `errmsg`).
#[derive(Debug, Clone)]
pub struct EnterpriseCreateCommit {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target enterprise remote path (`path`).
    pub path: RemotePath,
    /// File size in bytes (`0` for directories).
    pub size: u64,
    /// `true` to create a directory (`isdir=1`), `false` to commit a file (`isdir=0`).
    pub isdir: bool,
    /// JSON array of chunk MD5 hashes (`[]` for directories).
    pub block_list: Vec<HexMd5Lower>,
    /// Duplicate filename strategy (`0`=fail, `1`=rename, `3`=overwrite).
    pub rtype: UploadRtype,
    /// Optional multipart `uploadid` when committing an uploaded file.
    pub uploadid: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseCreateCommitResponse {
    /// API status code (`0` = committed).
    #[serde(default)]
    pub errno: i64,
    /// Optional human-readable error message (`errmsg`).
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Newly assigned 64-bit file or directory ID (`fs_id`).
    #[serde(default)]
    pub fs_id: Option<u64>,
    /// Server creation Unix timestamp in seconds (`ctime`).
    #[serde(default)]
    pub ctime: Option<u64>,
    /// Server modification Unix timestamp in seconds (`mtime`).
    #[serde(default)]
    pub mtime: Option<u64>,
    /// Current revision number of the committed enterprise file (`cur_revision`).
    #[serde(default)]
    pub cur_revision: Option<u64>,
    /// Commit status code (`status`).
    #[serde(default)]
    pub status: Option<i64>,
    /// `1` if the created entry is a directory, `0` if a file (`isdir`).
    #[serde(default)]
    pub isdir: Option<u8>,
    /// Committed remote POSIX path (`path`).
    #[serde(default)]
    pub path: Option<String>,
    /// Committed entry basename (`name`).
    #[serde(default)]
    pub name: Option<String>,
    /// Optional server-assigned file category code (`category`).
    #[serde(default)]
    pub category: Option<i64>,
    /// Additional commit metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseCreateCommit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/mid_enterprise_v2/api/create";
    type Response = EnterpriseCreateCommitResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("a", "commit")
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("size", self.size)
            .push_bool("isdir", self.isdir)
            .push_json("block_list", &self.block_list)?
            .push("method", "post")
            .push("rtype", self.rtype)
            .push_opt("uploadid", self.uploadid.as_deref());
        Ok(form.into_form())
    }
}

/// Polls an async Enterprise Netdisk task (`/mid_enterprise_v2/api/taskquery`).
///
/// Ref: `browserengine.dll @ 0x181845bb0, 0x1804ba3b0`.
///
/// # Responses
///
/// - `0`: Success - returns async task status (see [`crate::api::share::ShareTaskQueryResponse`]).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseTaskQuery {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Async operation task ID (`taskid`).
    pub taskid: u64,
}

impl Endpoint for EnterpriseTaskQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/taskquery";
    type Response = crate::api::share::ShareTaskQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("taskid", self.taskid)
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Lists enterprise shared directories (`/mid_enterprise_v2/api/enterprise/sharedir/getlist`).
///
/// Ref: `browserengine.dll @ 0x181843360, 0x1805ad3f0`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]`, optional `errmsg`, and `has_more`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseShareDirGetList {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// 0-based offset.
    pub start: u32,
    /// Entries per page.
    pub limit: u32,
    /// Sort order (`name`, `time`, or `size`).
    pub order: SortOrder,
    /// Descending flag (`0` or `1`).
    pub desc: bool,
}

impl Endpoint for EnterpriseShareDirGetList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/sharedir/getlist";
    type Response = EnterpriseFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push("start", self.start)
            .push("limit", self.limit)
            .push("order", self.order)
            .push_bool("desc", self.desc);
        Ok(query.into_vec())
    }
}

/// Lists protected system directories inside an Enterprise Netdisk organization
/// (`/mid_enterprise_v2/api/enterprise/permit/systemdirlist`).
///
/// Ref: `browserengine.dll @ 0x181844ba0, 0x1805b1c30`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]` directory descriptors.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseSystemDirList {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseSystemDirListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Enterprise system/root directory descriptors with permission flags (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseSystemDirList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/permit/systemdirlist";
    type Response = EnterpriseSystemDirListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Queries customized ACP file-permission policies (`/enterprise/acp/entfilepermit/queryCustomizedPermit`, `product_id=10000`).
///
/// Ref: `browserengine.dll @ 0x181844b40, 0x1805b0de0`.
///
/// # Responses
///
/// - `0`: Success - returns `data` permission policy payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseQueryCustomizedPermit {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseQueryCustomizedPermitResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Customized ACP permission policy matrix (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseQueryCustomizedPermit {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/enterprise/acp/entfilepermit/queryCustomizedPermit";
    type Response = EnterpriseQueryCustomizedPermitResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid).push("product_id", 10_000);
        Ok(query.into_vec())
    }
}

/// Queries ACP file-permission conflict metadata (`/enterprise/acp/filepermit/conflictinfo`).
///
/// Ref: `browserengine.dll @ 0x181846440, 0x18096b090`.
///
/// # Responses
///
/// - `0`: Success - returns permission conflict JSON payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterprisePermitConflictInfo {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

impl Endpoint for EnterprisePermitConflictInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/enterprise/acp/filepermit/conflictinfo";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// File ID entry submitted inside `file_list` for [`EnterpriseApaasTranscodingStart`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApaasTranscodingFsidItem {
    /// 64-bit unique file ID (`fsid`) to transcode (e.g. `.dwg` or `.psd`).
    pub fsid: u64,
}

/// Starts an enterprise APAAS preview transcoding job (`/mid_enterprise_v2/apaas/transcoding/start`).
///
/// Supported conversion types (`conv_type`): `.dwg` = `13`, `.psd` = `14`.
/// JSON body: `{ "service_id": 0, "conv_type": <int>, "file_list": [{ "fsid": <u64> }] }`.
///
/// Ref: `EntBaiduNetdiskImageViewer.exe @ 0x14000d120`.
///
/// # Responses
///
/// - `0`: Success - transcoding job started.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseApaasTranscodingStart {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// APAAS transcoding service ID (`0` default).
    pub service_id: u32,
    /// Target conversion type code (`conv_type`, e.g. `.dwg` / `.psd`).
    pub conv_type: i32,
    /// JSON array of `{ fsid }` file entries to transcode (`file_list`).
    pub file_list: Vec<ApaasTranscodingFsidItem>,
}

impl Endpoint for EnterpriseApaasTranscodingStart {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/apaas/transcoding/start";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "service_id": self.service_id,
            "conv_type": self.conv_type,
            "file_list": self.file_list,
        })))
    }
}

/// Polls enterprise APAAS transcoding task progress (`/mid_enterprise_v2/apaas/transcoding/process`).
///
/// JSON body: `{ "taskids": ["..."] }`.
///
/// Ref: `EntBaiduNetdiskImageViewer.exe @ 0x14000e0d0`.
///
/// # Responses
///
/// - `0`: Success - returns task progress payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseApaasTranscodingProcess {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// JSON array of APAAS transcoding task ID strings (`taskids`).
    pub taskids: Vec<String>,
}

impl Endpoint for EnterpriseApaasTranscodingProcess {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/apaas/transcoding/process";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "taskids": self.taskids,
        })))
    }
}

/// File entry submitted inside `files` for [`EnterpriseApaasTranscodingFiles`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApaasTranscodingFileItem {
    /// 64-bit unique file ID (`fsid`).
    pub fsid: u64,
    /// Target output conversion type code (`convert_type`).
    pub convert_type: i32,
}

/// Queries transcoded preview output files for an enterprise APAAS job (`/mid_enterprise_v2/apaas/transcoding/files`).
///
/// Supported conversion types (`convert_type`): `.dwg` = `13`, `.psd` = `14` (other extensions use `0`).
/// Maximum batch size is `10` items per request.
/// JSON body: `{ "files": [{ "fsid": <u64>, "convert_type": <int> }] }`.
///
/// Ref: `EntBaiduNetdiskImageViewer.exe @ 0x14000d910`.
///
/// # Responses
///
/// - `0`: Success - returns transcoded file metadata.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseApaasTranscodingFiles {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// JSON array of `{ fsid, convert_type }` entries (up to 10 items per batch, `files`).
    pub files: Vec<ApaasTranscodingFileItem>,
}

impl Endpoint for EnterpriseApaasTranscodingFiles {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/apaas/transcoding/files";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "files": self.files,
        })))
    }
}

/// Attempts instant server-side deduplication upload in Enterprise Netdisk
/// (`/mid_enterprise_v2/api/rapidupload`, same form contract as [`crate::api::upload::RapidUpload`]).
///
/// Ref: `bnusdk.dll @ 0x18028f250`.
///
/// # Responses
///
/// - `0`: Success - rapid-upload check completed (see [`RapidUploadResponse`]).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseRapidUpload {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target enterprise remote path (`path`).
    pub path: RemotePath,
    /// Exact file size in bytes (`content-length`).
    pub content_length: u64,
    /// Complete file MD5 (`content-md5`).
    pub content_md5: HexMd5Lower,
    /// First-256 KiB slice MD5 (`slice-md5`).
    pub slice_md5: HexMd5Lower,
    /// Duplicate filename strategy (`UploadRtype`).
    pub rtype: UploadRtype,
    /// Optional local creation Unix timestamp (`local_ctime`).
    pub local_ctime: Option<u64>,
    /// Optional local modification Unix timestamp (`local_mtime`).
    pub local_mtime: Option<u64>,
}

impl Endpoint for EnterpriseRapidUpload {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/mid_enterprise_v2/api/rapidupload";
    type Response = RapidUploadResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("content-length", self.content_length)
            .push("autoinit", 1)
            .push("method", "post")
            .push("rtype", self.rtype)
            .push("content-md5", &self.content_md5)
            .push("slice-md5", &self.slice_md5)
            .push_opt("local_ctime", self.local_ctime)
            .push_opt("local_mtime", self.local_mtime);
        Ok(form.into_form())
    }
}

/// Initializes a chunked upload session in Enterprise Netdisk (`/mid_enterprise_v2/api/precreate`).
///
/// Ref: `bnusdk.dll @ 0x18028dfa0`.
///
/// # Responses
///
/// - `0`: Success - returns precreate session metadata (see [`PrecreateResponse`]).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterprisePrecreate {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target enterprise remote path (`path`).
    pub path: RemotePath,
    /// Total file size in bytes (`size`).
    pub size: u64,
    /// `0`=file, `1`=directory (`isdir`).
    pub isdir: bool,
    /// Duplicate filename strategy (`UploadRtype`).
    pub rtype: UploadRtype,
    /// JSON array of chunk MD5 hashes (`block_list`).
    pub block_list: Vec<HexMd5Lower>,
    /// Optional full file MD5 (`content-md5`).
    pub content_md5: Option<HexMd5Lower>,
    /// Optional first-256 KiB slice MD5 (`slice-md5`).
    pub slice_md5: Option<HexMd5Lower>,
    /// Optional local creation Unix timestamp (`local_ctime`).
    pub local_ctime: Option<u64>,
    /// Optional local modification Unix timestamp (`local_mtime`).
    pub local_mtime: Option<u64>,
}

impl Endpoint for EnterprisePrecreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/mid_enterprise_v2/api/precreate";
    type Response = PrecreateResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("size", self.size)
            .push_bool("isdir", self.isdir)
            .push("autoinit", 1)
            .push("method", "post")
            .push("rtype", self.rtype)
            .push_json("block_list", &self.block_list)?
            .push_opt("content-md5", self.content_md5.as_ref())
            .push_opt("slice-md5", self.slice_md5.as_ref())
            .push_opt("local_ctime", self.local_ctime)
            .push_opt("local_mtime", self.local_mtime);
        Ok(form.into_form())
    }
}

#[derive(Serialize)]
struct EnterprisePartInfoEnvelope<'a> {
    part_info: &'a [PartCommitEntry],
}

/// Registers completed upload chunks in Enterprise Netdisk (`/mid_enterprise_v2/api/partcommit`).
///
/// Serializes `part_info={"part_info":[{"part_id":...,"part_size":...,"part_md5":"...","part_crc32":...}]}`.
///
/// Ref: `bnusdk.dll @ 0x18028d430, 0x18021fd20`.
///
/// # Responses
///
/// - `0`: Success - chunk batch committed.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterprisePartCommit {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Batch of uploaded chunk descriptors (`part_id`, `part_size`, `part_md5`, `part_crc32`) serialized inside `{"part_info":[...]}`.
    pub part_info: Vec<PartCommitEntry>,
}

impl Endpoint for EnterprisePartCommit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/mid_enterprise_v2/api/partcommit";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json(
            "part_info",
            &EnterprisePartInfoEnvelope {
                part_info: &self.part_info,
            },
        )?;
        Ok(form.into_form())
    }
}

/// Queries committed chunk indices for resuming an Enterprise Netdisk upload (`/mid_enterprise_v2/api/getpartlist`).
///
/// Ref: `bnusdk.dll @ 0x18028d9a0, 0x180220940`.
///
/// # Responses
///
/// - `0`: Success - returns committed `part_list[]` entries with `part_id`, `part_md5`, `part_crc32`, and `part_size` (see [`crate::api::upload::GetPartListResponse`]).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseGetPartList {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target enterprise remote path (`path`).
    pub path: RemotePath,
    /// Multipart `uploadid` from [`EnterprisePrecreate`].
    pub uploadid: String,
    /// 0-based chunk indices to check (`part_list=[0,1,...]`).
    pub part_list: Vec<u32>,
}

impl Endpoint for EnterpriseGetPartList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/mid_enterprise_v2/api/getpartlist";
    type Response = crate::api::upload::GetPartListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push_json("part_list", &self.part_list)?
            .push("uploadid", &self.uploadid)
            .push("method", "post");
        Ok(form.into_form())
    }
}

/// Checks if the current user is a potential enterprise organization member
/// (`/api/enterprise/organization/isorgpotentialuser`).
///
/// Ref: `browserengine.dll @ 0x180adfdf0`.
///
/// # Responses
///
/// - `0`: Success - returns potential-enterprise eligibility payload.
/// - `!= 0`: Request failed.
///
/// # Example
/// ```ignore
/// let res = client.execute(&enterprise::IsOrgPotentialUser {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct IsOrgPotentialUser {}

impl Endpoint for IsOrgPotentialUser {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/enterprise/organization/isorgpotentialuser";
    type Response = GenericPanResponse;
}

/// Queries the user's enterprise organization profile (`/mid_enterprise_v2/api/enterprise/organization`).
///
/// Ref: `browserengine.dll @ 0x180adfdf0`.
///
/// # Responses
///
/// - `0`: Success - returns enterprise organization metadata.
/// - `!= 0`: Request failed.
///
/// # Example
/// ```ignore
/// let org = client.execute(&enterprise::EnterpriseOrganization {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct EnterpriseOrganization {}

impl Endpoint for EnterpriseOrganization {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/organization";
    type Response = GenericPanResponse;
}

/// Appends an enterprise file operation audit record
/// (`/mid_enterprise_v2/api/enterprise/log/file/addrecord`).
///
/// Form body: `path`, `op_type`, `op_time`. Status is returned in `err_no` (with underscore, not `errno`).
///
/// Ref: `browserengine.dll @ 0x1805bdf80, 0x1809f2860, 0x1809f2a80, 0x1809f2e00`.
///
/// # Responses
///
/// - `0`: Success - audit record recorded (`err_no`).
/// - `!= 0`: `err_no` / `error_code`: request failed.
///
/// # Example
/// ```ignore
/// let res = client.execute(&enterprise::EnterpriseLogFileAddRecord {
///     cid: "org_1".into(),
///     path: RemotePath::new("/org/file.pdf")?,
///     op_type: 1,
///     op_time: 1_700_000_000,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EnterpriseLogFileAddRecord {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target enterprise file path (`path`).
    pub path: RemotePath,
    /// Numeric operation type code (`op_type`).
    pub op_type: i32,
    /// Operation Unix timestamp in seconds (`op_time`).
    pub op_time: i64,
}

impl Endpoint for EnterpriseLogFileAddRecord {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/log/file/addrecord";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("op_type", self.op_type)
            .push("op_time", self.op_time);
        Ok(form.into_form())
    }
}

/// Enterprise batch precreate for small-file uploads (`/mid_enterprise_v2/api/batchprecreate`).
///
/// Form parameter `param` contains `file_info` entries with `path`, `target_path`, `size`, `isdir`,
/// `content-md5`, `slice-md5`, `block_list`, `local_mtime`, and `local_ctime`.
///
/// Ref: `bnusdk.dll @ 0x18028a160, 0x1801e55a0`.
///
/// # Responses
///
/// - `0`: Success - returns `uploadid` and `file_res[]`.
/// - `!= 0`: Request failed.
///
/// # Example
/// ```ignore
/// let res = client.execute(&enterprise::EnterpriseBatchPrecreate {
///     param: serde_json::json!({ "file_info": [] }).to_string(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EnterpriseBatchPrecreate {
    /// JSON-serialized batch file descriptors (`param`).
    pub param: String,
}

impl Endpoint for EnterpriseBatchPrecreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/mid_enterprise_v2/api/batchprecreate";
    type Response = crate::api::upload::BatchUploadResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("param", &self.param);
        Ok(form.into_form())
    }
}

/// Enterprise batch file-list rapid-upload check (`/mid_enterprise_v2/api/getfilelist`).
///
/// Form parameter `param` wraps `uploadid` and `file_info` keyed by task ID with `path`, `md5`, `slice_md5`, and `size`.
///
/// Ref: `bnusdk.dll @ 0x18028c8c0, 0x1801e4b60`.
///
/// # Responses
///
/// - `0`: Success - returns `file_res[]` (`hit`, `info`).
/// - `!= 0`: Request failed.
///
/// # Example
/// ```ignore
/// let res = client.execute(&enterprise::EnterpriseGetFileList {
///     param: serde_json::json!({ "file_info": [] }).to_string(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EnterpriseGetFileList {
    /// JSON-serialized batch lookup payload (`param`).
    pub param: String,
}

impl Endpoint for EnterpriseGetFileList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/mid_enterprise_v2/api/getfilelist";
    type Response = crate::api::upload::BatchUploadResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("param", &self.param);
        Ok(form.into_form())
    }
}

/// Enterprise batch upload commit (`/mid_enterprise_v2/api/batchcreate`).
///
/// Form parameter `param` wraps `uploadid` and `file_info` entries containing `path`, `target_path`,
/// `size`, `local_mtime`, `local_ctime`, `content-md5`, `isdir`, and `block_list`.
///
/// Ref: `bnusdk.dll @ 0x180289ba0, 0x1801e3640`.
///
/// # Responses
///
/// - `0`: Success - returns created enterprise file metadata.
/// - `!= 0`: Request failed.
///
/// # Example
/// ```ignore
/// let res = client.execute(&enterprise::EnterpriseBatchCreate {
///     param: serde_json::json!({ "file_info": [] }).to_string(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EnterpriseBatchCreate {
    /// JSON-serialized batch commit payload (`param`).
    pub param: String,
}

impl Endpoint for EnterpriseBatchCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/mid_enterprise_v2/api/batchcreate";
    type Response = crate::api::upload::BatchUploadResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("param", &self.param);
        Ok(form.into_form())
    }
}

/// Fetches detailed metadata for enterprise files by `fsids` (`/mid_enterprise_v2/api/filemetas`).
///
/// Ref: `EntBaiduNetdiskImageViewer.exe @ 0x140013b80`.
///
/// # Responses
///
/// - `0`: Success - returns `info[]` metadata entries.
/// - `!= 0`: Request failed.
///
/// # Example
/// ```ignore
/// let metas = client.execute(&enterprise::EnterpriseFileMetas {
///     cid: "org_1".into(),
///     fsids: vec![123456],
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EnterpriseFileMetas {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// 64-bit enterprise file IDs (`fsids`, JSON array).
    pub fsids: Vec<u64>,
}

impl Endpoint for EnterpriseFileMetas {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/filemetas";
    type Response = EnterpriseFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push_json("fsids", &self.fsids)?;
        Ok(query.into_vec())
    }
}

/// Adds enterprise files to the user's favorites/collection
/// (`/mid_enterprise_v2/entmain/collect/batchaddcollect`).
///
/// Ref: `EntBaiduNetdiskImageViewer.exe @ 0x140039580`.
///
/// # Responses
///
/// - `0`: Success - files added to collection.
/// - `!= 0`: Request failed.
///
/// # Example
/// ```ignore
/// let res = client.execute(&enterprise::EnterpriseBatchAddCollect {
///     cid: "org_1".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EnterpriseBatchAddCollect {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

impl Endpoint for EnterpriseBatchAddCollect {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/collect/batchaddcollect";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Removes enterprise files from the user's favorites/collection
/// (`/mid_enterprise_v2/entmain/collect/batchdelcollect`).
///
/// Ref: `EntBaiduNetdiskImageViewer.exe @ 0x140039650`.
///
/// # Responses
///
/// - `0`: Success - files removed from collection.
/// - `!= 0`: Request failed.
///
/// # Example
/// ```ignore
/// let res = client.execute(&enterprise::EnterpriseBatchDelCollect {
///     cid: "org_1".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EnterpriseBatchDelCollect {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

impl Endpoint for EnterpriseBatchDelCollect {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/collect/batchdelcollect";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

// ============================================================================
// APAAS JS-bridge uploads
// ============================================================================

/// Initializes a chunked upload session for APAAS (`/apaas/1.0/file/precreate`).
///
/// Form body: `path`, `autoinit=1`, `target_path`, `block_list` (JSON array string),
/// and optional `uploadid`, `local_ctime`, `local_mtime`.
///
/// Ref: `app.asar:node_modules/@baidu/awesome-jsbridge/dist/awesome-jsbridge.min.js @ 81841, 77295`.
///
/// # Responses
///
/// - `0`: Success - returns precreate session metadata (including `uploadid` and `block_list`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct ApaasFilePrecreate {
    /// Source upload path (`path`).
    pub path: RemotePath,
    /// Destination path prefix/target (`target_path`).
    pub target_path: String,
    /// JSON array of chunk MD5 hashes (`block_list`).
    pub block_list: Vec<HexMd5Lower>,
    /// Optional existing multipart upload ID (`uploadid`) for resuming.
    pub uploadid: Option<String>,
    /// Optional local creation timestamp (`local_ctime`).
    pub local_ctime: Option<u64>,
    /// Optional local modification timestamp (`local_mtime`).
    pub local_mtime: Option<u64>,
    /// Optional extra query parameters from `extParams`.
    pub ext_params: BTreeMap<String, String>,
}

impl Endpoint for ApaasFilePrecreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/apaas/1.0/file/precreate";
    type Response = PrecreateResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.extend_map(&self.ext_params);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("autoinit", 1)
            .push("target_path", &self.target_path)
            .push_json("block_list", &self.block_list)?
            .push_opt("uploadid", self.uploadid.as_deref())
            .push_opt("local_ctime", self.local_ctime)
            .push_opt("local_mtime", self.local_mtime);
        Ok(form.into_form())
    }
}

/// Commits an uploaded APAAS file (`/apaas/1.0/file/create?isdir=0`).
///
/// Form body: `path`, `size`, `uploadid`, `target_path`, `block_list` (JSON array string),
/// and optional `local_ctime`, `local_mtime`.
///
/// Ref: `app.asar:node_modules/@baidu/awesome-jsbridge/dist/awesome-jsbridge.min.js @ 82000, 77621`.
///
/// # Responses
///
/// - `0`: Success - returns committed file metadata.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct ApaasFileCreate {
    /// Target file path (`path`).
    pub path: RemotePath,
    /// Total file size in bytes (`size`).
    pub size: u64,
    /// Multipart upload ID returned by [`ApaasFilePrecreate`] (`uploadid`).
    pub uploadid: String,
    /// Destination path prefix/target (`target_path`).
    pub target_path: String,
    /// JSON array of chunk MD5 hashes (`block_list`).
    pub block_list: Vec<HexMd5Lower>,
    /// Optional local creation timestamp (`local_ctime`).
    pub local_ctime: Option<u64>,
    /// Optional local modification timestamp (`local_mtime`).
    pub local_mtime: Option<u64>,
    /// Optional extra query parameters from `extParams`.
    pub ext_params: BTreeMap<String, String>,
}

impl Endpoint for ApaasFileCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/apaas/1.0/file/create";
    type Response = EnterpriseCreateCommitResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("isdir", 0).extend_map(&self.ext_params);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("size", self.size)
            .push("uploadid", &self.uploadid)
            .push("target_path", &self.target_path)
            .push_json("block_list", &self.block_list)?
            .push_opt("local_ctime", self.local_ctime)
            .push_opt("local_mtime", self.local_mtime);
        Ok(form.into_form())
    }
}

// ============================================================================
// Enterprise BizOrg hierarchy
// ============================================================================

/// Lists child organization tree nodes under `dimeNodeId` (`/api/enterprise/bizorg/listallchildren`).
///
/// Form body (`$fetch.post` urlencoded): `cid`, `dimeNodeId` (default `-1`), `nodeTypeId` (default `2`).
///
/// Ref: `core.asar:renderer.js (mod 917491, A.JJ @ 7877500)`.
///
/// # Responses
///
/// - `0`: Success - returns `data[]` of organization node descriptors.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct BizOrgListAllChildren {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Parent dimension node ID (`dimeNodeId`, `-1` for root).
    pub dime_node_id: i64,
    /// Organization node type ID (`nodeTypeId`, `2` default).
    pub node_type_id: i32,
}

/// Response payload for [`BizOrgListAllChildren`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BizOrgListAllChildrenResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Array of organization tree nodes (`data[]`).
    #[serde(default)]
    pub data: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for BizOrgListAllChildren {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/enterprise/bizorg/listallchildren";
    type Response = BizOrgListAllChildrenResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("cid", &self.cid)
            .push("dimeNodeId", self.dime_node_id)
            .push("nodeTypeId", self.node_type_id);
        Ok(form.into_form())
    }
}

/// Queries organization permissions across multiple paths (`/api/enterprise/bizorg/listbymultipath`).
///
/// Query: `cid`. Form body: `cid`, `pathlist` (JSON array string), `nodeTypeId`, `dimeNodeId`.
///
/// Ref: `core.asar:renderer.js (mod 41285.QU), 9899.js @ 1020568`.
///
/// # Responses
///
/// - `0`: Success - returns `data[]` with per-path `list` permission entries.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct BizOrgListByMultiPath {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target directory paths (`pathlist`, JSON-encoded array).
    pub pathlist: Vec<RemotePath>,
    /// Organization node type ID (`nodeTypeId`, `2` in caller).
    pub node_type_id: i32,
    /// Dimension node ID (`dimeNodeId`, `-1` in caller).
    pub dime_node_id: i64,
}

/// Response payload for [`BizOrgListByMultiPath`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BizOrgListByMultiPathResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Per-path permission lists (`data[]`).
    #[serde(default)]
    pub data: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for BizOrgListByMultiPath {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/enterprise/bizorg/listbymultipath";
    type Response = BizOrgListByMultiPathResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("cid", &self.cid)
            .push_json("pathlist", &self.pathlist)?
            .push("nodeTypeId", self.node_type_id)
            .push("dimeNodeId", self.dime_node_id);
        Ok(form.into_form())
    }
}

/// Legacy URL-map entry for listing organization nodes by path (`/api/enterprise/bizorg/listbypath`).
///
/// Present in the URL table of `core.asar` and `video_player.asar`; no JS caller arguments were
/// observed in the desktop bundles.
///
/// Ref: `core.asar:main.js @ 71866, renderer.js @ 6329295; video_player.asar:main.js @ 96832`.
///
/// # Responses
///
/// - `0`: Success - returns generic JSON payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct BizOrgListByPath;

impl Endpoint for BizOrgListByPath {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/enterprise/bizorg/listbypath";
    type Response = GenericPanResponse;
}

// ============================================================================
// Enterprise file-following and audit logs
// ============================================================================

/// Lists followed enterprise files with recent update summaries
/// (`/mid_enterprise_v2/api/enterprise/log/following/list`).
///
/// Ref: `core.asar:1930.js @ 12706, 73520`.
///
/// # Responses
///
/// - `0`: Success (`errno` or `err_no`) - returns `data` list entries (`fcategory`, `fname`, `fsid`,
///   `wpfile`, `thumbs`, `is_dir`, `fpath`, `updates`, `ftime`, `size`, `paths`, `permit_op_list`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EnterpriseLogFollowingList;

/// Response payload for [`EnterpriseLogFollowingList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseLogFollowingListResponse {
    /// API status code (`0` = success; also returned as `err_no`).
    #[serde(default, alias = "err_no", alias = "error_code")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Followed file summary payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseLogFollowingList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/log/following/list";
    type Response = EnterpriseLogFollowingListResponse;
}

/// Fetches the operation timeline for a single followed enterprise file
/// (`/mid_enterprise_v2/api/enterprise/log/following/onefilerecord`).
///
/// Ref: `core.asar:1930.js @ 12852, 77740`.
///
/// # Responses
///
/// - `0`: Success (`errno` or `err_no`) - returns `data.list[]` and `data.has_more`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseLogFollowingOneFileRecord {
    /// Entries per page (`num`, `50` in caller).
    pub num: u32,
    /// Service type code (`service_type`, `2` in caller).
    pub service_type: i32,
    /// Target 64-bit file ID (`fsid`).
    pub fsid: u64,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Operation type codes serialized as a comma-separated string (`op_types`).
    pub op_types: Vec<i32>,
    /// Start timestamp in Unix milliseconds (`start_time`).
    pub start_time: i64,
    /// End timestamp in Unix milliseconds (`end_time`).
    pub end_time: i64,
}

/// Data payload inside [`EnterpriseLogFollowingOneFileRecordResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseLogFollowingOneFileRecordData {
    /// Timeline event entries (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Whether more pages remain (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EnterpriseLogFollowingOneFileRecord`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseLogFollowingOneFileRecordResponse {
    /// API status code (`0` = success; also returned as `err_no`).
    #[serde(default, alias = "err_no", alias = "error_code")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Paginated timeline data (`data`).
    #[serde(default)]
    pub data: Option<EnterpriseLogFollowingOneFileRecordData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseLogFollowingOneFileRecord {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/log/following/onefilerecord";
    type Response = EnterpriseLogFollowingOneFileRecordResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("num", self.num)
            .push("service_type", self.service_type)
            .push("fsid", self.fsid)
            .push("page", self.page)
            .push_csv("op_types", &self.op_types)
            .push("start_time", self.start_time)
            .push("end_time", self.end_time);
        Ok(query.into_vec())
    }
}

/// Checks whether any followed enterprise files have updates since `last_time`
/// (`/mid_enterprise_v2/api/enterprise/log/following/newupdate`).
///
/// Ref: `core.asar:renderer.js (mod 917491, UB @ 6302528; caller @ 7844095)`.
///
/// # Responses
///
/// - `0`: Success (`errno` or `err_no`) - returns `data.hasnew`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseLogFollowingNewUpdate {
    /// Last viewed timestamp in Unix milliseconds (`last_time`).
    pub last_time: i64,
}

/// Data payload inside [`EnterpriseLogFollowingNewUpdateResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseLogFollowingNewUpdateData {
    /// Whether new updates exist since `last_time` (`hasnew`).
    #[serde(default)]
    pub hasnew: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EnterpriseLogFollowingNewUpdate`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseLogFollowingNewUpdateResponse {
    /// API status code (`0` = success; also returned as `err_no`).
    #[serde(default, alias = "err_no", alias = "error_code")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Update indicator payload (`data`).
    #[serde(default)]
    pub data: Option<EnterpriseLogFollowingNewUpdateData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseLogFollowingNewUpdate {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/log/following/newupdate";
    type Response = EnterpriseLogFollowingNewUpdateResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("last_time", self.last_time);
        Ok(query.into_vec())
    }
}

/// Lists enterprise file operation audit logs (`/mid_enterprise_v2/api/enterprise/log/file/list`).
///
/// Form body (`$fetch.post` urlencoded): `num`, `page`, `service_type`, `op_types` (JSON array
/// string), `start_time` (ms), `end_time` (ms).
///
/// Ref: `core.asar:renderer.js (mod 112465.kT; caller @ 7840068)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.list[]` and optional `data.has_more`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseLogFileList {
    /// Entries per page (`num`).
    pub num: u32,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Service type code (`service_type`, `1` in caller).
    pub service_type: i32,
    /// Operation type codes serialized as a JSON array (`op_types`).
    pub op_types: Vec<i32>,
    /// Start timestamp in Unix milliseconds (`start_time`).
    pub start_time: i64,
    /// End timestamp in Unix milliseconds (`end_time`).
    pub end_time: i64,
}

/// Data payload inside [`EnterpriseLogFileListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseLogFileListData {
    /// File operation log records (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Whether additional pages remain (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EnterpriseLogFileList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseLogFileListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "err_no", alias = "error_code")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Paginated file operation log data (`data`).
    #[serde(default)]
    pub data: Option<EnterpriseLogFileListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseLogFileList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/log/file/list";
    type Response = EnterpriseLogFileListResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("num", self.num)
            .push("page", self.page)
            .push("service_type", self.service_type)
            .push_json("op_types", &self.op_types)?
            .push("start_time", self.start_time)
            .push("end_time", self.end_time);
        Ok(form.into_form())
    }
}

// ============================================================================
// Organization and member metadata
// ============================================================================

/// Lists all organizations the current user belongs to
/// (`/api/enterprise/organization/allorganizationinfo`).
///
/// Ref: `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1534241`.
///
/// # Responses
///
/// - `0`: Success - returns `data[]` organization entries (containing `orgInfo.{role, cid}`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EnterpriseOrgAllInfo {
    /// Optional organization filter type (`type`, e.g. `4` in `enterprise-components`).
    pub org_type: Option<i32>,
}

/// Response payload for [`EnterpriseOrgAllInfo`] and [`EnterpriseAllOrganizationInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseOrgAllInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Array of organization descriptors (`data[]`).
    #[serde(default)]
    pub data: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseOrgAllInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/enterprise/organization/allorganizationinfo";
    type Response = EnterpriseOrgAllInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_opt("type", self.org_type);
        Ok(query.into_vec())
    }
}

/// Lists all organizations the current user belongs to via the enterprise gateway prefix
/// (`/mid_enterprise_v2/api/enterprise/organization/allorganizationinfo`).
///
/// Ref: `core.asar:renderer.js (mod 606940.d$, 926982.d$, 364042.SO @ 8401470)`.
///
/// # Responses
///
/// - `0`: Success - returns `data[]` organization entries.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EnterpriseAllOrganizationInfo;

impl Endpoint for EnterpriseAllOrganizationInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/organization/allorganizationinfo";
    type Response = EnterpriseOrgAllInfoResponse;
}

/// Checks whether the user's enterprise organization has knowledge-base access enabled
/// (`/mid_enterprise_v2/api/enterprise/organization/checkuserknowledge`).
///
/// Ref: `core.asar:renderer.js (mod 926982.Mt, 173242.Hm; caller @ 8030982)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.{combo_type, knowledge_status}`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EnterpriseCheckUserKnowledge;

/// Data payload inside [`EnterpriseCheckUserKnowledgeResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseCheckUserKnowledgeData {
    /// Knowledge-base combo type code (`combo_type`).
    #[serde(default)]
    pub combo_type: Option<i64>,
    /// Knowledge-base enablement status (`knowledge_status`).
    #[serde(default)]
    pub knowledge_status: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EnterpriseCheckUserKnowledge`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseCheckUserKnowledgeResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Knowledge-base status payload (`data`).
    #[serde(default)]
    pub data: Option<EnterpriseCheckUserKnowledgeData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseCheckUserKnowledge {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/organization/checkuserknowledge";
    type Response = EnterpriseCheckUserKnowledgeResponse;
}

/// Checks whether the current user is an overseas enterprise user
/// (`/api/enterprise/organization/isoverseasuser`).
///
/// Ref: `core.asar:renderer.js (mod 926982.JL, 364042.EE; caller @ 8033708)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.overseas`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EnterpriseIsOverseasUser;

/// Data payload inside [`EnterpriseIsOverseasUserResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseIsOverseasUserData {
    /// Whether the user is classified as an overseas enterprise user (`overseas`).
    #[serde(default)]
    pub overseas: Option<bool>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EnterpriseIsOverseasUser`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseIsOverseasUserResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Overseas flag payload (`data`).
    #[serde(default)]
    pub data: Option<EnterpriseIsOverseasUserData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseIsOverseasUser {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/enterprise/organization/isoverseasuser";
    type Response = EnterpriseIsOverseasUserResponse;
}

/// Parses an enterprise follow/invite code into organization profile info
/// (`/api/enterprise/organization/prasefollowcode`, note upstream typo `prase`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/lib/index.min.js @ 2914553, 2915634`.
///
/// # Responses
///
/// - `0`: Success - returns `data.orginfo.{name, brief, logo, cid, cert_status}`.
/// - `!= 0`: Invalid or expired invite code.
#[derive(Debug, Clone)]
pub struct EnterpriseParseFollowCode {
    /// Enterprise follow/invite code (`code`).
    pub code: String,
}

/// Organization info returned inside [`EnterpriseParseFollowCodeData`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseFollowCodeOrgInfo {
    /// Organization display name (`name`).
    #[serde(default)]
    pub name: Option<String>,
    /// Organization summary text (`brief`).
    #[serde(default)]
    pub brief: Option<String>,
    /// Organization logo URL (`logo`).
    #[serde(default)]
    pub logo: Option<String>,
    /// Enterprise organization ID (`cid`).
    #[serde(default)]
    pub cid: Option<serde_json::Value>,
    /// Organization certification status (`cert_status`).
    #[serde(default)]
    pub cert_status: Option<i64>,
    /// Additional organization metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Data payload inside [`EnterpriseParseFollowCodeResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseParseFollowCodeData {
    /// Parsed organization profile (`orginfo`).
    #[serde(default)]
    pub orginfo: Option<EnterpriseFollowCodeOrgInfo>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EnterpriseParseFollowCode`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseParseFollowCodeResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Parsed follow-code data (`data`).
    #[serde(default)]
    pub data: Option<EnterpriseParseFollowCodeData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseParseFollowCode {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/enterprise/organization/prasefollowcode";
    type Response = EnterpriseParseFollowCodeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("code", &self.code);
        Ok(query.into_vec())
    }
}

/// Queries enterprise namecard metadata
/// (`/mid_enterprise_v2/api/enterprise/organization/querynamecardinfo`, `tkappid=10000`).
///
/// Ref: `core.asar:renderer.js (mod 606940.mB, 827167.QA @ 8410160); main.js @ 71588`.
///
/// # Responses
///
/// - `0`: Success - returns namecard metadata payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EnterpriseQueryNamecardInfo;

impl Endpoint for EnterpriseQueryNamecardInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/organization/querynamecardinfo";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("tkappid", 10_000);
        Ok(query.into_vec())
    }
}

// ============================================================================
// Enterprise sidebar / user config
// ============================================================================

/// Fetches the user's enterprise sidebar tool configuration
/// (`/api/enterprise/userConfig/getSlider`).
///
/// Ref: `core.asar:renderer.js (mod 679765.Y @ 6301696, 775034.Y @ 8395731)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.utils[]` list of enabled tool identifiers.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseGetSlider {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Optional slider configuration type (`type`).
    pub slider_type: Option<String>,
}

/// Data payload inside [`EnterpriseGetSliderResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseGetSliderData {
    /// Enabled sidebar tool identifiers (`utils[]`).
    #[serde(default)]
    pub utils: Vec<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EnterpriseGetSlider`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseGetSliderResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Sidebar tool configuration payload (`data`).
    #[serde(default)]
    pub data: Option<EnterpriseGetSliderData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseGetSlider {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/enterprise/userConfig/getSlider";
    type Response = EnterpriseGetSliderResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push_opt("type", self.slider_type.as_deref());
        Ok(query.into_vec())
    }
}

/// Saves the user's enterprise sidebar tool configuration
/// (`/api/enterprise/userConfig/setSlider`).
///
/// Query: `app_id=24029990`, `cid`. Form body: `utilsdata` (comma-joined string), optional `type`.
///
/// Ref: `core.asar:renderer.js (mod 679765.Or @ 6301593, 775034.Or @ 8395830)`.
///
/// # Responses
///
/// - `0`: Success - sidebar configuration saved.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseSetSlider {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Ordered list of enabled sidebar tool identifiers (`utilsdata`, comma-joined).
    pub utilsdata: Vec<String>,
    /// Optional slider configuration type (`type`).
    pub slider_type: Option<String>,
}

impl Endpoint for EnterpriseSetSlider {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/enterprise/userConfig/setSlider";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_csv("utilsdata", &self.utilsdata)
            .push_opt("type", self.slider_type.as_deref());
        Ok(form.into_form())
    }
}

// ============================================================================
// ACP and legacy enterprise permissions
// ============================================================================

/// Queries ACP enterprise role permission flags (`/enterprise/acp/entrole/permit/get`).
///
/// Query: `cid`, optional `product_id` (e.g. `10000`). Form body: `en_names` (JSON array string).
///
/// Ref: `core.asar:renderer.js (mod 41285.GN @ 8411500; callers @ 7869500, 7874200)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.ent_role_info[]` entries (`en_name`, `cur_user_has_permit`, `level`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AcpEntRolePermitGet {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Optional ACP product ID (`product_id`, e.g. `10000`).
    pub product_id: Option<u32>,
    /// Permission English names (`en_names`, JSON-encoded array).
    pub en_names: Vec<String>,
}

/// Role permission entry inside [`AcpEntRolePermitGetData`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AcpEntRolePermitEntry {
    /// Permission English identifier (`en_name`).
    #[serde(default)]
    pub en_name: Option<String>,
    /// Whether the current user holds this permission (`cur_user_has_permit`).
    #[serde(default)]
    pub cur_user_has_permit: Option<bool>,
    /// Optional role permission policy level (`level`).
    #[serde(default)]
    pub level: Option<serde_json::Value>,
    /// Additional permission metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Data payload inside [`AcpEntRolePermitGetResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AcpEntRolePermitGetData {
    /// Role permission entries (`ent_role_info[]`).
    #[serde(default)]
    pub ent_role_info: Vec<AcpEntRolePermitEntry>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`AcpEntRolePermitGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AcpEntRolePermitGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Role permission payload (`data`).
    #[serde(default)]
    pub data: Option<AcpEntRolePermitGetData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for AcpEntRolePermitGet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/enterprise/acp/entrole/permit/get";
    type Response = AcpEntRolePermitGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push_opt("product_id", self.product_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("en_names", &self.en_names)?;
        Ok(form.into_form())
    }
}

/// Legacy URL-map entry for listing enterprise permissions by path
/// (`/mid_enterprise_v2/api/enterprise/permit/listbypath`).
///
/// Present in the URL table of `core.asar` and `video_player.asar`; no JS caller arguments were
/// observed in the desktop bundles.
///
/// Ref: `core.asar:main.js @ 71804, renderer.js @ 6329233; video_player.asar:main.js @ 96750`.
///
/// # Responses
///
/// - `0`: Success - returns generic JSON payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EnterprisePermitListByPath;

impl Endpoint for EnterprisePermitListByPath {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/permit/listbypath";
    type Response = GenericPanResponse;
}

/// Legacy URL-map entry for setting enterprise permissions
/// (`/mid_enterprise_v2/api/enterprise/permit/set`).
///
/// Present in the URL table of `core.asar` and `video_player.asar`; no JS caller arguments were
/// observed in the desktop bundles.
///
/// Ref: `core.asar:main.js @ 71731, renderer.js @ 6329160; video_player.asar:main.js @ 96680`.
///
/// # Responses
///
/// - `0`: Success - returns generic JSON payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EnterprisePermitSet;

impl Endpoint for EnterprisePermitSet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/permit/set";
    type Response = GenericPanResponse;
}

/// Legacy URL-map entry for setting enterprise shared-directory permissions
/// (`/mid_enterprise_v2/api/enterprise/permit/setsharedir`).
///
/// Present in the URL table of `core.asar` and `video_player.asar`; no JS caller arguments were
/// observed in the desktop bundles.
///
/// Ref: `core.asar:main.js @ 71946, renderer.js @ 6329375; video_player.asar:main.js @ 96912`.
///
/// # Responses
///
/// - `0`: Success - returns generic JSON payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EnterprisePermitSetShareDir;

impl Endpoint for EnterprisePermitSetShareDir {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/enterprise/permit/setsharedir";
    type Response = GenericPanResponse;
}

/// Legacy URL-map entry for querying enterprise permission codes
/// (`/mid_enterprise_v2/api/permit/code`).
///
/// Present in the URL table of `core.asar` and `video_player.asar`; no JS caller arguments were
/// observed in the desktop bundles.
///
/// Ref: `core.asar:main.js @ 71657, renderer.js @ 6329086; video_player.asar:main.js @ 96619`.
///
/// # Responses
///
/// - `0`: Success - returns generic JSON payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EnterprisePermitCode;

impl Endpoint for EnterprisePermitCode {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/permit/code";
    type Response = GenericPanResponse;
}

// ============================================================================
// Enterprise consultation
// ============================================================================

/// Submits an enterprise sales/product consultation lead (`/enterprise/consult/addconsult`).
///
/// Sent with `Content-Type: application/json` (`qz` in `enterprise-components`).
/// Query: `product_type=1`, optional `cid`, `consult_type`, `verifyCode`, `snsid`, `busno`.
///
/// Ref: `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1530190, 1531826, 1532611; core.asar:9899.js @ 826696, 1222915`.
///
/// # Responses
///
/// - `0`: Success - consultation record submitted.
/// - `!= 0`: Submission failed (message in `show_msg`).
#[derive(Debug, Clone)]
pub struct EnterpriseConsultAdd {
    /// Optional enterprise organization ID (`cid`, query param).
    pub cid: Option<String>,
    /// Optional consultation type code (`consult_type`, sent in body and optionally query).
    pub consult_type: Option<i32>,
    /// Optional SMS verification code (`verifyCode`, query param).
    pub verify_code: Option<String>,
    /// Optional SMS session ID (`snsid`, query param).
    pub snsid: Option<String>,
    /// Optional business line number (`busno`, query param).
    pub busno: Option<String>,
    /// Optional contact phone number (`phone`, JSON body).
    pub phone: Option<String>,
    /// Optional phone source tag (`phone_from`, JSON body).
    pub phone_from: Option<String>,
    /// Optional consultation attribution source (`consult_from`, JSON body).
    pub consult_from: Option<String>,
    /// Optional contact name (`name`, JSON body).
    pub name: Option<String>,
    /// Optional company name (`company_name`, JSON body).
    pub company_name: Option<String>,
    /// Optional WeChat handle (`wechat`, JSON body).
    pub wechat: Option<String>,
    /// Optional multi-step consultation step index (`step_no`, JSON body).
    pub step_no: Option<i32>,
    /// Optional existing consultation record ID (`consult_id`, JSON body).
    pub consult_id: Option<serde_json::Value>,
    /// Optional company size code/value (`scale`, JSON body).
    pub scale: Option<serde_json::Value>,
    /// Optional industry classification (`class`, JSON body).
    pub class_name: Option<String>,
}

impl Endpoint for EnterpriseConsultAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/enterprise/consult/addconsult";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("product_type", 1)
            .push_opt("cid", self.cid.as_deref())
            .push_opt("consult_type", self.consult_type)
            .push_opt("verifyCode", self.verify_code.as_deref())
            .push_opt("snsid", self.snsid.as_deref())
            .push_opt("busno", self.busno.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut obj = serde_json::Map::new();
        if let Some(ref v) = self.phone {
            obj.insert("phone".to_owned(), serde_json::json!(v));
        }
        if let Some(v) = self.consult_type {
            obj.insert("consult_type".to_owned(), serde_json::json!(v));
        }
        if let Some(ref v) = self.consult_from {
            obj.insert("consult_from".to_owned(), serde_json::json!(v));
        }
        if let Some(ref v) = self.phone_from {
            obj.insert("phone_from".to_owned(), serde_json::json!(v));
        }
        if let Some(ref v) = self.name {
            obj.insert("name".to_owned(), serde_json::json!(v));
        }
        if let Some(ref v) = self.company_name {
            obj.insert("company_name".to_owned(), serde_json::json!(v));
        }
        if let Some(ref v) = self.wechat {
            obj.insert("wechat".to_owned(), serde_json::json!(v));
        }
        if let Some(v) = self.step_no {
            obj.insert("step_no".to_owned(), serde_json::json!(v));
        }
        if let Some(ref v) = self.consult_id {
            obj.insert("consult_id".to_owned(), v.clone());
        }
        if let Some(ref v) = self.scale {
            obj.insert("scale".to_owned(), v.clone());
        }
        if let Some(ref v) = self.class_name {
            obj.insert("class".to_owned(), serde_json::json!(v));
        }
        Ok(RequestBody::Json(serde_json::Value::Object(obj)))
    }
}

/// Fetches the current user's consultation submission record
/// (`/enterprise/consult/getconsultrecord`).
///
/// Ref: `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1533520`.
///
/// # Responses
///
/// - `0`: Success - returns `data` object (including `status`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseConsultGetRecord {
    /// Consultation type code (`consult_type`).
    pub consult_type: i32,
}

/// Response payload for [`EnterpriseConsultGetRecord`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseConsultGetRecordResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Consultation record payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseConsultGetRecord {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/enterprise/consult/getconsultrecord";
    type Response = EnterpriseConsultGetRecordResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("consult_type", self.consult_type);
        Ok(query.into_vec())
    }
}

/// Fetches the current user's masked phone number for consultation forms
/// (`/enterprise/consult/getUserPhone`).
///
/// Ref: `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1533855`.
///
/// # Responses
///
/// - `0`: Success - returns `data.phone_masked`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EnterpriseConsultGetUserPhone;

/// Data payload inside [`EnterpriseConsultGetUserPhoneResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseConsultGetUserPhoneData {
    /// Masked account phone number (`phone_masked`).
    #[serde(default)]
    pub phone_masked: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EnterpriseConsultGetUserPhone`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseConsultGetUserPhoneResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Phone number payload (`data`).
    #[serde(default)]
    pub data: Option<EnterpriseConsultGetUserPhoneData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseConsultGetUserPhone {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/enterprise/consult/getUserPhone";
    type Response = EnterpriseConsultGetUserPhoneResponse;
}

// ============================================================================
// Enterprise AI chat and search
// ============================================================================

/// Queries the enterprise AI assistant user type and confirmation flag
/// (`/mid_enterprise_v2/entmain/ai/chat/getusertype`).
///
/// Ref: `core.asar:renderer.js (mod 926982.zz, 364042.wf @ 8404190); 9899.js @ 917731`.
///
/// # Responses
///
/// - `0`: Success - returns `data.is_confirm`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntAiChatGetUserType {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Data payload inside [`EntAiChatGetUserTypeResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntAiChatGetUserTypeData {
    /// Whether the user has confirmed the AI assistant prompt (`is_confirm`, `1` = confirmed).
    #[serde(default)]
    pub is_confirm: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntAiChatGetUserType`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntAiChatGetUserTypeResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// AI chat user type payload (`data`).
    #[serde(default)]
    pub data: Option<EntAiChatGetUserTypeData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntAiChatGetUserType {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/ai/chat/getusertype";
    type Response = EntAiChatGetUserTypeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Fetches global enterprise AI chat suggestion cards
/// (`/mid_enterprise_v2/entmain/ai/chat/globalrec`).
///
/// Ref: `core.asar:renderer.js (mod 926982.bq, 364042.k7 @ 8403054); 9899.js @ 907545`.
///
/// # Responses
///
/// - `0`: Success - returns `data.card_type` and `data.list[]`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntAiChatGlobalRec {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// User UK (`share_uk`).
    pub share_uk: u64,
    /// First-fetch flag (`is_first`, `1` in caller).
    pub is_first: u8,
    /// Re-switch flag (`switch_again`, `0` in caller).
    pub switch_again: u8,
}

/// Data payload inside [`EntAiChatGlobalRecResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntAiChatGlobalRecData {
    /// Suggestion card type (`card_type`).
    #[serde(default)]
    pub card_type: Option<i64>,
    /// Suggestion card entries (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntAiChatGlobalRec`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntAiChatGlobalRecResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Recommendation payload (`data`).
    #[serde(default)]
    pub data: Option<EntAiChatGlobalRecData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntAiChatGlobalRec {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/ai/chat/globalrec";
    type Response = EntAiChatGlobalRecResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("is_first", self.is_first)
            .push("switch_again", self.switch_again)
            .push("share_uk", self.share_uk)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Searches enterprise organization members by keyword
/// (`/mid_enterprise_v2/entmain/search/queryuser`).
///
/// Ref: `core.asar:renderer.js (mod 926982.NX); 1503.js @ 8046, 17520`.
///
/// # Responses
///
/// - `0`: Success - returns `data.list[]` matching member records.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntSearchQueryUser {
    /// Member search keyword (`query`).
    pub query: String,
}

/// Data payload inside [`EntSearchQueryUserResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntSearchQueryUserData {
    /// Matching member entries (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntSearchQueryUser`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntSearchQueryUserResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Search result payload (`data`).
    #[serde(default)]
    pub data: Option<EntSearchQueryUserData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntSearchQueryUser {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/search/queryuser";
    type Response = EntSearchQueryUserResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("query", &self.query);
        Ok(query.into_vec())
    }
}

/// Queries the SaaS intelligent search application status (`/iss/saassearch/applystatus`).
///
/// Ref: `core.asar:1857.js @ 3459, 3393.js @ 216448, 5239.js @ 348080 (mod 926982.vj)`.
///
/// # Responses
///
/// - `0`: Success - returns application status JSON payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct IssSaasSearchApplyStatus {
    /// Client type code (`clienttype`).
    pub clienttype: i32,
}

impl Endpoint for IssSaasSearchApplyStatus {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/iss/saassearch/applystatus";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("clienttype", self.clienttype);
        Ok(query.into_vec())
    }
}

// ============================================================================
// Enterprise BIM message center
// ============================================================================

/// Fetches enterprise BIM message notification preferences (`/entmain/bim/msg/get`).
///
/// Ref: `core.asar:3334.js @ 662189 (mod 926982.p3)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.send_list[]` (`send_type`, `send_type_status`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntBimMsgGet {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Notification preference entry inside [`EntBimMsgGetData`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntBimMsgSendPref {
    /// Notification type code (`send_type`).
    #[serde(default)]
    pub send_type: Option<i64>,
    /// Enablement flag (`send_type_status`, `1` = enabled).
    #[serde(default)]
    pub send_type_status: Option<i64>,
    /// Additional preference fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Data payload inside [`EntBimMsgGetResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntBimMsgGetData {
    /// Notification preference entries (`send_list[]`).
    #[serde(default)]
    pub send_list: Vec<EntBimMsgSendPref>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntBimMsgGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntBimMsgGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Message preferences payload (`data`).
    #[serde(default)]
    pub data: Option<EntBimMsgGetData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntBimMsgGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/bim/msg/get";
    type Response = EntBimMsgGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Polls whether new enterprise BIM messages are available (`/entmain/bim/msg/hasnew`).
///
/// Ref: `core.asar:renderer.js @ 7871896 (mod 917491.qm)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.has_new` and updated `data.cipher`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntBimMsgHasNew {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Opaque pagination/polling cursor (`cipher`, empty on initial call).
    pub cipher: String,
}

/// Data payload inside [`EntBimMsgHasNewResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntBimMsgHasNewData {
    /// Whether unread/new messages are available (`has_new`).
    #[serde(default)]
    pub has_new: Option<serde_json::Value>,
    /// Updated polling cursor (`cipher`).
    #[serde(default)]
    pub cipher: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntBimMsgHasNew`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntBimMsgHasNewResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// New-message check payload (`data`).
    #[serde(default)]
    pub data: Option<EntBimMsgHasNewData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntBimMsgHasNew {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/bim/msg/hasnew";
    type Response = EntBimMsgHasNewResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cipher", &self.cipher).push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Lists enterprise BIM notification messages (`/entmain/bim/msg/list`).
///
/// Ref: `core.asar:renderer.js @ 7870440, 7872250 (mod 917491.T)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.{list[], cipher, unread, has_more}`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntBimMsgList {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Entries per page (`num`, `25` in caller).
    pub num: u32,
    /// Opaque pagination cursor (`cipher`).
    pub cipher: String,
    /// Scroll direction (`down`: `false` for refresh, `true` for older pages).
    pub down: bool,
}

/// Data payload inside [`EntBimMsgListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntBimMsgListData {
    /// Message entries (`list[]`: `msg_id`, `status`, `ctime`, `msg_content`, `send_op_type`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Pagination cursor for the next call (`cipher`).
    #[serde(default)]
    pub cipher: Option<String>,
    /// Unread message count (`unread`).
    #[serde(default)]
    pub unread: Option<u64>,
    /// Whether additional pages remain (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntBimMsgList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntBimMsgListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Message list payload (`data`).
    #[serde(default)]
    pub data: Option<EntBimMsgListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntBimMsgList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/bim/msg/list";
    type Response = EntBimMsgListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("num", self.num)
            .push("cipher", &self.cipher)
            .push("cid", &self.cid)
            .push("down", self.down);
        Ok(query.into_vec())
    }
}

/// Marks enterprise BIM messages as read (`/entmain/bim/msg/read`).
///
/// Form body (`$fetch.post` urlencoded): `all_read`, `cipher`, `cid`.
///
/// Ref: `core.asar:renderer.js @ 7872487 (mod 917491.pl)`.
///
/// # Responses
///
/// - `0`: Success - messages marked as read.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntBimMsgRead {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Opaque message cursor (`cipher`).
    pub cipher: String,
    /// Whether to mark all messages as read (`all_read`).
    pub all_read: bool,
}

impl Endpoint for EntBimMsgRead {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/bim/msg/read";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("all_read", self.all_read)
            .push("cipher", &self.cipher)
            .push("cid", &self.cid);
        Ok(form.into_form())
    }
}

/// Updates enterprise BIM message notification preferences (`/entmain/bim/msg/set`).
///
/// Query: `cid`. Form body: `send_list` (JSON array string of `{ send_type, send_type_status }`).
///
/// Ref: `core.asar:3334.js @ 661847 (mod 926982.Xw)`.
///
/// # Responses
///
/// - `0`: Success - notification preferences updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntBimMsgSet {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Notification preference entries serialized as JSON (`send_list`).
    pub send_list: Vec<EntBimMsgSendPref>,
}

impl Endpoint for EntBimMsgSet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/bim/msg/set";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("send_list", &self.send_list)?;
        Ok(form.into_form())
    }
}

// ============================================================================
// Enterprise collect and operation tracking
// ============================================================================

/// Data payload returned by batch collect/operation endpoints containing `succ_list[]`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntBatchSuccListData {
    /// File IDs for which the batch operation succeeded (`succ_list[]`).
    #[serde(default)]
    pub succ_list: Vec<u64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for batch collect/operation endpoints returning `data.succ_list[]`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntBatchSuccListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Result payload containing `succ_list[]` (`data`).
    #[serde(default)]
    pub data: Option<EntBatchSuccListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Batch-adds enterprise files to the user's collection (`/entmain/collect/batchaddcollect`).
///
/// Query: `cid`. Form body: `fsid_list` (comma-joined string).
///
/// Ref: `core.asar:renderer.js @ 7840257 (mod 917491.e5)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.succ_list[]`.
/// - `!= 0`: Request failed (e.g. `2012` = max 50 files per batch).
#[derive(Debug, Clone)]
pub struct EntCollectBatchAdd {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// 64-bit enterprise file IDs to collect (`fsid_list`, comma-joined).
    pub fsid_list: Vec<u64>,
}

impl Endpoint for EntCollectBatchAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/collect/batchaddcollect";
    type Response = EntBatchSuccListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_csv("fsid_list", &self.fsid_list);
        Ok(form.into_form())
    }
}

/// Batch-removes enterprise files from the user's collection (`/entmain/collect/batchdelcollect`).
///
/// Query: `cid`. Form body: `fsid_list` (comma-joined string).
///
/// Ref: `core.asar:renderer.js @ 7840257 (mod 917491.Mf)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.succ_list[]`.
/// - `!= 0`: Request failed (e.g. `2012` = max 50 files per batch).
#[derive(Debug, Clone)]
pub struct EntCollectBatchDel {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// 64-bit enterprise file IDs to uncollect (`fsid_list`, comma-joined).
    pub fsid_list: Vec<u64>,
}

impl Endpoint for EntCollectBatchDel {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/collect/batchdelcollect";
    type Response = EntBatchSuccListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_csv("fsid_list", &self.fsid_list);
        Ok(form.into_form())
    }
}

/// Lists enterprise files collected/favorited by the current user
/// (`/mid_enterprise_v2/api/filesgetbycollect`).
///
/// Ref: `core.asar:renderer.js @ 7841887 (mod 917491.ZP); 6254.js @ 369183`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]` and `has_more`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseFilesGetByCollect {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Entries per page (`num`, `100` in caller).
    pub num: u32,
    /// Optional directory path filter (`path`, `""` in caller).
    pub path: String,
    /// Sort order code (`order`, `0` in caller).
    pub order: i32,
}

impl Endpoint for EnterpriseFilesGetByCollect {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/filesgetbycollect";
    type Response = EnterpriseFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("page", self.page)
            .push("num", self.num)
            .push("path", &self.path)
            .push("order", self.order);
        Ok(query.into_vec())
    }
}

/// Records a single enterprise operation/feedback event
/// (`/mid_enterprise_v2/entmain/operation/addoperation`).
///
/// Form body (`$fetch.post` urlencoded): `action_type` (default `2`), `resource_id`,
/// `resource_type` (default `2`), optional `resource_extra` (JSON string).
///
/// Ref: `core.asar:renderer.js (mod 926982.I5, 606350.Iq @ 8400153); 8547.js @ 34820`.
///
/// # Responses
///
/// - `0`: Success - operation event recorded.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntOperationAdd {
    /// Action type code (`action_type`, default `2` in `mod 606350.Iq`).
    pub action_type: i32,
    /// Resource identifier (`resource_id`, Unix seconds in `mod 606350.Iq`).
    pub resource_id: i64,
    /// Resource type code (`resource_type`, default `2` in `mod 606350.Iq`).
    pub resource_type: i32,
    /// Optional JSON-serialized extra payload (`resource_extra`).
    pub resource_extra: Option<String>,
}

impl Endpoint for EntOperationAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/operation/addoperation";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("action_type", self.action_type)
            .push("resource_id", self.resource_id)
            .push("resource_type", self.resource_type)
            .push_opt("resource_extra", self.resource_extra.as_deref());
        Ok(form.into_form())
    }
}

/// Batch-adds enterprise resource operations (e.g. follow files, `action_type=1`)
/// (`/entmain/operation/batchAddOperation`).
///
/// Query: `cid`. Form body: `resource_id_list` (comma-joined string), `action_type`.
///
/// Ref: `core.asar:renderer.js (mod 112292 @ 7842181, mod 917491.BK)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.succ_list[]`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntOperationBatchAdd {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target resource/file IDs (`resource_id_list`, comma-joined).
    pub resource_id_list: Vec<u64>,
    /// Operation action type (`action_type`, `1` = follow).
    pub action_type: i32,
}

impl Endpoint for EntOperationBatchAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/operation/batchAddOperation";
    type Response = EntBatchSuccListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_csv("resource_id_list", &self.resource_id_list)
            .push("action_type", self.action_type);
        Ok(form.into_form())
    }
}

/// Batch-removes enterprise resource operations (e.g. unfollow files, `action_type=1`)
/// (`/entmain/operation/batchDelOperation`).
///
/// Query: `cid`. Form body: `resource_id_list` (comma-joined string), `action_type`.
///
/// Ref: `core.asar:renderer.js (mod 112292 @ 7842181, mod 917491.vU); 1930.js @ 75183`.
///
/// # Responses
///
/// - `0`: Success - returns `data.succ_list[]`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntOperationBatchDel {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target resource/file IDs (`resource_id_list`, comma-joined).
    pub resource_id_list: Vec<u64>,
    /// Operation action type (`action_type`, `1` = follow).
    pub action_type: i32,
}

impl Endpoint for EntOperationBatchDel {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/operation/batchDelOperation";
    type Response = EntBatchSuccListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_csv("resource_id_list", &self.resource_id_list)
            .push("action_type", self.action_type);
        Ok(form.into_form())
    }
}

// ============================================================================
// Enterprise configuration (`entconf`)
// ============================================================================

/// Fetches the enterprise P2P download switch setting
/// (`/mid_enterprise_v2/entmain/entconf/getp2pconf`).
///
/// Ref: `core.asar:renderer.js (mod 606940.zH); 3334.js @ 560228; 6134.js @ 22738`.
///
/// # Responses
///
/// - `0`: Success - returns `data.p2p_download_switch`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct EntConfGetP2pConf;

/// Data payload inside [`EntConfGetP2pConfResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfGetP2pConfData {
    /// Whether enterprise P2P download is enabled (`p2p_download_switch`).
    #[serde(default)]
    pub p2p_download_switch: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntConfGetP2pConf`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfGetP2pConfResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// P2P configuration payload (`data`).
    #[serde(default)]
    pub data: Option<EntConfGetP2pConfData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntConfGetP2pConf {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/entconf/getp2pconf";
    type Response = EntConfGetP2pConfResponse;
}

/// Updates the enterprise P2P download switch setting
/// (`/mid_enterprise_v2/entmain/entconf/setp2pconf`).
///
/// Ref: `core.asar:renderer.js (mod 606940.B4); 3334.js @ 560228; 6134.js @ 22795`.
///
/// # Responses
///
/// - `0`: Success - P2P download switch updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntConfSetP2pConf {
    /// New P2P download switch value (`p2p_download_switch`, query param).
    pub p2p_download_switch: i32,
}

impl Endpoint for EntConfSetP2pConf {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/entconf/setp2pconf";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("p2p_download_switch", self.p2p_download_switch);
        Ok(query.into_vec())
    }
}

/// Fetches the enterprise duplicate-upload conflict configuration
/// (`/mid_enterprise_v2/entmain/entconf/getuploadconf`).
///
/// Ref: `core.asar:renderer.js (mod 606940.Cn, 738071.MY @ 8411700; caller @ 7863750)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.upload_conf`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntConfGetUploadConf {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Data payload inside [`EntConfGetUploadConfResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfGetUploadConfData {
    /// Enterprise upload conflict strategy code (`upload_conf`).
    #[serde(default)]
    pub upload_conf: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntConfGetUploadConf`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfGetUploadConfResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Upload configuration payload (`data`).
    #[serde(default)]
    pub data: Option<EntConfGetUploadConfData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntConfGetUploadConf {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/entconf/getuploadconf";
    type Response = EntConfGetUploadConfResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Updates the enterprise duplicate-upload conflict configuration
/// (`/mid_enterprise_v2/entmain/entconf/setuploadconf`).
///
/// Query: `cid`. Form body: `upload_conf`.
///
/// Ref: `core.asar:renderer.js (mod 606940.ex, 738071.Eu @ 8411650; caller @ 7863650)`.
///
/// # Responses
///
/// - `0`: Success - upload configuration updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntConfSetUploadConf {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Enterprise upload conflict strategy code (`upload_conf`).
    pub upload_conf: i32,
}

impl Endpoint for EntConfSetUploadConf {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/entconf/setuploadconf";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("upload_conf", self.upload_conf);
        Ok(form.into_form())
    }
}

/// Checks whether an enterprise organization is enrolled in a feature rollout/gray test
/// (`/entmain/entconf/smallflow`).
///
/// Ref: `core.asar:renderer.js (mod 926982.Cq, 364042.W2 @ 8401808; caller @ 7826842)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.hit`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntConfSmallFlow {
    /// Rollout/experiment type identifier (`type`, e.g. `"freecanvas"`).
    pub flow_type: String,
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Data payload inside [`EntConfSmallFlowResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfSmallFlowData {
    /// Whether the organization hits the small-flow rollout (`hit`).
    #[serde(default)]
    pub hit: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntConfSmallFlow`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfSmallFlowResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Rollout evaluation payload (`data`).
    #[serde(default)]
    pub data: Option<EntConfSmallFlowData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntConfSmallFlow {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/entconf/smallflow";
    type Response = EntConfSmallFlowResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("type", &self.flow_type).push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Fetches an enterprise configuration entry (`/mid_enterprise_v2/entmain/entconf/getconf`).
///
/// Ref: `core.asar:renderer.js (mod 926982.Ox, 606350.FI @ 8399850); 1829.js @ 2898; 9058.js @ 23701`.
///
/// # Responses
///
/// - `0`: Success - returns `data.list[]`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntConfGetConf {
    /// Configuration type code (`type`, e.g. `4` for image classify guide).
    pub conf_type: i32,
}

/// Data payload inside [`EntConfGetConfResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfGetConfData {
    /// Configuration items (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntConfGetConf`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfGetConfResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Configuration payload (`data`).
    #[serde(default)]
    pub data: Option<EntConfGetConfData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntConfGetConf {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/entconf/getconf";
    type Response = EntConfGetConfResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("type", self.conf_type);
        Ok(query.into_vec())
    }
}

/// Updates an enterprise configuration entry (`/mid_enterprise_v2/entmain/entconf/setconf`).
///
/// Note: upstream JS (`mod 606350.Fu`) invokes this endpoint with `GET` and query parameters.
///
/// Ref: `core.asar:renderer.js (mod 926982.MG, 606350.Fu @ 8399750); 1829.js @ 3026`.
///
/// # Responses
///
/// - `0`: Success - configuration updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntConfSetConf {
    /// Configuration type code (`type`, e.g. `4`).
    pub conf_type: i32,
    /// JSON-serialized configuration content (`content`).
    pub content: String,
}

impl Endpoint for EntConfSetConf {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/entconf/setconf";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("type", self.conf_type)
            .push("content", &self.content);
        Ok(query.into_vec())
    }
}

/// Fetches a per-user enterprise configuration toggle
/// (`/mid_enterprise_v2/entmain/entconf/getuserconf`).
///
/// Ref: `core.asar:renderer.js (mod 985469.Gr @ 6301060, mod 917491.av; caller @ 7831900)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.status`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntConfGetUserConf {
    /// Setting type code (`set_type`, e.g. `1` = AI answer status).
    pub set_type: i32,
}

/// Data payload inside [`EntConfGetUserConfResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfGetUserConfData {
    /// Setting status value (`status`, `0` = enabled for `set_type=1`).
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntConfGetUserConf`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfGetUserConfResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Per-user setting payload (`data`).
    #[serde(default)]
    pub data: Option<EntConfGetUserConfData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntConfGetUserConf {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/entconf/getuserconf";
    type Response = EntConfGetUserConfResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("set_type", self.set_type);
        Ok(query.into_vec())
    }
}

/// Updates a per-user enterprise configuration toggle
/// (`/mid_enterprise_v2/entmain/entconf/setuserconf`).
///
/// Query parameters: `set_type`, `status`.
///
/// Ref: `core.asar:renderer.js (mod 985469.Iq @ 6300950, mod 917491.OJ; caller @ 7832050)`.
///
/// # Responses
///
/// - `0`: Success - setting updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntConfSetUserConf {
    /// Setting type code (`set_type`, e.g. `1` = AI answer status).
    pub set_type: i32,
    /// Setting status value (`status`, `0` or `1`).
    pub status: i32,
}

impl Endpoint for EntConfSetUserConf {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/entconf/setuserconf";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("set_type", self.set_type)
            .push("status", self.status);
        Ok(query.into_vec())
    }
}

/// Fetches enterprise AI assistant (YYD) switch configuration
/// (`/mid_enterprise_v2/entmain/entconf/getyydconf`).
///
/// Ref: `core.asar:renderer.js (mod 985469.H_ @ 6301170, mod 917491.K7); 9899.js @ 904022`.
///
/// # Responses
///
/// - `0`: Success - returns `data.{yyd_open, main_page_open, doc_preview_open}`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntConfGetYydConf {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Data payload inside [`EntConfGetYydConfResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfGetYydConfData {
    /// Whether the YYD assistant is enabled (`yyd_open`).
    #[serde(default)]
    pub yyd_open: Option<serde_json::Value>,
    /// Whether the main-page AI entry is enabled (`main_page_open`).
    #[serde(default)]
    pub main_page_open: Option<serde_json::Value>,
    /// Whether the doc-preview AI entry is enabled (`doc_preview_open`).
    #[serde(default)]
    pub doc_preview_open: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntConfGetYydConf`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntConfGetYydConfResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// AI assistant switch payload (`data`).
    #[serde(default)]
    pub data: Option<EntConfGetYydConfData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntConfGetYydConf {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/entconf/getyydconf";
    type Response = EntConfGetYydConfResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Updates enterprise AI assistant (YYD) switch configuration
/// (`/mid_enterprise_v2/entmain/entconf/setyydconf`).
///
/// Query parameters: `cid`, optional `yyd_open`, `main_page_open`, `doc_preview_open`.
///
/// Ref: `core.asar:renderer.js (mod 985469.Rr @ 6301290, mod 917491.q7; caller @ 7832250)`.
///
/// # Responses
///
/// - `0`: Success - assistant switches updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntConfSetYydConf {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Optional YYD assistant enabled flag (`yyd_open`).
    pub yyd_open: Option<bool>,
    /// Optional main-page AI entry enabled flag (`main_page_open`).
    pub main_page_open: Option<bool>,
    /// Optional doc-preview AI entry enabled flag (`doc_preview_open`).
    pub doc_preview_open: Option<bool>,
}

impl Endpoint for EntConfSetYydConf {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/entconf/setyydconf";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push_opt("yyd_open", self.yyd_open)
            .push_opt("main_page_open", self.main_page_open)
            .push_opt("doc_preview_open", self.doc_preview_open);
        Ok(query.into_vec())
    }
}

// ============================================================================
// Enterprise quota
// ============================================================================

/// Fetches detailed enterprise storage quota breakdown (`/entMain/quota/get`, note capital `M`).
///
/// Ref: `core.asar:renderer.js (mod 926982.On, 775034.uG @ 8395900; caller @ 7878425)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.{has_more, allused_quota, groupused_quota, personused_quota,
///   klgbaseused_quota, share_list[], personal_list[]}`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntQuotaGet {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Data payload inside [`EntQuotaGetResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntQuotaGetData {
    /// Whether additional polling rounds are required (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Bytes used across all-member spaces (`allused_quota`).
    #[serde(default)]
    pub allused_quota: Option<u64>,
    /// Bytes used across shared group directories (`groupused_quota`).
    #[serde(default)]
    pub groupused_quota: Option<u64>,
    /// Bytes used across personal spaces (`personused_quota`).
    #[serde(default)]
    pub personused_quota: Option<u64>,
    /// Bytes used by enterprise knowledge bases (`klgbaseused_quota`).
    #[serde(default)]
    pub klgbaseused_quota: Option<u64>,
    /// Per-shared-directory quota breakdown (`share_list[]`).
    #[serde(default)]
    pub share_list: Vec<serde_json::Value>,
    /// Per-personal-space quota breakdown (`personal_list[]`).
    #[serde(default)]
    pub personal_list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntQuotaGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntQuotaGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Quota breakdown payload (`data`).
    #[serde(default)]
    pub data: Option<EntQuotaGetData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntQuotaGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entMain/quota/get";
    type Response = EntQuotaGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Fetches enterprise storage quota space summary (`/entmain/quota/space`).
///
/// Ref: `core.asar:renderer.js (mod 926982.Sn, 775034.oL @ 8395580)`.
///
/// # Responses
///
/// - `0`: Success - returns quota space JSON payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntQuotaSpace {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

impl Endpoint for EntQuotaSpace {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/quota/space";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

// ============================================================================
// Enterprise onboarding / guide tasks
// ============================================================================

/// Fetches enterprise onboarding task list (`/mid_enterprise_v2/entmain/task/gettasklist`).
///
/// Ref: `core.asar:renderer.js (mod 719860.u3/pe/vz @ 8398866)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.list[]`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntTaskGetList {
    /// Task activity name (`act_name`, e.g. `"freshman_task"`, `"freshman_guide"`, `"wiki_guide"`).
    pub act_name: String,
    /// Optional device indicator (`from_device`, `1` for desktop).
    pub from_device: Option<u8>,
}

/// Data payload inside [`EntTaskGetListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntTaskGetListData {
    /// Onboarding task items (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntTaskGetList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntTaskGetListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Task list payload (`data`).
    #[serde(default)]
    pub data: Option<EntTaskGetListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntTaskGetList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/task/gettasklist";
    type Response = EntTaskGetListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("act_name", &self.act_name)
            .push_opt("from_device", self.from_device);
        Ok(query.into_vec())
    }
}

/// Updates an enterprise onboarding task status (`/mid_enterprise_v2/entmain/task/setstatus`).
///
/// Ref: `core.asar:renderer.js (mod 719860.uq/GP/UV @ 8399065)`.
///
/// # Responses
///
/// - `0`: Success - task status updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntTaskSetStatus {
    /// Task activity name (`act_name`, e.g. `"freshman_task"`, `"freshman_guide"`, `"wiki_guide"`).
    pub act_name: String,
    /// Target task identifier (`task_id`).
    pub task_id: i32,
    /// Target task status (`status`, default `2` in callers).
    pub status: i32,
}

impl Endpoint for EntTaskSetStatus {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/entmain/task/setstatus";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("act_name", &self.act_name)
            .push("task_id", self.task_id)
            .push("status", self.status);
        Ok(query.into_vec())
    }
}

// ============================================================================
// Enterprise watermark and content protection
// ============================================================================

/// Fetches enterprise watermark and content-protection configuration
/// (`/entmain/watermark/getConf`).
///
/// Note: `core.asar` invokes this with `GET`; `app.asar:@baidu/wp-enterprise-utils` uses `POST`
/// with query parameters. `EntBaiduNetdiskImageViewer.exe` contains the URL string at
/// `0x1400b7a48` with no code references.
///
/// Ref: `core.asar:renderer.js (mod 364042.eF/tR @ 8403185); app.asar:node_modules/@baidu/wp-enterprise-utils/dist/index.js @ 7593; EntBaiduNetdiskImageViewer.exe @ 0x1400b7a48 (string only)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.{watermarks[], protects[]}`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntWatermarkGetConf {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Optional watermark scene type IDs (`scene_types`, JSON array string, e.g. `[2]`).
    pub scene_types: Option<Vec<i32>>,
    /// Optional content-protection scene type IDs (`protect_scene_types`, JSON array string, e.g. `[2]`).
    pub protect_scene_types: Option<Vec<i32>>,
}

/// Data payload inside [`EntWatermarkGetConfResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntWatermarkGetConfData {
    /// Watermark configuration entries by scene (`watermarks[]`).
    #[serde(default)]
    pub watermarks: Vec<serde_json::Value>,
    /// Content-protection configuration entries by scene (`protects[]`).
    #[serde(default)]
    pub protects: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntWatermarkGetConf`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntWatermarkGetConfResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Watermark and protection configuration payload (`data`).
    #[serde(default)]
    pub data: Option<EntWatermarkGetConfData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntWatermarkGetConf {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/watermark/getConf";
    type Response = EntWatermarkGetConfResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        if let Some(ref scenes) = self.scene_types {
            query.push_json("scene_types", scenes)?;
        }
        if let Some(ref protect_scenes) = self.protect_scene_types {
            query.push_json("protect_scene_types", protect_scenes)?;
        }
        Ok(query.into_vec())
    }
}

/// Fetches watermark and content-protection settings for a shared link
/// (`/entmain/watermark/getShareWatermark`).
///
/// Ref: `app.asar:node_modules/@baidu/wp-enterprise-utils/dist/index.js @ 2381, 7593`.
///
/// # Responses
///
/// - `0`: Success - returns `data.{watermark, content_protect}`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntWatermarkGetShareWatermark {
    /// Application ID (`app_id`).
    pub app_id: AppId,
    /// Share identifier (`share_id`).
    pub share_id: String,
    /// Optional share owner UK (`uk`).
    pub uk: Option<u64>,
}

/// Data payload inside [`EntWatermarkGetShareWatermarkResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntWatermarkGetShareWatermarkData {
    /// Share watermark policy (`watermark`).
    #[serde(default)]
    pub watermark: Option<serde_json::Value>,
    /// Share content-protection policy (`content_protect`).
    #[serde(default)]
    pub content_protect: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntWatermarkGetShareWatermark`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntWatermarkGetShareWatermarkResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code", alias = "err_no")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Share watermark payload (`data`).
    #[serde(default)]
    pub data: Option<EntWatermarkGetShareWatermarkData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntWatermarkGetShareWatermark {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/watermark/getShareWatermark";
    type Response = EntWatermarkGetShareWatermarkResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", self.app_id)
            .push("share_id", &self.share_id)
            .push_opt("uk", self.uk);
        Ok(query.into_vec())
    }
}

/// Reports a content-protection event such as screenshot detection
/// (`/entmain/watermark/report`).
///
/// Ref: `app.asar:node_modules/@baidu/wp-enterprise-utils/dist/index.js @ 2498, 12007, 14354`.
///
/// # Responses
///
/// - `0`: Success - event recorded.
/// - `!= 0`: Request failed (message in `show_msg`).
#[derive(Debug, Clone)]
pub struct EntWatermarkReport {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Scene type code (`scene_type`, e.g. internal).
    pub scene_type: i32,
    /// Target 64-bit file ID (`fsid`).
    pub fsid: u64,
    /// Triggered protection action code (`action_type`, e.g. screenshot).
    pub action_type: i32,
}

impl Endpoint for EntWatermarkReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/watermark/report";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push("scene_type", self.scene_type)
            .push("fsid", self.fsid)
            .push("action_type", self.action_type);
        Ok(query.into_vec())
    }
}

/// Updates enterprise watermark configuration (`/entmain/watermark/setConf`).
///
/// Exported as `jS` in `core.asar:renderer.js` (mod `471054`); no request body schema was
/// observable in the bundled desktop callers.
///
/// Ref: `core.asar:renderer.js (mod 471054.jS @ 6300058)`.
///
/// # Responses
///
/// - `0`: Success - watermark configuration updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EntWatermarkSetConf {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

impl Endpoint for EntWatermarkSetConf {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/entmain/watermark/setConf";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Parameter object serialized into the `param` form field of [`EnterpriseWatermarkAdd`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseWatermarkAddParam {
    /// Watermark text content (`text`).
    pub text: String,
    /// Watermark type code (`type`, `0` in caller).
    #[serde(rename = "type")]
    pub watermark_type: i32,
    /// Stringified file IDs to watermark (`fsid`).
    pub fsid: Vec<String>,
    /// Target file path (`path`).
    pub path: String,
    /// Watermark service ID (`service_id`, `1` in caller).
    pub service_id: i32,
    /// Watermark location code (`location`, `9` in caller).
    pub location: i32,
}

/// Starts an asynchronous file watermarking job (`/mid_enterprise_v2/api/watermark/add`).
///
/// Form body: `param=<JSON string>`.
///
/// Ref: `core.asar:renderer.js (mod 926982.zP, 364042.Qm @ 8401380); 2739.js @ 119418`.
///
/// # Responses
///
/// - `0`: Success (`err_no`) - returns `data.task_id`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseWatermarkAdd {
    /// Watermark job parameters serialized as JSON into `param`.
    pub param: EnterpriseWatermarkAddParam,
}

/// Data payload inside [`EnterpriseWatermarkAddResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseWatermarkAddData {
    /// Asynchronous watermark task ID (`task_id`).
    #[serde(default)]
    pub task_id: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EnterpriseWatermarkAdd`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseWatermarkAddResponse {
    /// API status code (`0` = success; returned as `err_no`).
    #[serde(default, alias = "err_no", alias = "error_code")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Created task payload (`data`).
    #[serde(default)]
    pub data: Option<EnterpriseWatermarkAddData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseWatermarkAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/watermark/add";
    type Response = EnterpriseWatermarkAddResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("param", &self.param)?;
        Ok(form.into_form())
    }
}

/// Polls progress of an asynchronous file watermarking job
/// (`/mid_enterprise_v2/api/watermark/query_process`).
///
/// Ref: `core.asar:renderer.js (mod 926982.Bg, 364042.Gc @ 8401130); 2739.js @ 118908`.
///
/// # Responses
///
/// - `0`: Success (`err_no`) - returns `data.progress` (`1` = done) and `data.file_progress[]`
///   (`status_code == 4` indicates quota exceeded).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseWatermarkQueryProcess {
    /// Watermark task ID returned by [`EnterpriseWatermarkAdd`] (`task_id`).
    pub task_id: String,
}

/// Data payload inside [`EnterpriseWatermarkQueryProcessResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseWatermarkQueryProcessData {
    /// Completion indicator (`progress`, `1` = completed).
    #[serde(default)]
    pub progress: Option<i64>,
    /// Per-file watermark status entries (`file_progress[]`).
    #[serde(default)]
    pub file_progress: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EnterpriseWatermarkQueryProcess`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseWatermarkQueryProcessResponse {
    /// API status code (`0` = success; returned as `err_no`).
    #[serde(default, alias = "err_no", alias = "error_code")]
    pub errno: i64,
    /// Optional server error message.
    #[serde(default, alias = "err_msg", alias = "errormsg")]
    pub errmsg: Option<String>,
    /// Task progress payload (`data`).
    #[serde(default)]
    pub data: Option<EnterpriseWatermarkQueryProcessData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseWatermarkQueryProcess {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/watermark/query_process";
    type Response = EnterpriseWatermarkQueryProcessResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("task_id", &self.task_id);
        Ok(query.into_vec())
    }
}

// ============================================================================
// Enterprise image tags
// ============================================================================

/// Lists enterprise images belonging to a smart-classification tag
/// (`/mid_enterprise_v2/api/getImagelistbytagid`).
///
/// Ref: `core.asar:renderer.js (mod 926982.dP, 606350.Fz @ 8399950; caller @ 7834000)`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]`, `has_more`, and `cursor`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseGetImageListByTagId {
    /// 1-based page number (`page`).
    pub page: u32,
    /// Entries per page (`count`, `50` in caller).
    pub count: u32,
    /// Pagination cursor (`cursor`, empty string on first page).
    pub cursor: String,
}

impl Endpoint for EnterpriseGetImageListByTagId {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/getImagelistbytagid";
    type Response = EnterpriseFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("page", self.page)
            .push("count", self.count)
            .push("cursor", &self.cursor);
        Ok(query.into_vec())
    }
}

/// Lists enterprise smart-classification image tags (`/mid_enterprise_v2/api/imagetaglist`).
///
/// Ref: `core.asar:renderer.js (mod 926982.xX, 606350.Cw @ 8399620); 5419.js @ 25628; 9058.js @ 24880`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]`, `has_more`, and `cursor`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseImageTagList {
    /// Tag type filter (`tag_type`, `1` default in caller).
    pub tag_type: i32,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Entries per page (`count`, `50` in caller).
    pub count: u32,
    /// Pagination cursor (`cursor`, empty string on first page).
    pub cursor: String,
}

impl Endpoint for EnterpriseImageTagList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/imagetaglist";
    type Response = EnterpriseFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cursor", &self.cursor)
            .push("tag_type", self.tag_type)
            .push("page", self.page)
            .push("count", self.count);
        Ok(query.into_vec())
    }
}
