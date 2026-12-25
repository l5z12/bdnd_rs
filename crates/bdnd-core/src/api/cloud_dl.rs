//! Offline download (`cloud_dl`) endpoints on `/rest/2.0/services/cloud_dl`.

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{
    AppId, RemotePath, deserialize_opt_i64_or_string, deserialize_opt_u8_or_string,
    deserialize_opt_u64_or_string, deserialize_value_map_or_empty_seq_or_null,
    deserialize_vec_or_null,
};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

/// Response returned by [`CloudDlAddTask`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CloudDlAddTaskResponse {
    /// Newly created offline download task identifier.
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub task_id: Option<u64>,
    /// Rapid-download flag (`0` requires polling [`CloudDlQueryTask`]; non-zero indicates immediate completion).
    #[serde(default, deserialize_with = "deserialize_opt_u8_or_string")]
    pub rapid_download: Option<u8>,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional response fields (e.g. `error_code`, `error_msg`, `show_msg`, `save_path`).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`CloudDlListTask`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CloudDlListTaskResponse {
    /// Array of offline download task descriptors matching the query.
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub task_info: Vec<serde_json::Value>,
    /// Total number of matching tasks across all pages.
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub total: Option<u64>,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional status or error fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`CloudDlQueryTask`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CloudDlQueryTaskResponse {
    /// Map keyed by decimal `task_id` string containing task details (`status`, `finished_size`, `file_size`, `left_time`, `save_path`, `task_name`, `source_url`, `create_time`, `file_list`).
    #[serde(
        default,
        deserialize_with = "deserialize_value_map_or_empty_seq_or_null"
    )]
    pub task_info: BTreeMap<String, serde_json::Value>,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional status or error fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`CloudDlManageTask`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CloudDlManageTaskResponse {
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Optional error code when the operation fails (aliased from `errno`).
    #[serde(
        default,
        alias = "errno",
        deserialize_with = "deserialize_opt_i64_or_string"
    )]
    pub error_code: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Submits a magnet/HTTP/FTP/ed2k URL for server-side offline download.
///
/// When `rapid_download == 0`, async polling via [`CloudDlQueryTask`] is required;
/// any non-zero value indicates immediate completion.
///
/// Ref: `core.asar @ 78734905`.
///
/// # Responses
/// - `0`: HTTP `200` / `errno: 0`: task accepted — returns numeric `task_id` and `rapid_download` flag.
/// - `36000`: Network busy / internal server error.
/// - `36001`: Parameter error.
/// - `36002`: Invalid or empty `app_id`.
/// - `36003`: Invalid session / refresh or re-login required.
/// - `36004`: Permission denied / re-login required.
/// - `36005`: User not logged in.
/// - `36006`: Account not activated.
/// - `36007`: User not authorized.
/// - `36008`: User does not exist.
/// - `36009`: Insufficient Netdisk storage space.
/// - `36010`: File does not exist.
/// - `36012`: Operation timed out; retry.
/// - `36013`: Too many concurrent downloads.
/// - `36014`: Save path already in use; choose another path.
/// - `36018`: Failed to parse torrent file / corrupted torrent.
/// - `36020`: Task source URL does not exist or link expired.
/// - `36021`: Concurrent active task limit reached (standard limit: `1`).
/// - `36022`: Too many concurrent downloads.
/// - `36023`: Monthly offline download limit reached (standard limit: `5`).
/// - `36024`: Monthly download quota exceeded.
/// - `36025`: Share link expired.
/// - `36026`: Invalid link format.
/// - `36027`: Invalid link format.
/// - `36028`: Torrent metadata temporarily unavailable.
/// - `36031`: Daily download limit reached.
/// - `36032`: Offline file blocked for violating content.
/// - `36039`: Length limit exceeded / parse failure.
/// - `36040`: Insufficient offline download count.
/// - `-19`: Captcha required.
///
/// # Example
/// ```ignore
/// let task = client.execute(&cloud_dl::CloudDlAddTask {
///     source_url,
///     save_path,
///     selected_idx: None,
///     file_sha1: None,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct CloudDlAddTask {
    /// Source URL or magnet link.
    pub source_url: String,
    /// Target directory in Netdisk.
    pub save_path: RemotePath,
    /// Optional comma-separated file indices for torrent/magnet tasks.
    pub selected_idx: Option<String>,
    /// Optional torrent `info_hash` / SHA-1.
    pub file_sha1: Option<String>,
}

