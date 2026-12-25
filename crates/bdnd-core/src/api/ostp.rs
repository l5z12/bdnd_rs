//! OSTP multi-user shared space endpoints (`/api/ostp/*`, `/ostp/sharedspace/*`, `/mid_mucw/*`).

use crate::api::upload::{CreateCommitResponse, PrecreateResponse};
use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{AppId, GenericPanResponse, HexMd5Lower, RemotePath, UploadRtype};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Lists files inside an OSTP shared space directory (`/api/ostp/file/list`).
///
/// Ref: `browserengine.dll @ 0x181846390, 0x1806d3830`.
///
/// # Responses
///
/// - `0`: Success - returns directory entries under `data.list`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpFileList {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Directory path inside the shared space (`path`).
    pub path: RemotePath,
    /// 1-based page index (`page_index`).
    pub page_index: u32,
    /// Items per page (`page_size`).
    pub page_size: u32,
}

/// Response returned by [`OstpFileList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpFileListResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Shared space file and directory entries if returned at top level (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Nested payload wrapper (`data`), typically containing `list[]`.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional pagination, `show_msg`, and shared-space metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpFileList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/list";
    type Response = OstpFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("path", &self.path)
            .push("page_index", self.page_index)
            .push("page_size", self.page_size)
            .push("path_type", 0);
        Ok(query.into_vec())
    }
}

/// Lists all OSTP shared spaces joined by the current user (`biz_id=1`).
///
/// Uses `POST` with form body `biz_id=1` (some callers alternatively use `GET` with `biz_id=1`
/// in the query string).
///
/// Ref: `browserengine.dll @ 0x1806d4850, 0x1806d49b0`.
///
/// # Responses
///
/// - `0`: Success - returns `data.sharedSpaceInfos` and `data.space_num`.
/// - `-6`: Session expired / login required.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone, Default)]
pub struct OstpGetAllSharedSpaceInfo;

/// Response returned by [`OstpGetAllSharedSpaceInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpGetAllSharedSpaceInfoResponse {
    /// API status code (`0` = success; `-6` = session expired).
    #[serde(default)]
    pub errno: i64,
    /// Shared space payload (`data`) containing `sharedSpaceInfos[]` (`sharedSpaceId`/`shared_space_id`/`id`, `role`, `quotaUsed`, `quota`, `isCharge`, `product_endtime`, `product_expire_times`, `product_status`) and `space_num`.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpGetAllSharedSpaceInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/member/getallsharedspaceinfo";
    type Response = OstpGetAllSharedSpaceInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("biz_id", 1);
        Ok(form.into_form())
    }
}

/// Queries OSTP shared space invitation metadata (`/ostp/sharedspace/member/queryInviteInfo`).
///
/// Ref: `browserengine.dll @ 0x1805c57c0, 0x181846320`.
///
/// # Responses
///
/// - `0`: Success - returns invitation metadata payload.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone, Default)]
pub struct OstpQueryInviteInfo;

impl Endpoint for OstpQueryInviteInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/member/queryInviteInfo";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }
}

/// Allocates a capacity/privilege package to a member inside an OSTP shared space.
///
/// Ref: `core.asar (2-hop verified)`.
///
/// # Responses
///
/// - `0`: Allocation succeeded.
/// - `20220`: Recipient is not a member of the target shared space.
/// - `39509`: Recipient's SVIP duration limit has been reached.
/// - `90007`: No allocatable SVIP packages remaining.
/// - `!= 0`: Other `errno`: allocation failed with the returned server error code.
#[derive(Debug, Clone)]
pub struct OstpAllocatePack {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Allocation record ID (`alloc_id`).
    pub alloc_id: String,
    /// Ticket package ID (`package_id`).
    pub package_id: String,
    /// Ticket package type (`package_type`).
    pub package_type: u32,
    /// Recipient 64-bit Baidu user ID (`touk`).
    pub touk: u64,
}

impl Endpoint for OstpAllocatePack {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/ticket/api/allocatepack";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("sharedSpaceId", &self.shared_space_id)
            .push("alloc_id", &self.alloc_id)
            .push("package_id", &self.package_id)
            .push("package_type", self.package_type)
            .push("touk", self.touk);
        Ok(form.into_form())
    }
}

/// Lists OSTP package allocation records with optional sorting (`order_field`, `order_type`).
///
/// Common defaults are `order_field = "alloc_time"` and `order_type = "2"`.
///
/// Ref: `core.asar (2-hop verified)`.
///
/// # Responses
///
/// - `0`: Success - returns allocation records in `data.list[]`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpAllocateRecord {
    /// Optional sort field (`order_field`).
    pub order_field: Option<String>,
    /// Optional sort direction (`order_type`).
    pub order_type: Option<String>,
}

/// Response returned by [`OstpAllocateRecord`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpAllocateRecordResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Payload wrapper (`data`) containing `list[]` allocation records (`uk_uname`, `touk_uname`, `alloc_time` in Unix seconds).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpAllocateRecord {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/ticket/api/allocaterecord";
    type Response = OstpAllocateRecordResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push_opt("order_field", self.order_field.as_deref())
            .push_opt("order_type", self.order_type.as_deref());
        Ok(query.into_vec())
    }
}

/// Lists available OSTP ticket packages (`filter_type`, `order_field`, `order_type`).
///
/// Common defaults are `filter_type = 1`, `order_field = "expired_time"`, and `order_type = "2"`.
///
/// Ref: `core.asar (2-hop verified)`.
///
/// # Responses
///
/// - `0`: Success - returns `server_time` and package entries in `data.list[]`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpGetAllPackages {
    /// Optional package filter type (`filter_type`).
    pub filter_type: Option<u32>,
    /// Optional sort field (`order_field`).
    pub order_field: Option<String>,
    /// Optional sort direction (`order_type`).
    pub order_type: Option<String>,
}

/// Response returned by [`OstpGetAllPackages`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpGetAllPackagesResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server Unix timestamp in seconds (`server_time`), compared against `expired_time` to classify expired slots.
    #[serde(default)]
    pub server_time: Option<i64>,
    /// Payload wrapper (`data`) containing `list[]` package entries (`package_id`, `total_count`, `use_count`, `expired_time`, `start_time`, `package_type`, `combo_type`, `charge_type`, `value`, `status`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpGetAllPackages {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/ticket/api/getallpackages";
    type Response = OstpGetAllPackagesResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push_opt("filter_type", self.filter_type)
            .push_opt("order_field", self.order_field.as_deref())
            .push_opt("order_type", self.order_type.as_deref());
        Ok(query.into_vec())
    }
}

/// Initializes a chunked upload session into an OSTP shared space (`/api/ostp/file/upload/precreate`).
///
/// Ref: `bnusdk.dll @ 0x18028dfa0`.
///
/// # Responses
///
/// - `0`: Session created - see [`PrecreateResponse`].
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpPrecreate {
    /// Target remote path inside the OSTP shared space (`path`).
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

impl Endpoint for OstpPrecreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/api/ostp/file/upload/precreate";
    type Response = PrecreateResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", AppId::OstpSharedSpace);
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

/// Finalizes a chunked upload (or creates a folder) in an OSTP shared space
/// (`/api/ostp/file/upload/create?a=commit`).
///
/// Ref: `bnusdk.dll @ 0x18028bd30`.
///
/// # Responses
///
/// - `0`: File or directory committed - see [`CreateCommitResponse`].
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpCreateCommit {
    /// Target remote path inside the OSTP shared space (`path`).
    pub path: RemotePath,
    /// Total file size in bytes (`size`).
    pub size: u64,
    /// `0`=file, `1`=create directory (`isdir`).
    pub isdir: bool,
    /// Upload session ID from [`OstpPrecreate`] (`uploadid`).
    pub uploadid: Option<String>,
    /// Ordered chunk MD5 hashes (`block_list`).
    pub block_list: Vec<HexMd5Lower>,
    /// Duplicate filename strategy (`UploadRtype`).
    pub rtype: UploadRtype,
    /// Optional local creation Unix timestamp (`local_ctime`).
    pub local_ctime: Option<u64>,
    /// Optional local modification Unix timestamp (`local_mtime`).
    pub local_mtime: Option<u64>,
}

impl Endpoint for OstpCreateCommit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/api/ostp/file/upload/create";
    type Response = CreateCommitResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("a", "commit")
            .push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("size", self.size)
            .push_bool("isdir", self.isdir)
            .push("method", "post")
            .push("rtype", self.rtype)
            .push_json("block_list", &self.block_list)?
            .push_opt("uploadid", self.uploadid.as_deref())
            .push_opt("local_ctime", self.local_ctime)
            .push_opt("local_mtime", self.local_mtime);
        Ok(form.into_form())
    }
}

/// Fetches media metadata for a file inside an OSTP shared space (`/api/ostp/file/mediainfo`).
///
/// Ref: `browserengine.dll @ 0x1805d4fe0`.
///
/// # Responses
///
/// - `0`: Success - returns media codec, duration, and resolution metadata.
/// - `!= 0`: Other `errno`: server error.
///
/// # Example
/// ```ignore
/// let info = client.execute(&ostp::OstpFileMediaInfo {
///     media_type: "M3U8_AUTO_720".into(),
///     path: RemotePath::new("/shared/video.mp4")?,
///     shared_space_id: "space_123".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`crate::api::media::OstpStreaming`]
#[derive(Debug, Clone)]
pub struct OstpFileMediaInfo {
    /// Target media profile (`type`, e.g. `M3U8_AUTO_720`).
    pub media_type: String,
    /// Remote file path inside the shared space (`path`).
    pub path: RemotePath,
    /// OSTP shared space ID (`sharedSpaceId`).
    pub shared_space_id: String,
}

/// Response returned by [`OstpFileMediaInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpMediaInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Returned media metadata payload (`info`).
    #[serde(default)]
    pub info: Option<serde_json::Value>,
    /// Additional media metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpFileMediaInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/mediainfo";
    type Response = OstpMediaInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("type", &self.media_type)
            .push("path", &self.path)
            .push("ehps", 0)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }
}

// ============================================================================
// File comments (`/api/ostp/file/comment/*`)
// ============================================================================

/// Optional media timecode anchor (`index_info`) attached to a comment.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpCommentIndexInfo {
    /// Index kind (`1` = point timestamp, `2` = time range).
    #[serde(default)]
    pub index_type: u32,
    /// Anchor start offset in milliseconds (`start_index`).
    #[serde(default)]
    pub start_index: i64,
    /// Anchor end offset in milliseconds (`end_index`).
    #[serde(default)]
    pub end_index: i64,
}

/// Posts a new comment or reply on a file in an OSTP shared space
/// (`/api/ostp/file/comment/add`).
///
/// The `@baidu/enterprise-components` SDK prepends `/mid_mucw` when running outside direct OSTP
/// routing (`vh = e => Mz ? e : '/mid_mucw' + e`). Uses `POST` with a JSON body
/// (`nodecodeURIComponent: true` / `JSON.stringify`).
///
/// Ref: `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1358322`.
///
/// # Responses
///
/// - `0`: Success - comment created.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpCommentAdd {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Target file `fsid`.
    pub fsid: u64,
    /// Comment body text (`content`).
    pub content: String,
    /// Parent root comment ID for replies (`parent_id`; empty string for top-level comments).
    pub parent_id: String,
    /// Target user ID when replying (`reply_to_uk`; `0` for top-level comments).
    pub reply_to_uk: u64,
    /// Optional media timecode anchor (`index_info`).
    pub index_info: Option<OstpCommentIndexInfo>,
    /// Optional extra body fields merged into the request JSON (e.g. share scene fields).
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpCommentAdd`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpCommentAddResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Created comment payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpCommentAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/comment/add";
    type Response = OstpCommentAddResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut map = serde_json::Map::new();
        map.insert("fsid".into(), serde_json::json!(self.fsid));
        map.insert("content".into(), serde_json::json!(&self.content));
        map.insert("parent_id".into(), serde_json::json!(&self.parent_id));
        map.insert("reply_to_uk".into(), serde_json::json!(self.reply_to_uk));
        if let Some(info) = &self.index_info {
            map.insert("index_info".into(), serde_json::to_value(info)?);
        }
        for (k, v) in &self.extra_fields {
            map.insert(k.clone(), v.clone());
        }
        Ok(RequestBody::Json(serde_json::Value::Object(map)))
    }
}

/// Queries comment counts for up to 100 files in a shared-link/OSTP context
/// (`/api/ostp/file/comment/BatchCount`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:574.js @ 127550, 6979.js @ 401668`.
///
/// # Responses
///
/// - `0`: Success - returns `data.comments[]`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpCommentBatchCount {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// File IDs to count comments for (`fsIds`, max 100).
    pub fs_ids: Vec<u64>,
    /// Share short URL slug (`shorturl`).
    pub shorturl: String,
    /// Comment type filter (`comment_type`, client sends `1`).
    pub comment_type: u32,
}

