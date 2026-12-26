//! Recycle bin endpoints (`/api/recycle/*`).

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{
    AppId, AsyncMode, RemotePath, deserialize_i64_or_string, deserialize_opt_u64_or_string,
    deserialize_vec_or_null,
};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Paginated list of deleted items returned by [`RecycleList`] and [`RecycleSearch`].
///
/// Variant envelopes differ by backend: the coSpace list endpoint
/// (`/mid_mucw/api/ostp/file/recycle/list`) nests `list`, `remaindays`, and `has_more` inside
/// `data`, whereas the enterprise search endpoint (`/mid_enterprise_v2/api/recycle/search`)
/// returns `list`, `truncated`, and `can_complete_delete` at the top level.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecycleListResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Deleted file and directory metadata entries (common: `fs_id`, `path`, `server_filename`, `size`, `isdir`, `server_mtime`, `owner_name`, `oper_name`; coSpace list uses `lefttime`, `can_restore`, `can_delete`; enterprise search uses `leftTime`, `delete_type`, `hit_terms`, `display_path`, `origin_dir_exists`, `table_type`, `permit_code`, `permit_op_list`, `permit_source`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub list: Vec<serde_json::Value>,
    /// Additional pagination or server metadata fields (e.g. `data` wrapper in coSpace list, or `truncated` and `can_complete_delete` in enterprise search).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Asynchronous task response returned by [`RecycleRestore`], [`RecycleDelete`], and [`RecycleClear`].
///
/// CoSpace mutation endpoints return the task identifier at `data.taskid`, which can be polled
/// via `/mid_mucw/api/ostp/file/taskQuery` (`operation_type=0`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecycleTaskResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Asynchronous task identifier when returned at the top level (coSpace endpoints nest it at `data.taskid`).
    #[serde(
        default,
        alias = "task_id",
        deserialize_with = "deserialize_opt_u64_or_string"
    )]
    pub taskid: Option<u64>,
    /// Additional server status fields (e.g. `data` wrapper containing `taskid`, or `show_msg` error text on non-zero `errno`).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists deleted items in the recycle bin.
///
/// The coSpace endpoint (`/mid_mucw/api/ostp/file/recycle/list`) uses `GET` with `sharedSpaceId`,
/// `app_id`, `page`, and `num`, returning `list`, `remaindays`, and `has_more` inside `data`
/// (item expiration uses lowercase `lefttime`, in days).
///
/// Ref: `core.asar @ 94675817`.
///
/// # Responses
/// - `0`: Success (`data.list`, `data.remaindays`, `data.has_more`).
/// - `-6`: Authentication failed / session expired.
///
/// # Example
/// ```ignore
/// let bin = client.execute(&recycle::RecycleList { dir: RemotePath::root(), page: 1, num: 100 }).await?;
/// ```
///
/// # See also
/// - [`RecycleRestore`]
/// - [`RecycleDelete`]
#[derive(Debug, Clone)]
pub struct RecycleList {
    /// Directory filter (`/`).
    pub dir: RemotePath,
    /// 1-based page.
    pub page: u32,
    /// Items per page.
    pub num: u32,
}

impl Endpoint for RecycleList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/recycle/list";
    type Response = RecycleListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("dir", &self.dir)
            .push("page", self.page)
            .push("num", self.num);
        Ok(query.into_vec())
    }
}

/// Searches deleted files in Enterprise Netdisk recycle bin by keyword.
///
/// Personal Netdisk does not expose a server-side recycle search endpoint (`/api/recycle/search`
/// returns HTTP 404); only Enterprise Netdisk provides
/// `POST /mid_enterprise_v2/api/recycle/search`. It sends `{ key, table_type, cid }` (no
/// `page`/`num`), caps `key` at 255 UTF-8 bytes, and supports `table_type` values `0` (self),
/// `1` (group), `2` (all members), and `3` (default). It returns top-level `list`, `truncated`,
/// and `can_complete_delete`; item expiration uses camelCase `leftTime` (in days).
///
/// Ref: `core.asar @ 96831028`.
///
/// # Responses
/// - `0`: Success (`list`, `truncated`, `can_complete_delete`).
/// - `-1`: Service error.
/// - `-6`: Authentication failed / session expired.
/// - `-9`: No permission to view this recycle bin scope.
/// - `2`: Invalid search condition.
/// - `31034`: Rate limited.
///
/// # Example
/// ```ignore
/// let hits = client.execute(&recycle::RecycleSearch {
///     keyword: "report".into(),
///     table_type: 3,
///     cid: Some(cid),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct RecycleSearch {
    /// UTF-8 keyword to match deleted filenames (max 255 UTF-8 bytes).
    pub keyword: String,
    /// Scope filter (`0`=self, `1`=group, `2`=all members, `3`=default).
    pub table_type: u8,
    /// Optional enterprise organization ID (`cid`).
    pub cid: Option<String>,
}