impl Endpoint for CloudDlAddTask {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/services/cloud_dl";
    type Response = CloudDlAddTaskResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "add_task")
            .push("app_id", AppId::Personal);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("source_url", &self.source_url)
            .push("save_path", &self.save_path)
            .push_opt("selected_idx", self.selected_idx.as_deref())
            .push_opt("file_sha1", self.file_sha1.as_deref());
        Ok(form.into_form())
    }
}

/// Offline download task status filter (`status`) for [`CloudDlListTask`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum CloudDlTaskStatus {
    /// Completed offline download tasks (`0`).
    Finished = 0,
    /// Currently active/downloading tasks (`1`).
    Downloading = 1,
    /// All tasks regardless of status (`255`).
    #[default]
    All = 255,
}

impl CloudDlTaskStatus {
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

impl fmt::Display for CloudDlTaskStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u32())
    }
}

/// Detail level (`op_type`) for [`CloudDlQueryTask`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum CloudDlQueryOpType {
    /// Basic task progress fields only (`0`).
    Brief = 0,
    /// Full task metadata including file list and status details (`1`).
    #[default]
    Full = 1,
}

impl CloudDlQueryOpType {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl fmt::Display for CloudDlQueryOpType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u8())
    }
}

/// Lists offline download tasks with optional status filtering.
///
/// Ref: `core.asar @ 78734905`.
///
/// # Responses
/// - `0`: HTTP `200` / `errno: 0`: returns `task_info` array and `total` count.
/// - `36000`: Network busy / internal server error.
/// - `36001`: Parameter error.
/// - `36002`: Invalid or empty `app_id`.
/// - `36003–36008`: Authentication or account errors.
/// - `36012`: Operation timed out; retry.
///
/// # Example
/// ```ignore
/// let tasks = client.execute(&cloud_dl::CloudDlListTask {
///     start: 0,
///     limit: 20,
///     status: Some(cloud_dl::CloudDlTaskStatus::All),
///     need_task_info: true,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct CloudDlListTask {
    /// 0-based offset.
    pub start: u32,
    /// Max tasks per page.
    pub limit: u32,
    /// Optional status filter.
    pub status: Option<CloudDlTaskStatus>,
    /// Include full `task_info` details.
    pub need_task_info: bool,
}

impl Endpoint for CloudDlListTask {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/services/cloud_dl";
    type Response = CloudDlListTaskResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "list_task")
            .push("app_id", AppId::Personal)
            .push("start", self.start)
            .push("limit", self.limit)
            .push_bool("need_task_info", self.need_task_info)
            .push_opt("status", self.status);
        Ok(query.into_vec())
    }
}

/// Queries progress and status for a comma-separated list of offline download `task_ids`.
///
/// # Task Status Codes
/// - `"0"`: Completed
/// - `"1"`: Searching for resources / downloading
/// - `"2"`: System busy
/// - `"3"`: Resource not found
/// - `"4"`: Task timed out
/// - `"5"`: Download failed
/// - `"6"`: Insufficient space
/// - `"7"`: Canceled
/// - `"8"`: Already exists
/// - `"9"`: Deleted
/// - `"10"`: Partially succeeded
///
/// Ref: `core.asar @ 78734905`.
///
/// # Responses
/// - `0`: HTTP `200` / `errno: 0`: returns `task_info` map keyed by decimal `task_id` string with string `status` values `"0"`–`"10"`.
/// - `36000`: Network busy / internal server error.
/// - `36001`: Parameter error.
/// - `36002`: Invalid or empty `app_id`.
/// - `36003–36008`: Authentication or account errors.
/// - `36012`: Operation timed out; retry.
/// - `36016`: Task deleted.
///
/// # Example
/// ```ignore
/// let st = client.execute(&cloud_dl::CloudDlQueryTask {
///     task_ids: vec![101, 102],
///     op_type: cloud_dl::CloudDlQueryOpType::Full,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct CloudDlQueryTask {
    /// Comma-separated task IDs.
    pub task_ids: Vec<u64>,
    /// Operation detail level.
    pub op_type: CloudDlQueryOpType,
}