/// Response payload wrapper for [`OstpCommentBatchCount`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpCommentBatchCountData {
    /// Per-file comment count entries (`comments[]`).
    #[serde(default)]
    pub comments: Vec<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpCommentBatchCount`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpCommentBatchCountResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Returned comment count payload (`data`).
    #[serde(default)]
    pub data: Option<OstpCommentBatchCountData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpCommentBatchCount {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/comment/BatchCount";
    type Response = OstpCommentBatchCountResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "fsIds": self.fs_ids,
            "shorturl": self.shorturl,
            "comment_type": self.comment_type,
        })))
    }
}

/// Deletes a comment from an OSTP shared space file (`/api/ostp/file/comment/delete`).
///
/// The `@baidu/enterprise-components` SDK prepends `/mid_mucw` when `Mz` is false. Uses `POST` with
/// a JSON body (`za` sets `nodecodeURIComponent: true`).
///
/// Ref: `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1361141`.
///
/// # Responses
///
/// - `0`: Success - comment deleted.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpCommentDelete {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Target file `fsid`.
    pub fsid: u64,
    /// Comment ID to delete (`comment_id`).
    pub comment_id: String,
    /// Optional extra body fields merged into the request JSON (e.g. share scene fields).
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpCommentDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/comment/delete";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut map = serde_json::Map::new();
        map.insert("comment_id".into(), serde_json::json!(&self.comment_id));
        map.insert("fsid".into(), serde_json::json!(self.fsid));
        for (k, v) in &self.extra_fields {
            map.insert(k.clone(), v.clone());
        }
        Ok(RequestBody::Json(serde_json::Value::Object(map)))
    }
}

/// Lists comments for a file in an OSTP shared space (`/api/ostp/file/comment/list`).
///
/// Uses `POST` with a JSON body (`za` sets `nodecodeURIComponent: true`).
///
/// Ref: `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1359417`.
///
/// # Responses
///
/// - `0`: Success - returns `data.comments`, `data.has_more`, `data.total_count`, `data.passback`,
///   `data.unread_count`, and `data.has_unread`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpCommentList {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Target file `fsid`.
    pub fsid: u64,
    /// Include total comment count (`need_total_count`).
    pub need_total_count: bool,
    /// Include unread comment count (`need_unread_count`).
    pub need_unread_count: bool,
    /// Optional pagination cursor (`passback`).
    pub passback: Option<String>,
    /// Optional root comment ID to anchor the listing around (`anchor_root_comment_id`).
    pub anchor_root_comment_id: Option<String>,
    /// Optional page size (`limit`).
    pub limit: Option<u32>,
    /// Sort order field (`order_by`, e.g. `"ctime"` or `"timecode"`).
    pub order_by: String,
    /// Descending sort flag (`desc`).
    pub desc: bool,
    /// When `true`, passes `at_me: true` to filter comments mentioning the current user.
    pub at_me: bool,
    /// Optional extra body fields merged into the request JSON.
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

/// Payload returned inside `data` by [`OstpCommentList`] and [`MucwCommentList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpCommentListData {
    /// Returned comment records (`comments[]`).
    #[serde(default)]
    pub comments: Vec<serde_json::Value>,
    /// Whether more pages exist (`has_more`).
    #[serde(default)]
    pub has_more: bool,
    /// Total number of comments (`total_count`).
    #[serde(default)]
    pub total_count: Option<u64>,
    /// Opaque pagination cursor (`passback`).
    #[serde(default)]
    pub passback: Option<String>,
    /// Unread comment count (`unread_count`).
    #[serde(default)]
    pub unread_count: Option<u64>,
    /// Whether unread comments exist (`has_unread`).
    #[serde(default)]
    pub has_unread: Option<bool>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpCommentList`] and [`MucwCommentList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpCommentListResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Returned comment listing payload (`data`).
    #[serde(default)]
    pub data: Option<OstpCommentListData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpCommentList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/comment/list";
    type Response = OstpCommentListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut map = serde_json::Map::new();
        map.insert("fsid".into(), serde_json::json!(self.fsid));
        map.insert(
            "need_total_count".into(),
            serde_json::json!(self.need_total_count),
        );
        map.insert(
            "need_unread_count".into(),
            serde_json::json!(self.need_unread_count),
        );
        if let Some(pb) = &self.passback {
            map.insert("passback".into(), serde_json::json!(pb));
        }
        if let Some(anchor) = &self.anchor_root_comment_id {
            map.insert("anchor_root_comment_id".into(), serde_json::json!(anchor));
        }
        if let Some(limit) = self.limit {
            map.insert("limit".into(), serde_json::json!(limit));
        }
        map.insert("order_by".into(), serde_json::json!(&self.order_by));
        map.insert("desc".into(), serde_json::json!(self.desc));
        if self.at_me {
            map.insert("at_me".into(), serde_json::json!(true));
        }
        for (k, v) in &self.extra_fields {
            map.insert(k.clone(), v.clone());
        }
        Ok(RequestBody::Json(serde_json::Value::Object(map)))
    }
}

/// Modifies the text of an existing comment in an OSTP shared space
/// (`/api/ostp/file/comment/modify`).
///
/// The `@baidu/enterprise-components` SDK prepends `/mid_mucw` when `Mz` is false. Uses `POST` with
/// a JSON body (`za` sets `nodecodeURIComponent: true`).
///
/// Ref: `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1360730`.
///
/// # Responses
///
/// - `0`: Success - comment updated.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpCommentModify {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Target file `fsid`.
    pub fsid: u64,
    /// Comment ID to update (`comment_id`).
    pub comment_id: String,
    /// Replacement comment text (`content`).
    pub content: String,
    /// Optional extra body fields merged into the request JSON.
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpCommentModify {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/comment/modify";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut map = serde_json::Map::new();
        map.insert("fsid".into(), serde_json::json!(self.fsid));
        map.insert("comment_id".into(), serde_json::json!(&self.comment_id));
        map.insert("content".into(), serde_json::json!(&self.content));
        for (k, v) in &self.extra_fields {
            map.insert(k.clone(), v.clone());
        }
        Ok(RequestBody::Json(serde_json::Value::Object(map)))
    }
}

// ============================================================================
// Core OSTP file operations (`/api/ostp/file/*`)
// ============================================================================

/// Copies files via the direct OSTP copy endpoint (`/api/ostp/file/copy`).
///
/// Used by the studio picker workflow (`6931.js:xr`) with `application/x-www-form-urlencoded` body.
///
/// Ref: `core.asar:6931.js @ 222560, 277051`.
///
/// # Responses
///
/// - `0`: Success - returns `data.taskid` when `async=1`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpFileCopy {
    /// Application ID (`app_id`, e.g. `250528` for personal or `118511220` for shared space).
    pub app_id: u64,
    /// Target OSTP `sharedSpaceId` (`0` for personal space).
    pub shared_space_id: String,
    /// Async execution mode (`async`, client sends `1`).
    pub async_mode: u32,
    /// JSON-encoded array of copy items (`filelist`).
    pub filelist: String,
    /// Duplicate filename strategy (`ondup`, e.g. `"newcopy"`).
    pub ondup: String,
}

/// Payload inside `data` returned by async OSTP file copy/move/teamshare operations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpTaskIdData {
    /// Async task identifier (`taskid`).
    #[serde(default)]
    pub taskid: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpFileCopy`], [`MucwFileCopy`], [`MucwFileMove`], [`MucwFileDelete`],
/// [`MucwCopyNetdiskToSpace`], [`MucwRecycleDelete`], and [`MucwRecycleRestore`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpFileOpResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Returned async task payload (`data`).
    #[serde(default)]
    pub data: Option<OstpTaskIdData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpFileCopy {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/copy";
    type Response = OstpFileOpResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("app_id", self.app_id)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("async", self.async_mode)
            .push("filelist", &self.filelist)
            .push("ondup", &self.ondup);
        Ok(form.into_form())
    }
}

/// Queries OSTP file metadata by file ID list (`/api/ostp/file/metaByID`).
///
/// Ref: `core.asar:renderer.js @ 6298502; 1199.js @ 15920`.
///
/// # Responses
///
/// - `0`: Success - returns metadata records under `data`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpFileMetaById {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// JSON-encoded array of file IDs (`file_list`).
    pub file_list: String,
    /// Optional extra query parameters forwarded by the caller.
    pub extra_params: BTreeMap<String, String>,
}

/// Response returned by [`OstpFileMetaById`] and [`OstpFileMetaByPath`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpFileMetaResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Returned file metadata payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpFileMetaById {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/metaByID";
    type Response = OstpFileMetaResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("file_list", &self.file_list)
            .extend_map(&self.extra_params);
        Ok(query.into_vec())
    }
}

/// Queries OSTP file metadata by remote path list (`/api/ostp/file/metaByPath`).
///
/// The `core.asar` caller (`1199.js`, `1423.js`, `3641.js`) sends `GET` with `sharedSpaceId` and
/// `filelist`; `@baidu/enterprise-components` (`file-vxTtJsaf.js`) also uses `POST` form with
/// `need_video_meta`.
///
/// Ref: `core.asar:renderer.js @ 6299553; 1199.js @ 15722; app.asar:file-vxTtJsaf.js @ 2615`.
///
/// # Responses
///
/// - `0`: Success - returns metadata records under `data`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpFileMetaByPath {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// JSON-encoded array of file paths (`filelist`).
    pub filelist: String,
    /// Optional flag requesting video metadata (`need_video_meta`: `0` or `1`).
    pub need_video_meta: Option<bool>,
    /// Optional extra query parameters forwarded by the caller.
    pub extra_params: BTreeMap<String, String>,
}

impl Endpoint for OstpFileMetaByPath {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/metaByPath";
    type Response = OstpFileMetaResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("filelist", &self.filelist);
        if let Some(v) = self.need_video_meta {
            query.push_bool("need_video_meta", v);
        }
        query.extend_map(&self.extra_params);
        Ok(query.into_vec())
    }
}

/// Polls status of an async OSTP file task (`/api/ostp/file/taskQuery`).
///
/// Used by the studio picker workflow (`6931.js:Or`).
///
/// Ref: `core.asar:6931.js @ 222852, 277217`.
///
/// # Responses
///
/// - `0`: Success - inspect `data.status` (`"success"`, `"failed"`, or running) and `data.task_errno`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpFileTaskQuery {
    /// Target OSTP `sharedSpaceId` (`0` for personal space).
    pub shared_space_id: String,
    /// Async task identifier (`task_id`).
    pub task_id: String,
}

/// Payload inside `data` returned by [`OstpFileTaskQuery`] and [`MucwFileTaskQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpFileTaskQueryData {
    /// Task state string (`status`, e.g. `"success"`, `"failed"`).
    #[serde(default)]
    pub status: Option<String>,
    /// Numeric failure code when `status == "failed"` (`task_errno`).
    #[serde(default)]
    pub task_errno: Option<i64>,
    /// Error message when `status == "failed"` (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Additional task payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpFileTaskQuery`] and [`MucwFileTaskQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpFileTaskQueryResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Async task status payload (`data`).
    #[serde(default)]
    pub data: Option<OstpFileTaskQueryData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpFileTaskQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/taskQuery";
    type Response = OstpFileTaskQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("task_id", &self.task_id);
        Ok(query.into_vec())
    }
}