impl Endpoint for RecycleSearch {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/recycle/search";
    type Response = RecycleListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push_opt("cid", self.cid.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("key", &self.keyword)
            .push("table_type", self.table_type)
            .push_opt("cid", self.cid.as_deref());
        Ok(form.into_form())
    }
}

/// Restores deleted files from the recycle bin by `fs_id`.
///
/// Enterprise (`/mid_enterprise_v2/api/recycle/restore`) uses `POST` with `fidlist`, `async=1`,
/// and `bdstoken`. CoSpace (`/mid_mucw/api/ostp/file/recycle/restore`) uses `POST` with
/// `sharedSpaceId`, `app_id`, `fidlist`, and `async=2`, and may return `data.taskid` for polling
/// `/mid_mucw/api/ostp/file/taskQuery` (`operation_type=0`).
///
/// Ref: `core.asar @ 96833515`.
///
/// # Responses
/// - `0`: Success (coSpace may return `data.taskid` for async polling).
/// - `31112`: Shared space quota exceeded.
///
/// # Example
/// ```ignore
/// client.execute(&recycle::RecycleRestore { fidlist: vec![fs_id], async_mode: AsyncMode::Adaptive }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct RecycleRestore {
    /// JSON array of deleted `fs_id`s from [`RecycleList`] to restore.
    pub fidlist: Vec<u64>,
    /// Execution mode (`1` = adaptive/async).
    pub async_mode: AsyncMode,
}

impl Endpoint for RecycleRestore {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/recycle/restore";
    type Response = RecycleTaskResponse;

    fn include_bdstoken(&self) -> bool {
        true
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fidlist", &self.fidlist)?
            .push("async", self.async_mode);
        Ok(form.into_form())
    }
}

/// Permanently deletes selected items from the recycle bin.
///
/// Enterprise (`/mid_enterprise_v2/api/recycle/delete`) uses `POST` with `fidlist`, `async=1`,
/// and `bdstoken`. CoSpace (`/mid_mucw/api/ostp/file/recycle/delete`) uses `POST` with
/// `sharedSpaceId`, `app_id`, `fidlist`, and `async=2`, and may return `data.taskid` for polling
/// `/mid_mucw/api/ostp/file/taskQuery` (`operation_type=0`).
///
/// Ref: `core.asar @ 96832706`.
///
/// # Responses
/// - `0`: Success (coSpace may return `data.taskid` for async polling).
///
/// # Example
/// ```ignore
/// client.execute(&recycle::RecycleDelete { fidlist: vec![fs_id], async_mode: AsyncMode::Adaptive }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct RecycleDelete {
    /// JSON array of `fs_id`s from [`RecycleList`] to erase permanently.
    pub fidlist: Vec<u64>,
    /// Execution mode (`1` = adaptive/async).
    pub async_mode: AsyncMode,
}

impl Endpoint for RecycleDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/recycle/delete";
    type Response = RecycleTaskResponse;

    fn include_bdstoken(&self) -> bool {
        true
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fidlist", &self.fidlist)?
            .push("async", self.async_mode);
        Ok(form.into_form())
    }
}

/// Empties the entire recycle bin asynchronously.
///
/// The coSpace endpoint (`/mid_mucw/api/ostp/file/recycle/clear`) uses `GET` with `sharedSpaceId`,
/// `app_id`, and `async=2`, and may return `data.taskid` for polling
/// `/mid_mucw/api/ostp/file/taskQuery` (`operation_type=0`).
///
/// Ref: `core.asar @ 94676221`.
///
/// # Responses
/// - `0`: Success (may return `data.taskid` for async polling).
///
/// # Example
/// ```ignore
/// client.execute(&recycle::RecycleClear).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct RecycleClear;

impl Endpoint for RecycleClear {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/recycle/clear";
    type Response = RecycleTaskResponse;

    fn include_bdstoken(&self) -> bool {
        true
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("async", 1);
        Ok(query.into_vec())
    }
}