impl Endpoint for CloudDlQueryTask {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/services/cloud_dl";
    type Response = CloudDlQueryTaskResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "query_task")
            .push("app_id", AppId::Personal)
            .push_csv("task_ids", &self.task_ids)
            .push("op_type", self.op_type);
        Ok(query.into_vec())
    }
}

/// Action variant for canceling, deleting, or clearing offline download tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudDlManageAction {
    /// Cancel an active offline download task (`method=cancel_task`).
    CancelTask,
    /// Delete a finished or canceled offline download task (`method=delete_task`).
    DeleteTask,
    /// Clear all completed/failed offline download tasks (`method=clear_task`).
    ClearTask,
}

impl CloudDlManageAction {
    pub const fn as_method(self) -> &'static str {
        match self {
            Self::CancelTask => "cancel_task",
            Self::DeleteTask => "delete_task",
            Self::ClearTask => "clear_task",
        }
    }
}

impl fmt::Display for CloudDlManageAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_method())
    }
}

/// Cancels, deletes, or clears offline download tasks (`cancel_task` | `delete_task` | `clear_task`).
///
/// Ref: `core.asar @ 78734905`.
///
/// # Responses
/// - `0`: HTTP `200` / `errno: 0`: operation accepted.
/// - `36000`: Network busy / internal server error.
/// - `36001`: Parameter error.
/// - `36002`: Invalid or empty `app_id`.
/// - `36003–36008`: Authentication or account errors.
/// - `36012`: Operation timed out; retry.
/// - `36016`: Task already deleted.
/// - `36017`: Cancel failed — task already completed.
/// - `36019`: Cancel failed — task currently processing.
///
/// # Example
/// ```ignore
/// client.execute(&cloud_dl::CloudDlManageTask {
///     action: cloud_dl::CloudDlManageAction::CancelTask,
///     task_id: Some(101),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct CloudDlManageTask {
    /// Action method: `cancel_task` | `delete_task` | `clear_task`.
    pub action: CloudDlManageAction,
    /// Target `task_id` (omit for `clear_task`).
    pub task_id: Option<u64>,
}

impl Endpoint for CloudDlManageTask {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/services/cloud_dl";
    type Response = CloudDlManageTaskResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", self.action)
            .push("app_id", AppId::Personal);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_opt("task_id", self.task_id);
        Ok(form.into_form())
    }
}

/// Queries global/rapid BitTorrent offline-download progress by info-hash (`btih`).
///
/// Sends `btih` in the URL query string and `select_idx` in the POST form body.
///
/// Ref: `browserengine.dll @ 0x180e65470, 0x180e655d0, 0x180e65de0`.
///
/// # Responses
/// - `0`: HTTP `200` / `errno: 0`: success; returns nested `data.st` status code.
/// - `!= 0`: Server error (`data` may be absent).
#[derive(Debug, Clone)]
pub struct CloudDlGprogress {
    /// Subsystem application ID (`250528` personal).
    pub app_id: AppId,
    /// 40-char hex BitTorrent info-hash (`btih`, sent in query).
    pub btih: String,
    /// Comma-separated torrent file indices (`select_idx`, sent in POST form body).
    pub select_idx: String,
}

/// Nested `data` payload returned by [`CloudDlGprogress`] when `errno == 0`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CloudDlGprogressData {
    /// Offline-download detection status code.
    #[serde(default)]
    pub st: Option<i64>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`CloudDlGprogress`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CloudDlGprogressResponse {
    /// Server JSON status code (`0` indicates success; aliased from `error_code`).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Nested progress payload returned when `errno == 0`.
    #[serde(default)]
    pub data: Option<CloudDlGprogressData>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CloudDlGprogress {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/services/cloud_dl";
    type Response = CloudDlGprogressResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "gprogress")
            .push("app_id", self.app_id)
            .push("btih", &self.btih);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("select_idx", &self.select_idx);
        Ok(form.into_form())
    }
}