/// Searches files across one or more OSTP shared spaces (`/api/ostp/file/unisearch`).
///
/// Ref: `core.asar:renderer.js @ 6300244; 252.js @ 275665; 2842.js @ 2060701`.
///
/// # Responses
///
/// - `0`: Success - returns search hits inside `data`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpFileUnisearch {
    /// Search keyword (`query`).
    pub query: String,
    /// List of target shared space IDs (first entry sent as `sharedSpaceId`; full JSON array as `sharedSpaceIds`).
    pub shared_space_ids: Vec<String>,
    /// Maximum results to return (`nums`, client defaults to `200`).
    pub nums: u32,
    /// Client unique identifier (`cuid`, client sends `""`).
    pub cuid: String,
}

/// Response returned by [`OstpFileUnisearch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpFileUnisearchResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Search results payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpFileUnisearch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/unisearch";
    type Response = OstpFileUnisearchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let primary = self
            .shared_space_ids
            .first()
            .map(String::as_str)
            .unwrap_or("");
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("query", &self.query)
            .push("sharedSpaceId", primary)
            .push_json("sharedSpaceIds", &self.shared_space_ids)?
            .push("nums", self.nums)
            .push("cuid", &self.cuid);
        Ok(query.into_vec())
    }
}

// ============================================================================
// Reddot notifications (`/api/ostp/file/reddot/*`)
// ============================================================================

/// Clears reddot notifications for an OSTP shared space (`/api/ostp/file/reddot/clear`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:renderer.js @ 6298134; 5911.js @ 663734; app.asar:webComponent-C_XsLJCh.js @ 1361141`.
///
/// # Responses
///
/// - `0`: Success - reddot cleared.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpReddotClear {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Reddot category (`reddot_type`, e.g. `"comment"` or `"dynamic"`).
    pub reddot_type: String,
    /// Target file ID (`fsid`; `0` for space-level dynamic reddot).
    pub fsid: u64,
    /// Optional extra body fields merged into the request JSON.
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpReddotClear {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/reddot/clear";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut map = serde_json::Map::new();
        map.insert("reddot_type".into(), serde_json::json!(&self.reddot_type));
        map.insert("fsid".into(), serde_json::json!(self.fsid));
        for (k, v) in &self.extra_fields {
            map.insert(k.clone(), v.clone());
        }
        Ok(RequestBody::Json(serde_json::Value::Object(map)))
    }
}

/// Reports a click on an OSTP reddot notification (`/api/ostp/file/reddot/click`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:renderer.js @ 6295813; 5911.js @ 751458; app.asar:webComponent-C_XsLJCh.js @ 1361789`.
///
/// # Responses
///
/// - `0`: Success - click recorded.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpReddotClick {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Reddot category (`reddot_type`, e.g. `"comment"` or `"dynamic"`).
    pub reddot_type: String,
    /// Optional target file ID (`fsid`, sent for `"comment"` reddots).
    pub fsid: Option<u64>,
    /// Optional extra body fields merged into the request JSON.
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpReddotClick {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/reddot/click";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut map = serde_json::Map::new();
        map.insert("reddot_type".into(), serde_json::json!(&self.reddot_type));
        if let Some(fsid) = self.fsid {
            map.insert("fsid".into(), serde_json::json!(fsid));
        }
        for (k, v) in &self.extra_fields {
            map.insert(k.clone(), v.clone());
        }
        Ok(RequestBody::Json(serde_json::Value::Object(map)))
    }
}

/// Queries whether the current user has unread OSTP reddot notifications
/// (`/api/ostp/file/reddot/get`).
///
/// Uses `POST` with an empty form body and query parameters from `renderer.js:J1`.
///
/// Ref: `core.asar:renderer.js @ 6295250, 7722028`.
///
/// # Responses
///
/// - `0`: Success - returns `data.has_reddot`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpReddotGet {
    /// Optional target OSTP `sharedSpaceId` (omitted for global slider reddot).
    pub shared_space_id: Option<String>,
    /// Optional business ID (`biz_id`).
    pub biz_id: Option<u32>,
    /// Optional extra query parameters forwarded by the caller.
    pub extra_params: BTreeMap<String, String>,
}

/// Payload inside `data` returned by [`OstpReddotGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpReddotGetData {
    /// Whether unread notifications exist (`has_reddot`).
    #[serde(default)]
    pub has_reddot: Option<serde_json::Value>,
    /// Additional reddot payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpReddotGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpReddotGetResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Returned reddot status payload (`data`).
    #[serde(default)]
    pub data: Option<OstpReddotGetData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpReddotGet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/reddot/get";
    type Response = OstpReddotGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push_opt("sharedSpaceId", self.shared_space_id.as_deref())
            .push_opt("biz_id", self.biz_id)
            .extend_map(&self.extra_params);
        Ok(query.into_vec())
    }
}

/// Removes specific comment or dynamic reddot entries (`/api/ostp/file/reddot/remove`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:renderer.js @ 6294616; 2842.js @ 2074488; app.asar:webComponent-C_XsLJCh.js @ 1361500`.
///
/// # Responses
///
/// - `0`: Success - targeted reddot entries removed.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpReddotRemove {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Reddot category (`reddot_type`, e.g. `"comment"` or `"dynamic"`).
    pub reddot_type: String,
    /// Comment IDs or objects to clear (`comments`).
    pub comments: Vec<serde_json::Value>,
    /// Optional dynamic notification IDs to clear (`dynamic_ids`).
    pub dynamic_ids: Option<Vec<String>>,
    /// Optional extra body fields merged into the request JSON.
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpReddotRemove {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/file/reddot/remove";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut map = serde_json::Map::new();
        map.insert("reddot_type".into(), serde_json::json!(&self.reddot_type));
        map.insert(
            "comments".into(),
            serde_json::Value::Array(self.comments.clone()),
        );
        if let Some(ids) = &self.dynamic_ids {
            map.insert("dynamic_ids".into(), serde_json::json!(ids));
        }
        for (k, v) in &self.extra_fields {
            map.insert(k.clone(), v.clone());
        }
        Ok(RequestBody::Json(serde_json::Value::Object(map)))
    }
}

// ============================================================================
// Message center (`/api/ostp/msgcenter/*`)
// ============================================================================

/// Fetches detail payload for a long-chain OSTP message notification
/// (`/api/ostp/msgcenter/msg/longchaindetail`).
///
/// Ref: `core.asar:renderer.js @ 6294805; 2842.js @ 3357194`.
///
/// # Responses
///
/// - `0`: Success - returns `data.content`, `data.title`, `data.comment_info`, `data.params`, and `data.logid`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpMsgLongChainDetail {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Notification log ID (`logid`).
    pub logid: String,
    /// Notification type code (`type`, client defaults to `"0"`).
    pub msg_type: String,
}

/// Payload inside `data` returned by [`OstpMsgLongChainDetail`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpMsgLongChainDetailData {
    /// Notification body text (`content`).
    #[serde(default)]
    pub content: Option<String>,
    /// Notification title (`title`).
    #[serde(default)]
    pub title: Option<String>,
    /// Attached comment metadata (`comment_info`).
    #[serde(default)]
    pub comment_info: Option<serde_json::Value>,
    /// Extra notification parameters (`params`).
    #[serde(default)]
    pub params: Option<serde_json::Value>,
    /// Notification log ID (`logid`).
    #[serde(default)]
    pub logid: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpMsgLongChainDetail`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpMsgLongChainDetailResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Notification detail payload (`data`).
    #[serde(default)]
    pub data: Option<OstpMsgLongChainDetailData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpMsgLongChainDetail {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostp/msgcenter/msg/longchaindetail";
    type Response = OstpMsgLongChainDetailResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("logid", &self.logid)
            .push("type", &self.msg_type);
        Ok(query.into_vec())
    }
}

// ============================================================================
// Photo-live album project APIs (`/api/ostpproj/album/*`)
// ============================================================================

/// Generic JSON envelope for `/api/ostpproj/album/*` endpoints returning arbitrary `data`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Response payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

fn push_ostp_proj_ctx(query: &mut Params, shared_space_id: u64) {
    if shared_space_id != 0 {
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", shared_space_id);
    } else {
        query
            .push("app_id", AppId::Personal)
            .push("sharedSpaceId", 0);
    }
}

/// Fetches AI processing status for a batch of photos inside a live album project
/// (`/api/ostpproj/album/aiprocess`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:1199.js @ 20629; 8846.js @ 697637`.
///
/// # Responses
///
/// - `0`: Success - returns `data.photo_infos[]`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumAiProcess {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
    /// Photo IDs to query (`photo_ids`).
    pub photo_ids: Vec<u64>,
}

/// Payload inside `data` returned by [`OstpProjAlbumAiProcess`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumAiProcessData {
    /// Per-photo AI status objects (`photo_infos[]`: `photo_id`, `risk_status`, `beautify_status`, `pick_status`, `publish_status`).
    #[serde(default)]
    pub photo_infos: Vec<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpProjAlbumAiProcess`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumAiProcessResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Returned AI processing payload (`data`).
    #[serde(default)]
    pub data: Option<OstpProjAlbumAiProcessData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjAlbumAiProcess {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/aiprocess";
    type Response = OstpProjAlbumAiProcessResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "album_id": self.album_id,
            "photo_ids": self.photo_ids,
        })))
    }
}

/// Exchanges AI points for retouch or pick privileges on a live album project
/// (`/api/ostpproj/album/exchange`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:4832.js @ 14883; 8846.js @ 721785`.
///
/// # Responses
///
/// - `0`: Success - check `data.not_enough` to see whether points were insufficient.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumExchange {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Exchange action type (`type`: retouch vs pick).
    pub exchange_type: u32,
    /// Privilege identifier (`privilege_id`, client sends `"aiPointPrivilege"`).
    pub privilege_id: String,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
}

/// Payload inside `data` returned by [`OstpProjAlbumExchange`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumExchangeData {
    /// Whether the user lacks enough AI points (`not_enough`).
    #[serde(default)]
    pub not_enough: Option<bool>,
    /// Additional exchange result fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpProjAlbumExchange`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumExchangeResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Exchange result payload (`data`).
    #[serde(default)]
    pub data: Option<OstpProjAlbumExchangeData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjAlbumExchange {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/exchange";
    type Response = OstpProjAlbumExchangeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "type": self.exchange_type,
            "privilege_id": self.privilege_id,
            "album_id": self.album_id,
        })))
    }
}

/// Starts an async export task for a live album project (`/api/ostpproj/album/export`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:4832.js @ 14704, 23738, 30760`.
///
/// # Responses
///
/// - `0`: Success - returns `data.task_id` to poll with [`OstpProjAlbumTaskQuery`].
/// - `!= 0`: Other `errno`: export failed (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumExport {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
    /// Whether to export all photos (`export_all`).
    pub export_all: bool,
    /// Export format/mode (`export_type`).
    pub export_type: u32,
    /// Destination path (`path`, client sends `""` for share export).
    pub path: String,
}

/// Payload inside `data` returned by [`OstpProjAlbumExport`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumExportData {
    /// Async export task ID (`task_id`).
    #[serde(default)]
    pub task_id: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpProjAlbumExport`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumExportResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Export task payload (`data`).
    #[serde(default)]
    pub data: Option<OstpProjAlbumExportData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjAlbumExport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/export";
    type Response = OstpProjAlbumExportResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "album_id": self.album_id,
            "export_all": self.export_all,
            "export_type": self.export_type,
            "path": self.path,
        })))
    }
}

/// Sends a live-session heartbeat for a photo-live album project
/// (`/api/ostpproj/album/heartbeat`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:8846.js @ 681826, 694586`.
///
/// # Responses
///
/// - `0`: Success - heartbeat acknowledged.
/// - `54119`: Connected device limit reached.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumHeartbeat {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
}

impl Endpoint for OstpProjAlbumHeartbeat {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/heartbeat";
    type Response = OstpProjAlbumResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "album_id": self.album_id,
        })))
    }
}

/// Lists photos inside a photo-live album project (`/api/ostpproj/album/photolist`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:1199.js @ 19762; 8846.js @ 702083`.
///
/// # Responses
///
/// - `0`: Success - returns `data.list[]` and `data.has_more`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumPhotoList {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Number of items per page (`page_size`).
    pub page_size: u32,
    /// Status filter (`status`, e.g. `0` = all, `6` = abnormal).
    pub status: u32,
}

/// Payload inside `data` returned by [`OstpProjAlbumPhotoList`] and [`OstpProjAlbumList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumPagedListData {
    /// Returned album or photo records (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Whether additional pages exist (`has_more`).
    #[serde(default)]
    pub has_more: bool,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpProjAlbumPhotoList`] and [`OstpProjAlbumList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumPagedListResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Paginated list payload (`data`).
    #[serde(default)]
    pub data: Option<OstpProjAlbumPagedListData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjAlbumPhotoList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/photolist";
    type Response = OstpProjAlbumPagedListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "album_id": self.album_id,
            "page": self.page,
            "page_size": self.page_size,
            "status": self.status,
        })))
    }
}

/// Retries failed processing on one or more photos in a live album project
/// (`/api/ostpproj/album/photoRetry`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:1199.js @ 19583; 4962.js @ 32237; 8846.js @ 716721`.
///
/// # Responses
///
/// - `0`: Success - retry queued.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumPhotoRetry {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
    /// Photo IDs to retry (`photo_ids`).
    pub photo_ids: Vec<u64>,
}

impl Endpoint for OstpProjAlbumPhotoRetry {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/photoRetry";
    type Response = OstpProjAlbumResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "album_id": self.album_id,
            "photo_ids": self.photo_ids,
        })))
    }
}

/// Updates publish status for photos in a live album project (`/api/ostpproj/album/photoset`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:1199.js @ 19941; 4962.js @ 30366, 31352`.
///
/// # Responses
///
/// - `0`: Success - returns `data.photo_info[]`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumPhotoSet {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
    /// Photo IDs to update (`photo_ids`).
    pub photo_ids: Vec<u64>,
    /// Target publish status (`status`, e.g. publish vs unpublish).
    pub status: u32,
}

/// Payload inside `data` returned by [`OstpProjAlbumPhotoSet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumPhotoSetData {
    /// Updated photo records (`photo_info[]`).
    #[serde(default)]
    pub photo_info: Vec<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpProjAlbumPhotoSet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumPhotoSetResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Updated photo status payload (`data`).
    #[serde(default)]
    pub data: Option<OstpProjAlbumPhotoSetData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjAlbumPhotoSet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/photoset";
    type Response = OstpProjAlbumPhotoSetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "album_id": self.album_id,
            "photo_ids": self.photo_ids,
            "status": self.status,
        })))
    }
}

/// Creates a new photo-live album project (`/api/ostpproj/album/projcreate`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:4832.js @ 15287; 8846.js @ 540351`.
///
/// # Responses
///
/// - `0`: Success - returns newly created album project payload in `data`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumCreate {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Album display name (`name`).
    pub name: String,
    /// Album type (`album_type`: `1` = personal, `2` = team space).
    pub album_type: u32,
    /// Enable automated workflow flag (`enable_workflow`, client sends `1`).
    pub enable_workflow: u32,
}

impl Endpoint for OstpProjAlbumCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/projcreate";
    type Response = OstpProjAlbumResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "name": self.name,
            "album_type": self.album_type,
            "sharedSpaceId": self.shared_space_id,
            "enable_workflow": self.enable_workflow,
        })))
    }
}

/// Deletes a photo-live album project (`/api/ostpproj/album/projdel`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:4832.js @ 15986; 8846.js @ 610416`.
///
/// # Responses
///
/// - `0`: Success - album deleted.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumDelete {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
}

impl Endpoint for OstpProjAlbumDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/projdel";
    type Response = OstpProjAlbumResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "album_id": self.album_id,
        })))
    }
}

/// Retrieves metadata for a photo-live album project (`/api/ostpproj/album/projinfo`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:4832.js @ 14145, 29749; 8846.js @ 698870`.
///
/// # Responses
///
/// - `0`: Success - returns `data.album_info` (including `album_base_info`).
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumInfo {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
}

/// Payload inside `data` returned by [`OstpProjAlbumInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumInfoData {
    /// Album metadata object (`album_info`), containing `album_base_info` (`name`, `path`, `risk`, `sharedSpaceId`, `role`).
    #[serde(default)]
    pub album_info: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpProjAlbumInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumInfoResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Album info payload (`data`).
    #[serde(default)]
    pub data: Option<OstpProjAlbumInfoData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjAlbumInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/projinfo";
    type Response = OstpProjAlbumInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "album_id": self.album_id,
        })))
    }
}

/// Lists photo-live album projects (`/api/ostpproj/album/projlist`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:4832.js @ 16167; 8846.js @ 608318`.
///
/// # Responses
///
/// - `0`: Success - returns `data.list[]` and `data.has_more`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumList {
    /// Target OSTP `sharedSpaceId` (`0` for personal albums).
    pub shared_space_id: u64,
    /// Number of albums per page (`num`, client sends `20`).
    pub num: u32,
    /// 1-based page index (`page`).
    pub page: u32,
    /// Sort field (`orderby`).
    pub orderby: String,
    /// Descending sort flag (`desc`).
    pub desc: bool,
    /// Album type filter array (`album_type`, e.g. `[1]` for personal).
    pub album_type: Vec<u32>,
}

impl Endpoint for OstpProjAlbumList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/projlist";
    type Response = OstpProjAlbumPagedListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "num": self.num,
            "page": self.page,
            "orderby": self.orderby,
            "desc": self.desc,
            "album_type": self.album_type,
        })))
    }
}

/// Fetches the live share link and QR code URL for a photo-live album project
/// (`/api/ostpproj/album/projlivelink`).
///
/// Uses `POST` with an empty JSON body (`nodecodeURIComponent: true`) and query parameters.
///
/// Ref: `core.asar:4832.js @ 15600; 8846.js @ 549620`.
///
/// # Responses
///
/// - `0`: Success - returns `data.qrcode_url` and `data.url`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumLiveLink {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
}

/// Payload inside `data` returned by [`OstpProjAlbumLiveLink`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumLiveLinkData {
    /// QR code image URL (`qrcode_url`).
    #[serde(default)]
    pub qrcode_url: Option<String>,
    /// Live album share URL (`url`).
    #[serde(default)]
    pub url: Option<String>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpProjAlbumLiveLink`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumLiveLinkResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Returned share link and QR code payload (`data`).
    #[serde(default)]
    pub data: Option<OstpProjAlbumLiveLinkData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjAlbumLiveLink {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/projlivelink";
    type Response = OstpProjAlbumLiveLinkResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        query.push("album_id", self.album_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({})))
    }
}

/// Updates settings (name or workflow toggle) on a photo-live album project
/// (`/api/ostpproj/album/projset`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:4832.js @ 14500; 8846.js @ 704555, 705331`.
///
/// # Responses
///
/// - `0`: Success - project settings updated.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumSet {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
    /// Optional updated album title (`name`).
    pub name: Option<String>,
    /// Optional workflow toggle (`enable_workflow`).
    pub enable_workflow: Option<u32>,
}

impl Endpoint for OstpProjAlbumSet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/projset";
    type Response = OstpProjAlbumResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut map = serde_json::Map::new();
        map.insert("album_id".into(), serde_json::json!(self.album_id));
        if let Some(name) = &self.name {
            map.insert("name".into(), serde_json::json!(name));
        }
        if let Some(wf) = self.enable_workflow {
            map.insert("enable_workflow".into(), serde_json::json!(wf));
        }
        Ok(RequestBody::Json(serde_json::Value::Object(map)))
    }
}

/// Polls status of an async live album export task (`/api/ostpproj/album/taskquery`).
///
/// Uses `POST` with an empty JSON body (`nodecodeURIComponent: true`) and query parameter `task_id`.
///
/// Ref: `core.asar:4832.js @ 14538, 24096`.
///
/// # Responses
///
/// - `0`: Success - inspect `data.task_status` (`"success"` or `"failed"`) and `data.export_path`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpProjAlbumTaskQuery {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Async task identifier (`task_id`).
    pub task_id: String,
}

/// Payload inside `data` returned by [`OstpProjAlbumTaskQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumTaskQueryData {
    /// Task state string (`task_status`: `"success"`, `"failed"`, etc.).
    #[serde(default)]
    pub task_status: Option<String>,
    /// Exported directory/file path when completed (`export_path`).
    #[serde(default)]
    pub export_path: Option<String>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpProjAlbumTaskQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjAlbumTaskQueryResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Task status payload (`data`).
    #[serde(default)]
    pub data: Option<OstpProjAlbumTaskQueryData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjAlbumTaskQuery {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/taskquery";
    type Response = OstpProjAlbumTaskQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        query.push("task_id", &self.task_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({})))
    }
}

/// Upgrades a personal live album project into a team shared space
/// (`/api/ostpproj/album/upgrade`).
///
/// Uses `POST` with an empty JSON body (`nodecodeURIComponent: true`) and query params
/// `sharedSpaceId` and `album_id`.
///
/// Ref: `core.asar:4832.js @ 15058; 8846.js @ 664271`.
///
/// # Responses
///
/// - `0`: Success - returns upgraded project payload in `data`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjAlbumUpgrade {
    /// Destination OSTP `sharedSpaceId`.
    pub shared_space_id: u64,
    /// Target live album ID (`album_id`).
    pub album_id: u64,
}

impl Endpoint for OstpProjAlbumUpgrade {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/album/upgrade";
    type Response = OstpProjAlbumResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        query.push("album_id", self.album_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({})))
    }
}

// ============================================================================
// Project capacity, risk check, guide tasks, and studio pick APIs
// ============================================================================

/// Fetches capacity status and warning message for an OSTP project (`/api/ostpproj/capacity/info`).
///
/// Uses `POST` with an `application/x-www-form-urlencoded` body.
///
/// Ref: `core.asar:8846.js @ 704215`.
///
/// # Responses
///
/// - `0`: Success - returns `status` (e.g. `"normal"`) and optional `warningMessage`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpProjCapacityInfo {
    /// Target OSTP `sharedSpaceId` (`0` for personal album).
    pub shared_space_id: u64,
    /// Target project ID (`projid`).
    pub projid: u64,
}

/// Response returned by [`OstpProjCapacityInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjCapacityInfoResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Capacity status string (`status`, e.g. `"normal"`).
    #[serde(default)]
    pub status: Option<String>,
    /// Optional human-readable warning message (`warningMessage`).
    #[serde(default, rename = "warningMessage")]
    pub warning_message: Option<String>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjCapacityInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/capacity/info";
    type Response = OstpProjCapacityInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        push_ostp_proj_ctx(&mut query, self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("projid", self.projid);
        Ok(form.into_form())
    }
}

/// Runs server-side content risk checking on text strings (`/api/ostpproj/common/textriskcheck`).
///
/// Uses `POST` with form field `texts` containing a JSON-encoded string array.
///
/// Ref: `core.asar:6931.js @ 224212, 282755`.
///
/// # Responses
///
/// - `0`: Success - inspect `data.hittexts` (non-empty means risk hit).
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpProjTextRiskCheck {
    /// Text strings to check (`texts`, serialized as JSON array).
    pub texts: Vec<String>,
}

/// Payload inside `data` returned by [`OstpProjTextRiskCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjTextRiskCheckData {
    /// Matched violating text entries (`hittexts[]`).
    #[serde(default)]
    pub hittexts: Vec<String>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpProjTextRiskCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjTextRiskCheckResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Risk check result payload (`data`).
    #[serde(default)]
    pub data: Option<OstpProjTextRiskCheckData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjTextRiskCheck {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/common/textriskcheck";
    type Response = OstpProjTextRiskCheckResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("texts", &self.texts)?;
        Ok(form.into_form())
    }
}

/// Marks an onboarding guide task as completed for an OSTP shared space
/// (`/api/ostpproj/guidetask/complete`).
///
/// Ref: `core.asar:5911.js @ 712905`.
///
/// # Responses
///
/// - `0`: Success - task marked completed.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpProjGuideTaskComplete {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Onboarding task type identifier (`task_type`).
    pub task_type: u32,
}

impl Endpoint for OstpProjGuideTaskComplete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/guidetask/complete";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("sharedSpaceId", &self.shared_space_id)
            .push("task_type", self.task_type);
        Ok(form.into_form())
    }
}

/// Lists all onboarding guide tasks and completion states for an OSTP shared space
/// (`/api/ostpproj/guidetask/getall`).
///
/// Ref: `core.asar:5911.js @ 697857`.
///
/// # Responses
///
/// - `0`: Success - returns `data[]` array of per-space task lists (`sharedSpaceId`, `tasks[]`).
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpProjGuideTaskGetAll {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
}

/// Response returned by [`OstpProjGuideTaskGetAll`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjGuideTaskGetAllResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Array of per-space task bundles (`data[]`).
    #[serde(default)]
    pub data: Vec<serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjGuideTaskGetAll {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/guidetask/getall";
    type Response = OstpProjGuideTaskGetAllResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }
}

/// Fetches WeChat mini-program QR code metadata for a studio pick project
/// (`/api/ostpproj/pick/studio/getMiniProgramInfo`).
///
/// Ref: `core.asar:6931.js @ 223164, 286011`.
///
/// # Responses
///
/// - `0`: Success - returns `data.miniProgramPicSrcLink` and `data.projectName`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpProjPickGetMiniProgramInfo {
    /// Target studio pick project ID (`projectId`).
    pub project_id: String,
}

/// Payload inside `data` returned by [`OstpProjPickGetMiniProgramInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjPickMiniProgramData {
    /// Mini-program QR code image URL (`miniProgramPicSrcLink`).
    #[serde(default, rename = "miniProgramPicSrcLink")]
    pub mini_program_pic_src_link: Option<String>,
    /// Project display name (`projectName`).
    #[serde(default, rename = "projectName")]
    pub project_name: Option<String>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpProjPickGetMiniProgramInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjPickGetMiniProgramInfoResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Returned mini-program metadata payload (`data`).
    #[serde(default)]
    pub data: Option<OstpProjPickMiniProgramData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjPickGetMiniProgramInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/pick/studio/getMiniProgramInfo";
    type Response = OstpProjPickGetMiniProgramInfoResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("projectId", &self.project_id);
        Ok(form.into_form())
    }
}

/// Creates a studio photo-picking project (`/api/ostpproj/pick/studio/projcreate`).
///
/// Uses `POST` with an `application/x-www-form-urlencoded` body.
///
/// Ref: `core.asar:6931.js @ 221957, 281063`.
///
/// # Responses
///
/// - `0`: Success - returns `data.projid`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpProjPickCreate {
    /// Project display name (`name`).
    pub name: String,
    /// Remote directory path (`path`, e.g. `"/百度网盘一站式平台/选片"`).
    pub path: RemotePath,
    /// Picking project model (`pickProjModel`, client sends `0`).
    pub pick_proj_model: u32,
    /// Require extraction password (`enpickpwd`).
    pub enpickpwd: bool,
    /// Extraction password value (`pickpwd`; empty when disabled).
    pub pickpwd: String,
    /// Number of free picks allowed (`freepicknum`).
    pub freepicknum: u32,
    /// Enable comments flag (`encomment`, client sends `1`).
    pub encomment: bool,
    /// Enable pick notifications (`isPickNotify`, client sends `1`).
    pub is_pick_notify: bool,
    /// Notification phone number (`notifyPhone`).
    pub notify_phone: String,
    /// Allow downloading all originals (`downallorigin`).
    pub downallorigin: bool,
    /// Creation source code (`createSource`, client sends `1`).
    pub create_source: u32,
    /// Enable paid extra picks (`enaddition`).
    pub enaddition: bool,
    /// Extra pick unit price in fen (`additionprice`, `0` when disabled).
    pub additionprice: u64,
    /// Enable watermark flag (`enwatermark`).
    pub enwatermark: bool,
    /// Optional watermark type (`watermarktype`: `0` = text, `1` = image).
    pub watermarktype: Option<u32>,
    /// Optional watermark opacity (`watermarkalpha`).
    pub watermarkalpha: Option<f64>,
    /// Optional watermark spacing (`watermarkgap`).
    pub watermarkgap: Option<u32>,
    /// Optional watermark image URL (`watermarkimgurl`).
    pub watermarkimgurl: Option<String>,
    /// Optional watermark text (`watermarktext`).
    pub watermarktext: Option<String>,
}

/// Payload inside `data` returned by [`OstpProjPickCreate`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjPickCreateData {
    /// Newly created project ID (`projid`).
    #[serde(default)]
    pub projid: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpProjPickCreate`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpProjPickCreateResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Created project payload (`data`).
    #[serde(default)]
    pub data: Option<OstpProjPickCreateData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpProjPickCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/pick/studio/projcreate";
    type Response = OstpProjPickCreateResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("name", &self.name)
            .push("path", &self.path)
            .push("pickProjModel", self.pick_proj_model)
            .push_bool("enpickpwd", self.enpickpwd)
            .push("pickpwd", &self.pickpwd)
            .push("freepicknum", self.freepicknum)
            .push_bool("encomment", self.encomment)
            .push_bool("isPickNotify", self.is_pick_notify)
            .push("notifyPhone", &self.notify_phone)
            .push_bool("downallorigin", self.downallorigin)
            .push("createSource", self.create_source)
            .push_bool("enaddition", self.enaddition)
            .push("additionprice", self.additionprice)
            .push_bool("enwatermark", self.enwatermark)
            .push_opt("watermarktype", self.watermarktype)
            .push_opt("watermarkalpha", self.watermarkalpha)
            .push_opt("watermarkgap", self.watermarkgap)
            .push_opt("watermarkimgurl", self.watermarkimgurl.as_deref())
            .push_opt("watermarktext", self.watermarktext.as_deref());
        Ok(form.into_form())
    }
}

/// Updates settings on an existing studio photo-picking project
/// (`/api/ostpproj/pick/studio/projset`).
///
/// Uses `POST` with an `application/x-www-form-urlencoded` body.
///
/// Ref: `core.asar:6931.js @ 222267, 278628`.
///
/// # Responses
///
/// - `0`: Success - project settings updated.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpProjPickSet {
    /// Target studio pick project ID (`projid`).
    pub projid: String,
    /// Project display name (`name`).
    pub name: String,
    /// Require extraction password (`enpickpwd`).
    pub enpickpwd: bool,
    /// Extraction password value (`pickpwd`; empty when disabled).
    pub pickpwd: String,
    /// Number of free picks allowed (`freepicknum`).
    pub freepicknum: u32,
    /// Notification phone number (`notifyPhone`).
    pub notify_phone: String,
    /// Allow downloading all originals (`downallorigin`).
    pub downallorigin: bool,
    /// Enable paid extra picks (`enaddition`).
    pub enaddition: bool,
    /// Extra pick unit price in fen (`additionprice`, `0` when disabled).
    pub additionprice: u64,
    /// Enable watermark flag (`enwatermark`).
    pub enwatermark: bool,
    /// Optional watermark type (`watermarktype`: `0` = text, `1` = image).
    pub watermarktype: Option<u32>,
    /// Optional watermark opacity (`watermarkalpha`).
    pub watermarkalpha: Option<f64>,
    /// Optional watermark spacing (`watermarkgap`).
    pub watermarkgap: Option<u32>,
    /// Optional watermark image URL (`watermarkimgurl`).
    pub watermarkimgurl: Option<String>,
    /// Optional watermark text (`watermarktext`).
    pub watermarktext: Option<String>,
}

impl Endpoint for OstpProjPickSet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/pick/studio/projset";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("projid", &self.projid)
            .push("name", &self.name)
            .push_bool("enpickpwd", self.enpickpwd)
            .push("pickpwd", &self.pickpwd)
            .push("freepicknum", self.freepicknum)
            .push("notifyPhone", &self.notify_phone)
            .push_bool("downallorigin", self.downallorigin)
            .push_bool("enaddition", self.enaddition)
            .push("additionprice", self.additionprice)
            .push_bool("enwatermark", self.enwatermark)
            .push_opt("watermarktype", self.watermarktype)
            .push_opt("watermarkalpha", self.watermarkalpha)
            .push_opt("watermarkgap", self.watermarkgap)
            .push_opt("watermarkimgurl", self.watermarkimgurl.as_deref())
            .push_opt("watermarktext", self.watermarktext.as_deref());
        Ok(form.into_form())
    }
}

/// Uploads a base64-encoded watermark image for a studio pick project
/// (`/api/ostpproj/pick/studio/uploadimg`).
///
/// Uses `POST` with an `application/x-www-form-urlencoded` body.
///
/// Ref: `core.asar:6931.js @ 223400, 283296`.
///
/// # Responses
///
/// - `0`: Success - watermark image uploaded.
/// - `56202`: Uploaded image failed content moderation.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpProjPickUploadImg {
    /// Target studio pick project ID (`projid`).
    pub projid: String,
    /// Image file extension/type (`file_type`).
    pub file_type: String,
    /// Base64-encoded image payload without the `data:...;base64,` prefix (`file`).
    pub file: String,
    /// Upload channel identifier (`channel`, client sends `0`).
    pub channel: u32,
}

impl Endpoint for OstpProjPickUploadImg {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpproj/pick/studio/uploadimg";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("projid", &self.projid)
            .push("file_type", &self.file_type)
            .push("file", &self.file)
            .push("channel", self.channel);
        Ok(form.into_form())
    }
}

// ============================================================================
// Multi-user collaboration space file APIs (`/mid_mucw/api/ostp/file/*`)
// ============================================================================

/// Lists files by category inside a multi-user collaboration space
/// (`/mid_mucw/api/ostp/file/categoryList`).
///
/// Uses `POST` with query params and a form body mirroring the query fields (`1199.js:l`).
///
/// Ref: `core.asar:renderer.js @ 6300161; 1199.js @ 14011`.
///
/// # Responses
///
/// - `0`: Success - returns matching entries under `data`.
/// - `-6`: Session expired / login required.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwFileCategoryList {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Category IDs (`categories`, serialized as `[id1,id2,...]`).
    pub categories: Vec<u32>,
    /// Root directory path to search under (`path`).
    pub path: RemotePath,
    /// Recursive traversal flag (`recursion`, client sends `1`).
    pub recursion: u32,
    /// Sort column (`order`).
    pub order: String,
    /// Descending sort flag (`desc`).
    pub desc: bool,
    /// Filter risky files flag (`filter_risk`, client sends `0`).
    pub filter_risk: u32,
    /// Include comment summary info (`show_comment_info`).
    pub show_comment_info: bool,
    /// Include video metadata (`need_video_meta`, client sends `1`).
    pub need_video_meta: bool,
}

impl Endpoint for MucwFileCategoryList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/categoryList";
    type Response = OstpFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let cats = format!(
            "[{}]",
            self.categories
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        );
        let mut query = Params::new();
        query
            .push("categories", cats)
            .push("path", &self.path)
            .push("recursion", self.recursion)
            .push("order", &self.order)
            .push_bool("desc", self.desc)
            .push("filter_risk", self.filter_risk)
            .push_bool("show_comment_info", self.show_comment_info)
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push_bool("need_video_meta", self.need_video_meta);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let cats = format!(
            "[{}]",
            self.categories
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        );
        let mut form = Params::new();
        form.push("categories", cats)
            .push("path", &self.path)
            .push("order", &self.order)
            .push_bool("desc", self.desc)
            .push_bool("show_comment_info", self.show_comment_info)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(form.into_form())
    }
}

/// Lists comments for a file via the `/mid_mucw` gateway (`/mid_mucw/api/ostp/file/comment/list`).
///
/// Used by share-preview and desktop sidebars (`574.js:a`, `6979.js`) with a JSON body
/// (`nodecodeURIComponent: true`).
///
/// Ref: `core.asar:574.js @ 126716; 6979.js @ 400834`.
///
/// # Responses
///
/// - `0`: Success - returns `data.comments`, `data.has_more`, `data.total_count`, `data.passback`,
///   `data.unread_count`, and `data.has_unread`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwCommentList {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Target file `fsid`.
    pub fsid: u64,
    /// Include total comment count (`need_total_count`).
    pub need_total_count: bool,
    /// Include unread comment count (`need_unread_count`).
    pub need_unread_count: bool,
    /// Pagination cursor (`passback`).
    pub passback: String,
    /// Sort column (`order_by`, default `"ctime"`).
    pub order_by: String,
    /// Descending sort flag (`desc`).
    pub desc: bool,
    /// Return only timecode-indexed comments (`only_indexed`).
    pub only_indexed: bool,
    /// Enable paginated response mode (`is_paginated`).
    pub is_paginated: bool,
    /// Optional extra share scene fields merged into the request JSON (e.g. `shorturl`).
    pub scene: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MucwCommentList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/comment/list";
    type Response = OstpCommentListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut map = serde_json::Map::new();
        map.insert("fsid".into(), serde_json::json!(self.fsid));
        map.insert(
            "need_total_count".into(),
            serde_json::json!(self.need_total_count),
        );
        map.insert(
            "need_unread_count".into(),
            serde_json::json!(self.need_unread_count),
        );
        map.insert("passback".into(), serde_json::json!(&self.passback));
        map.insert("order_by".into(), serde_json::json!(&self.order_by));
        map.insert("desc".into(), serde_json::json!(self.desc));
        map.insert("only_indexed".into(), serde_json::json!(self.only_indexed));
        map.insert("is_paginated".into(), serde_json::json!(self.is_paginated));
        for (k, v) in &self.scene {
            map.insert(k.clone(), v.clone());
        }
        Ok(RequestBody::Json(serde_json::Value::Object(map)))
    }
}

/// Copies files within or across OSTP shared spaces (`/mid_mucw/api/ostp/file/copy`).
///
/// Ref: `core.asar:renderer.js @ 6299955; 1199.js @ 15448`.
///
/// # Responses
///
/// - `0`: Success - returns `data.taskid` when async.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwFileCopy {
    /// Source shared space ID (`from_sharedSpaceId`).
    pub from_shared_space_id: String,
    /// Destination shared space ID (`sharedSpaceId`).
    pub shared_space_id: String,
    /// Source application ID (`from_app_id`).
    pub from_app_id: u64,
    /// Destination application ID (`app_id`).
    pub app_id: u64,
    /// Async execution mode (`async`).
    pub async_mode: u32,
    /// JSON-encoded array of copy items (`filelist`).
    pub filelist: String,
    /// Duplicate filename strategy (`ondup`, e.g. `"newcopy"`).
    pub ondup: String,
}

impl Endpoint for MucwFileCopy {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/copy";
    type Response = OstpFileOpResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("from_sharedSpaceId", &self.from_shared_space_id)
            .push("from_app_id", self.from_app_id)
            .push("app_id", self.app_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("async", self.async_mode)
            .push("filelist", &self.filelist)
            .push("ondup", &self.ondup);
        Ok(form.into_form())
    }
}

/// Copies personal Netdisk files into an OSTP shared space
/// (`/mid_mucw/api/ostp/file/copyNetdiskToSpace`).
///
/// Ref: `core.asar:renderer.js @ 6299153; 1199.js @ 16128`.
///
/// # Responses
///
/// - `0`: Success - returns async task metadata in `data`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwCopyNetdiskToSpace {
    /// Destination OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Application ID (`app_id`).
    pub app_id: u64,
    /// JSON-encoded file list (`file_list`).
    pub file_list: String,
    /// Duplicate filename strategy (`on_dup`, defaults to `"newcopy"`).
    pub on_dup: String,
}

impl Endpoint for MucwCopyNetdiskToSpace {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/copyNetdiskToSpace";
    type Response = OstpFileOpResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("app_id", self.app_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("file_list", &self.file_list)
            .push("on_dup", &self.on_dup);
        Ok(form.into_form())
    }
}

/// Deletes files inside an OSTP shared space (`/mid_mucw/api/ostp/file/delete`).
///
/// Ref: `core.asar:renderer.js @ 6298613; 1199.js @ 14513`.
///
/// # Responses
///
/// - `0`: Success - returns `data.taskid` when async.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwFileDelete {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Async execution mode (`async`).
    pub async_mode: u32,
    /// JSON-encoded list of file paths to delete (`filelist`).
    pub filelist: String,
}

impl Endpoint for MucwFileDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/delete";
    type Response = OstpFileOpResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("async", self.async_mode);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("filelist", &self.filelist);
        Ok(form.into_form())
    }
}

/// Computes total size of a folder inside an OSTP shared space
/// (`/mid_mucw/api/ostp/file/dirsize`).
///
/// Ref: `app.asar:node_modules/@baidu/enterprise-components/dist/lib/file-vxTtJsaf.js @ 2615`.
///
/// # Responses
///
/// - `0`: Success - returns folder size payload under `data`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwFileDirSize {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Remote directory path (`path`).
    pub path: RemotePath,
}

/// Response returned by [`MucwFileDirSize`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MucwFileDirSizeResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Folder size payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MucwFileDirSize {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/dirsize";
    type Response = MucwFileDirSizeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("path", &self.path);
        Ok(query.into_vec())
    }
}

/// Lists directory contents inside a multi-user collaboration space
/// (`/mid_mucw/api/ostp/file/list`).
///
/// Primary desktop callers (`1199.js:A`, `1423.js:d`, `3641.js:s`) use `POST` with a form body
/// containing `need_video_meta=1`; `@baidu/enterprise-components` (`Z0`) also issues `GET`.
///
/// Ref: `core.asar:renderer.js @ 6300075; 1199.js @ 13461`.
///
/// # Responses
///
/// - `0`: Success - returns entries inside `data`.
/// - `-6`: Session expired / login required.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwFileList {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Request video metadata (`need_video_meta`, client sends `1`).
    pub need_video_meta: bool,
    /// Additional form body fields forwarded by the caller (e.g. `path`, `page_index`, `page_size`, `order`, `desc`).
    pub params: BTreeMap<String, String>,
}

impl Endpoint for MucwFileList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/list";
    type Response = OstpFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.extend_map(&self.params)
            .push_bool("need_video_meta", self.need_video_meta);
        Ok(form.into_form())
    }
}

/// Creates a new directory inside a multi-user collaboration space
/// (`/mid_mucw/api/ostp/file/mkdir`).
///
/// Ref: `core.asar:renderer.js @ 6298822; 1199.js @ 14961`.
///
/// # Responses
///
/// - `0`: Success - directory created.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwFileMkdir {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Remote directory path to create (`path`).
    pub path: RemotePath,
    /// Duplicate directory handling strategy (`ondup`).
    pub ondup: String,
}

impl Endpoint for MucwFileMkdir {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/mkdir";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("ondup", &self.ondup).push("path", &self.path);
        Ok(form.into_form())
    }
}

/// Moves files within or across OSTP shared spaces (`/mid_mucw/api/ostp/file/move`).
///
/// Ref: `core.asar:renderer.js @ 6299829; 1199.js @ 17304`.
///
/// # Responses
///
/// - `0`: Success - returns `data.taskid` when async.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwFileMove {
    /// Source shared space ID (`from_sharedSpaceId`).
    pub from_shared_space_id: String,
    /// Destination shared space ID (`sharedSpaceId`).
    pub shared_space_id: String,
    /// Source application ID (`from_app_id`).
    pub from_app_id: u64,
    /// Destination application ID (`app_id`).
    pub app_id: u64,
    /// Async execution mode (`async`).
    pub async_mode: u32,
    /// JSON-encoded array of move items (`filelist`).
    pub filelist: String,
}

impl Endpoint for MucwFileMove {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/move";
    type Response = OstpFileOpResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("from_sharedSpaceId", &self.from_shared_space_id)
            .push("from_app_id", self.from_app_id)
            .push("app_id", self.app_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("async", self.async_mode)
            .push("filelist", &self.filelist);
        Ok(form.into_form())
    }
}

/// Clears the recycle bin of a multi-user collaboration space
/// (`/mid_mucw/api/ostp/file/recycle/clear`).
///
/// Ref: `core.asar:renderer.js @ 6300397; 1199.js @ 17735`.
///
/// # Responses
///
/// - `0`: Success - recycle bin cleared.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwRecycleClear {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Optional additional query parameters forwarded by the caller.
    pub extra_params: BTreeMap<String, String>,
}

impl Endpoint for MucwRecycleClear {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/recycle/clear";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .extend_map(&self.extra_params);
        Ok(query.into_vec())
    }
}

/// Permanently deletes specified items from a shared space recycle bin
/// (`/mid_mucw/api/ostp/file/recycle/delete`).
///
/// Ref: `core.asar:renderer.js @ 6300113; 1199.js @ 17055`.
///
/// # Responses
///
/// - `0`: Success - items deleted (may return `data.taskid` when async).
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwRecycleDelete {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// JSON-encoded array of file IDs (`fidlist`).
    pub fidlist: String,
    /// Async execution mode (`async`).
    pub async_mode: u32,
}

impl Endpoint for MucwRecycleDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/recycle/delete";
    type Response = OstpFileOpResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("app_id", AppId::OstpSharedSpace)
            .push("fidlist", &self.fidlist)
            .push("async", self.async_mode);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("sharedSpaceId", &self.shared_space_id)
            .push("fidlist", &self.fidlist)
            .push("async", self.async_mode);
        Ok(form.into_form())
    }
}

/// Lists items in a multi-user collaboration space recycle bin
/// (`/mid_mucw/api/ostp/file/recycle/list`).
///
/// Ref: `core.asar:renderer.js @ 6299993; 1199.js @ 16659`.
///
/// # Responses
///
/// - `0`: Success - returns deleted items under `data`.
/// - `-6`: Session expired / login required.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwRecycleList {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Additional query parameters forwarded by the caller (e.g. pagination/sorting).
    pub extra_params: BTreeMap<String, String>,
}

impl Endpoint for MucwRecycleList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/recycle/list";
    type Response = OstpFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .extend_map(&self.extra_params);
        Ok(query.into_vec())
    }
}

/// Restores specified items from a shared space recycle bin
/// (`/mid_mucw/api/ostp/file/recycle/restore`).
///
/// Ref: `core.asar:renderer.js @ 6299588; 1199.js @ 17579`.
///
/// # Responses
///
/// - `0`: Success - items restored (may return `data.taskid` when async).
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwRecycleRestore {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// JSON-encoded array of file IDs (`fidlist`).
    pub fidlist: String,
    /// Async execution mode (`async`).
    pub async_mode: u32,
}

impl Endpoint for MucwRecycleRestore {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/recycle/restore";
    type Response = OstpFileOpResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sharedSpaceId", &self.shared_space_id)
            .push("app_id", AppId::OstpSharedSpace)
            .push("fidlist", &self.fidlist)
            .push("async", self.async_mode);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("sharedSpaceId", &self.shared_space_id)
            .push("fidlist", &self.fidlist)
            .push("async", self.async_mode);
        Ok(form.into_form())
    }
}

/// Renames a file or folder inside a multi-user collaboration space
/// (`/mid_mucw/api/ostp/file/rename`).
///
/// Ref: `core.asar:renderer.js @ 6300693; 1199.js @ 14750`.
///
/// # Responses
///
/// - `0`: Success - item renamed.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwFileRename {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Duplicate name handling strategy (`ondup`).
    pub ondup: String,
    /// Async execution mode (`async`).
    pub async_mode: u32,
    /// Remote path of the item to rename (`path`).
    pub path: RemotePath,
    /// New base filename (`new_name`).
    pub new_name: String,
}

impl Endpoint for MucwFileRename {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/rename";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("ondup", &self.ondup)
            .push("async", self.async_mode)
            .push("path", &self.path)
            .push("new_name", &self.new_name);
        Ok(form.into_form())
    }
}

/// Polls status of an async task via the `/mid_mucw` gateway
/// (`/mid_mucw/api/ostp/file/taskQuery`).
///
/// Ref: `core.asar:renderer.js @ 6298901; 1199.js @ 15178; app.asar:file-vxTtJsaf.js @ 2615`.
///
/// # Responses
///
/// - `0`: Success - inspect `data.status` (`"success"`, `"failed"`, or running).
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwFileTaskQuery {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Async task identifier (`task_id`).
    pub task_id: String,
    /// Optional operation type discriminator (`operation_type`, client defaults to `0`).
    pub operation_type: Option<u32>,
}

impl Endpoint for MucwFileTaskQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/taskQuery";
    type Response = OstpFileTaskQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("task_id", &self.task_id)
            .push_opt("operation_type", self.operation_type);
        Ok(query.into_vec())
    }
}

/// Extracts/copies files from an archive inside a multi-user collaboration space
/// (`/mid_mucw/api/ostp/file/zipfilecopy`).
///
/// Uses `POST` with an `application/x-www-form-urlencoded` body (`8697.js:w`).
///
/// Ref: `core.asar:renderer.js @ 6298944; 8697.js @ 55529`.
///
/// # Responses
///
/// - `0`: Success - archive extraction task created/completed.
/// - `!= 0`: Other `errno`: extraction error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwZipFileCopy {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Form payload fields forwarded by the unzip helper (`data` in `8697.js:w`).
    pub data: BTreeMap<String, String>,
}

impl Endpoint for MucwZipFileCopy {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/zipfilecopy";
    type Response = OstpFileOpResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.extend_map(&self.data);
        Ok(form.into_form())
    }
}

/// Lists entries inside an archive stored in a multi-user collaboration space
/// (`/mid_mucw/api/ostp/file/zipfilelist`).
///
/// Uses `POST` with an `application/x-www-form-urlencoded` body (`8697.js:v`).
///
/// Ref: `core.asar:renderer.js @ 6300550; 8697.js @ 56326`.
///
/// # Responses
///
/// - `0`: Success - returns archive entries under `data`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwZipFileList {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Form payload fields forwarded by the unzip helper (`data` in `8697.js:v`).
    pub data: BTreeMap<String, String>,
}

impl Endpoint for MucwZipFileList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/zipfilelist";
    type Response = OstpFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.extend_map(&self.data);
        Ok(form.into_form())
    }
}

// ============================================================================
// Multi-user collaboration space membership & metadata (`/mid_mucw/ostp/*`)
// ============================================================================

/// Fetches invite link metadata for an OSTP shared space
/// (`/mid_mucw/ostp/sharedspace/member/getinvitelink`).
///
/// Ref: `core.asar:renderer.js @ 6296485; 2768.js @ 148632`.
///
/// # Responses
///
/// - `0`: Success - returns `data.inviteLink`, `data.link_type`, `data.expire_time`,
///   `data.rest_times`, and default expiration info.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwGetInviteLink {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Invite link type (`type`, client sends `0`).
    pub link_type: u32,
}

/// Payload inside `data` returned by [`MucwGetInviteLink`] and [`MucwUpdateInviteLink`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MucwInviteLinkData {
    /// Active invite link URL (`inviteLink`).
    #[serde(default, rename = "inviteLink")]
    pub invite_link: Option<String>,
    /// Invitee role / link type (`link_type`).
    #[serde(default)]
    pub link_type: Option<u32>,
    /// Link expiration Unix timestamp (`expire_time`).
    #[serde(default)]
    pub expire_time: Option<i64>,
    /// Remaining invite uses (`rest_times`).
    #[serde(default)]
    pub rest_times: Option<i64>,
    /// Additional invite link metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`MucwGetInviteLink`] and [`MucwUpdateInviteLink`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MucwInviteLinkResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Invite link metadata payload (`data`).
    #[serde(default)]
    pub data: Option<MucwInviteLinkData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MucwGetInviteLink {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/ostp/sharedspace/member/getinvitelink";
    type Response = MucwInviteLinkResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("biz_id", 1)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("type", self.link_type);
        Ok(query.into_vec())
    }
}

/// Fetches invite reward information for an OSTP shared space
/// (`/mid_mucw/ostp/sharedspace/member/getinvitereward`).
///
/// Ref: `core.asar:renderer.js @ 6297553, 7720187`.
///
/// # Responses
///
/// - `0`: Success - returns `data.reward_info`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwGetInviteReward {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
}

/// Payload inside `data` returned by [`MucwGetInviteReward`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MucwInviteRewardData {
    /// Invite reward details (`reward_info`).
    #[serde(default)]
    pub reward_info: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`MucwGetInviteReward`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MucwGetInviteRewardResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Returned reward payload (`data`).
    #[serde(default)]
    pub data: Option<MucwInviteRewardData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MucwGetInviteReward {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/ostp/sharedspace/member/getinvitereward";
    type Response = MucwGetInviteRewardResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("biz_id", 1);
        Ok(query.into_vec())
    }
}

/// Lists members of an OSTP shared space via the `/mid_mucw` gateway
/// (`/mid_mucw/ostp/sharedspace/member/list`).
///
/// Ref: `core.asar:renderer.js @ 6298662; 1746.js @ 133511, 150676`.
///
/// # Responses
///
/// - `0`: Success - returns `data.sharedSpaceUserInfo[]`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwMemberList {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Member status filter (`status`, `0` = active).
    pub status: u32,
    /// Optional sort field (`order_by`, e.g. `"svip"`).
    pub order_by: Option<String>,
    /// Optional descending sort flag (`desc`).
    pub desc: Option<bool>,
}

/// Payload inside `data` returned by [`MucwMemberList`] and [`OstpMemberList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpMemberListData {
    /// Space member records (`sharedSpaceUserInfo[]`: `uk`, `uname`/`passName`, `avatar`, `role`).
    #[serde(default, rename = "sharedSpaceUserInfo")]
    pub shared_space_user_info: Vec<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`MucwMemberList`] and [`OstpMemberList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpMemberListResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Member list payload (`data`).
    #[serde(default)]
    pub data: Option<OstpMemberListData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MucwMemberList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/ostp/sharedspace/member/list";
    type Response = OstpMemberListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("biz_id", 1)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("status", self.status)
            .push_opt("order_by", self.order_by.as_deref());
        if let Some(d) = self.desc {
            query.push_bool("desc", d);
        }
        Ok(query.into_vec())
    }
}

/// Updates or resets the invite link of an OSTP shared space
/// (`/mid_mucw/ostp/sharedspace/member/updateinvitelink`).
///
/// `renderer.js:wJ` passes the same fields in both query string and form body.
///
/// Ref: `core.asar:renderer.js @ 6297700; 2768.js @ 142793, 143911`.
///
/// # Responses
///
/// - `0`: Success - returns updated invite link metadata in `data`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwUpdateInviteLink {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Action code (`action`, e.g. reset vs activate).
    pub action: u32,
    /// Invitee role / link type (`link_type`).
    pub link_type: u32,
    /// Default link expiration in days (`default_expire_time`).
    pub default_expire_time: u32,
}

impl Endpoint for MucwUpdateInviteLink {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/ostp/sharedspace/member/updateinvitelink";
    type Response = MucwInviteLinkResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("biz_id", 1)
            .push("action", self.action)
            .push("link_type", self.link_type)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("default_expire_time", self.default_expire_time);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("biz_id", 1)
            .push("action", self.action)
            .push("link_type", self.link_type)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("default_expire_time", self.default_expire_time);
        Ok(form.into_form())
    }
}

/// Updates name, description, or avatar icon of an OSTP shared space
/// (`/mid_mucw/ostp/sharedspace/modify`).
///
/// Mirrors `renderer.js:Zo`: metadata parameters are sent in the query string while `icon_data`
/// is sent in the form body.
///
/// Ref: `core.asar:renderer.js @ 6296269; 5615.js @ 62584`.
///
/// # Responses
///
/// - `0`: Success - space metadata updated.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct MucwSharedSpaceModify {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Updated shared space display name (`sharedSpaceName`).
    pub shared_space_name: String,
    /// Updated description (`description`).
    pub description: String,
    /// Optional avatar/icon payload (`icon_data`) sent in the form body.
    pub icon_data: Option<String>,
}

impl Endpoint for MucwSharedSpaceModify {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/ostp/sharedspace/modify";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("biz_id", 1)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("sharedSpaceName", &self.shared_space_name)
            .push("description", &self.description);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_opt("icon_data", self.icon_data.as_deref());
        Ok(form.into_form())
    }
}

// ============================================================================
// Collaboration audit logs (`/mucwlog/*`)
// ============================================================================

/// Appends a file/space operation record to the collaboration audit log (`/mucwlog/add`).
///
/// Uses `POST` with a JSON body (`nodecodeURIComponent: true` in `1423.js:348216.T`).
///
/// Ref: `core.asar:renderer.js @ 6299070; 1423.js @ 16096`.
///
/// # Responses
///
/// - `0`: Success - audit log entry recorded.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwLogAdd {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: u64,
    /// Acting user 64-bit Baidu ID (`op_uk`).
    pub op_uk: u64,
    /// Target file ID (`fs_id`).
    pub fs_id: u64,
    /// Target remote file path (`path`).
    pub path: String,
    /// Operation type code (`op_type`).
    pub op_type: u32,
    /// Client event timestamp in Unix milliseconds (`op_time`).
    pub op_time: u64,
}

impl Endpoint for MucwLogAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mucwlog/add";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "op_uk": self.op_uk,
            "fs_id": self.fs_id,
            "path": self.path,
            "op_type": self.op_type,
            "op_time": self.op_time,
        })))
    }
}

/// Returns operation count statistics for a single file in an OSTP shared space
/// (`/mucwlog/fileopcount`).
///
/// Ref: `app.asar:node_modules/@baidu/enterprise-components/dist/lib/file-vxTtJsaf.js @ 2615`.
///
/// # Responses
///
/// - `0`: Success - returns counts under `data`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwLogFileOpCount {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Target file ID (`fs_id`).
    pub fs_id: u64,
}

/// Response returned by [`MucwLogFileOpCount`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MucwLogFileOpCountResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Operation counts payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MucwLogFileOpCount {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mucwlog/fileopcount";
    type Response = MucwLogFileOpCountResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("fs_id", self.fs_id);
        Ok(query.into_vec())
    }
}

/// Lists collaboration audit log entries for an OSTP shared space (`/mucwlog/list`).
///
/// The primary `core.asar` caller (`renderer.js:fr`, `5911.js`) sends `POST` with query params
/// and form body (`target_uks`, `op_types`). The `@baidu/enterprise-components` SDK also queries
/// this path with `GET` for per-file history.
///
/// Ref: `core.asar:renderer.js @ 6297377, 6300733; 5911.js @ 661315`.
///
/// # Responses
///
/// - `0`: Success - returns `data.list[]` and `data.has_more`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct MucwLogList {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Range start timestamp in Unix milliseconds (`start_time`).
    pub start_time: u64,
    /// Range end timestamp in Unix milliseconds (`end_time`).
    pub end_time: u64,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Items per page (`nums`, client uses `100` or `200`).
    pub nums: u32,
    /// Optional target user IDs filter (`target_uks`, JSON array in form body).
    pub target_uks: Vec<u64>,
    /// Operation type filter codes (`op_types`, JSON array in form body).
    pub op_types: Vec<u32>,
    /// Optional file ID filter (`fs_id`).
    pub fs_id: Option<u64>,
}

/// Payload inside `data` returned by [`MucwLogList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MucwLogListData {
    /// Audit log entry objects (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Whether additional pages exist (`has_more`).
    #[serde(default)]
    pub has_more: bool,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`MucwLogList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MucwLogListResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Audit log list payload (`data`).
    #[serde(default)]
    pub data: Option<MucwLogListData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MucwLogList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mucwlog/list";
    type Response = MucwLogListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("start_time", self.start_time)
            .push("end_time", self.end_time)
            .push("page", self.page)
            .push("nums", self.nums)
            .push_opt("fs_id", self.fs_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("target_uks", &self.target_uks)?
            .push_json("op_types", &self.op_types)?;
        Ok(form.into_form())
    }
}

// ============================================================================
// Direct shared space APIs (`/ostp/sharedspace/*`)
// ============================================================================

/// Creates a new OSTP multi-user shared space (`/ostp/sharedspace/add`).
///
/// Mirrors `renderer.js:N$`: metadata fields are sent in query params with `biz_id=1`, while
/// `icon_data` is sent in the form body.
///
/// Ref: `core.asar:renderer.js @ 6295465; 2842.js @ 3014469; 5615.js @ 62584`.
///
/// # Responses
///
/// - `0`: Success - returns `data.sharedSpaceId`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` or `errmsg` if present).
#[derive(Debug, Clone)]
pub struct OstpSharedSpaceAdd {
    /// New shared space display name (`sharedSpaceName`).
    pub shared_space_name: String,
    /// Optional space description (`description`).
    pub description: Option<String>,
    /// Optional creation request source (`req_source`).
    pub req_source: Option<u32>,
    /// Optional avatar color (`icon_color`).
    pub icon_color: Option<String>,
    /// Optional avatar/icon payload (`icon_data`) sent in the form body.
    pub icon_data: Option<String>,
}

/// Payload inside `data` returned by [`OstpSharedSpaceAdd`] and [`OstpEarliestSharedSpaceInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpSharedSpaceIdData {
    /// Shared space ID (`sharedSpaceId`).
    #[serde(default, rename = "sharedSpaceId")]
    pub shared_space_id: Option<serde_json::Value>,
    /// Additional shared space fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpSharedSpaceAdd`] and [`OstpEarliestSharedSpaceInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpSharedSpaceIdResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Fallback error message (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Returned shared space payload (`data`).
    #[serde(default)]
    pub data: Option<OstpSharedSpaceIdData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpSharedSpaceAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/add";
    type Response = OstpSharedSpaceIdResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("biz_id", 1)
            .push("sharedSpaceName", &self.shared_space_name)
            .push_opt("description", self.description.as_deref())
            .push_opt("req_source", self.req_source)
            .push_opt("icon_color", self.icon_color.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_opt("icon_data", self.icon_data.as_deref());
        Ok(form.into_form())
    }
}

/// Fetches temporary Baidu BOS STS upload credentials for OSTP projects
/// (`/ostp/sharedspace/bos/stsauth`).
///
/// Ref: `core.asar:1199.js @ 20279; 8846.js @ 635333`.
///
/// # Responses
///
/// - `0`: Success - returns `bos_token_info[]` (or top-level `bucket_name`, `bos_host`, `sts_ak`,
///   `sts_sk`, `token`, `expired_time`).
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpBosStsAuth {
    /// Target BOS bucket name (`bucket_name`, e.g. `"ostp-project"`).
    pub bucket_name: String,
}

/// Response returned by [`OstpBosStsAuth`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpBosStsAuthResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// List of temporary STS credential records (`bos_token_info[]`).
    #[serde(default)]
    pub bos_token_info: Vec<serde_json::Value>,
    /// Nested payload wrapper (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional BOS credential metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpBosStsAuth {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/bos/stsauth";
    type Response = OstpBosStsAuthResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("bucket_name", &self.bucket_name);
        Ok(query.into_vec())
    }
}

/// Resolves files associated with a shared space invite code (`/ostp/sharedspace/getspacefile`).
///
/// Ref: `core.asar:renderer.js @ 6299789; 6931.js @ 319094`.
///
/// # Responses
///
/// - `0`: Success - returns file details under `data`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpGetSpaceFile {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Team share invite code (`code`).
    pub code: String,
}

/// Response returned by [`OstpGetSpaceFile`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpGetSpaceFileResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Returned shared space file details (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpGetSpaceFile {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/getspacefile";
    type Response = OstpGetSpaceFileResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("code", &self.code);
        Ok(query.into_vec())
    }
}

/// Fetches the user's earliest joined OSTP shared space
/// (`/ostp/sharedspace/member/earliestsharedspaceinfo`).
///
/// Ref: `core.asar:renderer.js @ 6295656; 7799.js @ 123827`.
///
/// # Responses
///
/// - `0`: Success - returns `data.sharedSpaceId` (`0` if user has not joined any space).
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpEarliestSharedSpaceInfo {
    /// Filter to spaces already joined (`has_joined`, client sends `true`).
    pub has_joined: bool,
}

impl Endpoint for OstpEarliestSharedSpaceInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/member/earliestsharedspaceinfo";
    type Response = OstpSharedSpaceIdResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("biz_id", 1).push("has_joined", self.has_joined);
        Ok(query.into_vec())
    }
}

/// Fetches the user's collaboration space category (`/ostp/sharedspace/member/getcategory`).
///
/// Ref: `core.asar:renderer.js @ 6295147; 5911.js @ 680102`.
///
/// # Responses
///
/// - `0`: Success - returns `data.category`.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone, Default)]
pub struct OstpMemberGetCategory;

/// Payload inside `data` returned by [`OstpMemberGetCategory`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpMemberCategoryData {
    /// User/space category tag (`category`, e.g. `"other"`).
    #[serde(default)]
    pub category: Option<String>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpMemberGetCategory`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpMemberGetCategoryResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Returned category payload (`data`).
    #[serde(default)]
    pub data: Option<OstpMemberCategoryData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpMemberGetCategory {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/member/getcategory";
    type Response = OstpMemberGetCategoryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }
}

/// Lists active members of an OSTP shared space (`/ostp/sharedspace/member/list`).
///
/// The `@baidu/enterprise-components` SDK prepends `/mid_mucw` when `Mz` is false (`vh`).
///
/// Ref: `app.asar:node_modules/@baidu/enterprise-components/dist/web-component/webComponent-C_XsLJCh.js @ 1358741`.
///
/// # Responses
///
/// - `0`: Success - returns `data.sharedSpaceUserInfo[]`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpMemberList {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Member status filter (`status`, `0` = active members).
    pub status: u32,
}

impl Endpoint for OstpMemberList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/member/list";
    type Response = OstpMemberListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("status", self.status)
            .push("biz_id", 1);
        Ok(query.into_vec())
    }
}

/// Fetches metadata for a single OSTP shared space
/// (`/ostp/sharedspace/member/onesharedspaceinfo`).
///
/// Ref: `core.asar:renderer.js @ 6295953; 252.js @ 357074`.
///
/// # Responses
///
/// - `0`: Success - returns `data.sharedSpaceInfo` (including `role`).
/// - `-6`: Session expired / login required.
/// - `!= 0`: Other `errno`: server error.
#[derive(Debug, Clone)]
pub struct OstpOneSharedSpaceInfo {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
}

/// Payload inside `data` returned by [`OstpOneSharedSpaceInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpOneSharedSpaceInfoData {
    /// Shared space metadata object (`sharedSpaceInfo`).
    #[serde(default, rename = "sharedSpaceInfo")]
    pub shared_space_info: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpOneSharedSpaceInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpOneSharedSpaceInfoResponse {
    /// API status code (`0` = success; `-6` = session expired).
    #[serde(default)]
    pub errno: i64,
    /// Returned space info payload (`data`).
    #[serde(default)]
    pub data: Option<OstpOneSharedSpaceInfoData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpOneSharedSpaceInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/member/onesharedspaceinfo";
    type Response = OstpOneSharedSpaceInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }
}

/// Quits a shared space or removes members from it (`/ostp/sharedspace/member/quit`).
///
/// Ref: `core.asar:renderer.js @ 6297875; 4753.js @ 99602`.
///
/// # Responses
///
/// - `0`: Success - member quit or removed.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpMemberQuit {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Operation mode (`optype`: `0` = self quit, `1` = remove member).
    pub optype: u32,
    /// Target user IDs (`uks`, serialized as JSON array).
    pub uks: Vec<u64>,
}

impl Endpoint for OstpMemberQuit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/member/quit";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("biz_id", 1)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("optype", self.optype)
            .push_json("uks", &self.uks)?;
        Ok(form.into_form())
    }
}

/// Updates a member's display nickname inside an OSTP shared space
/// (`/ostp/sharedspace/member/update`).
///
/// Ref: `core.asar:renderer.js @ 6298535; 1746.js @ 133679; 4753.js @ 100761`.
///
/// # Responses
///
/// - `0`: Success - member nickname updated.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpMemberUpdate {
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Target member's 64-bit Baidu ID (`member_uk`).
    pub member_uk: u64,
    /// Updated display name (`user_name`).
    pub user_name: String,
}

impl Endpoint for OstpMemberUpdate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/member/update";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::OstpSharedSpace)
            .push("biz_id", 1)
            .push("sharedSpaceId", &self.shared_space_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("biz_id", 1)
            .push("member_uk", self.member_uk)
            .push("user_name", &self.user_name);
        Ok(form.into_form())
    }
}

/// Shares personal files into a newly created or existing team shared space
/// (`/ostp/sharedspace/teamshare`).
///
/// Ref: `core.asar:renderer.js @ 6299695; 6931.js @ 328064`.
///
/// # Responses
///
/// - `0`: Success - returns `data.invite_link`, `data.taskid`, and `data.sharedSpaceId`.
/// - `!= 0`: Other `errno`: server error (see `show_msg` if present).
#[derive(Debug, Clone)]
pub struct OstpTeamShare {
    /// Source file paths (`path_list`, serialized as JSON array).
    pub path_list: Vec<String>,
    /// Member type code (`member_type`, client sends `0`).
    pub member_type: u32,
    /// Share expiration in days (`expire_time`).
    pub expire_time: u32,
    /// Destination path inside the team space (`to_path`).
    pub to_path: RemotePath,
    /// Share channel code (`schannel`, client sends `4`).
    pub schannel: u32,
    /// Optional existing target space ID (`sharedSpaceId`).
    pub shared_space_id: Option<String>,
}

/// Payload inside `data` returned by [`OstpTeamShare`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpTeamShareData {
    /// Generated team invite link URL (`invite_link`).
    #[serde(default)]
    pub invite_link: Option<String>,
    /// Async copy task ID (`taskid`).
    #[serde(default)]
    pub taskid: Option<serde_json::Value>,
    /// Created or target space ID (`sharedSpaceId`).
    #[serde(default, rename = "sharedSpaceId")]
    pub shared_space_id: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpTeamShare`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpTeamShareResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Server-side display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Team share result payload (`data`).
    #[serde(default)]
    pub data: Option<OstpTeamShareData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpTeamShare {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ostp/sharedspace/teamshare";
    type Response = OstpTeamShareResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", AppId::OstpSharedSpace);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("path_list", &self.path_list)?
            .push("member_type", self.member_type)
            .push("expire_time", self.expire_time)
            .push("to_path", &self.to_path)
            .push("schannel", self.schannel)
            .push_opt("sharedSpaceId", self.shared_space_id.as_deref());
        Ok(form.into_form())
    }
}
