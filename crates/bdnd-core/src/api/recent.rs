//! Recent-activity history (`/recent/*`) and duplicate/junk file cleaner (`/api/garbage*`) APIs.

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{GenericPanResponse, HexMd5Lower, RemotePath};
use http::Method;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

// === Recent Activity (`/recent/*`) ===

/// Fetches detailed recent-activity entries for a list of `op_id` strings (`/recent/list`).
///
/// Ref: `browserengine.dll @ 0x180b0d3e0, 0x180b0dce0`.
///
/// # Responses
///
/// - `0`: Success — returns `displaycount`, `detailcount`, `hasmore`, and `list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct RecentList {
    /// JSON array of operation ID strings (`id_list`).
    pub id_list: Vec<String>,
    /// Include full file metadata (`need_detail=1`).
    pub need_detail: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecentListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Number of visible recent entries.
    #[serde(default)]
    pub displaycount: Option<u64>,
    /// Number of entries returned with full metadata.
    #[serde(default)]
    pub detailcount: Option<u64>,
    /// Whether additional pages remain.
    #[serde(default)]
    pub hasmore: Option<serde_json::Value>,
    /// Recent file activity records.
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RecentList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/recent/list";
    type Response = RecentListResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("id_list", &self.id_list)?
            .push_bool("need_detail", self.need_detail);
        Ok(form.into_form())
    }
}

/// Fetches incremental additions and deletions to the recent-activity feed (`/recent/diff`).
///
/// Ref: `browserengine.dll @ 0x180b0b9b0, 0x180b0be90`.
///
/// # Responses
///
/// - `0`: Success — returns `cursor`, `displaycount`, `detailcount`, `hasmore`, `addlist`, and `dellist`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct RecentDiff {
    /// Previous recent-feed cursor (`cursor`).
    pub cursor: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecentDiffResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Pagination cursor for the next delta request.
    #[serde(default)]
    pub cursor: Option<String>,
    /// Number of visible recent entries.
    #[serde(default)]
    pub displaycount: Option<u64>,
    /// Number of entries with full metadata.
    #[serde(default)]
    pub detailcount: Option<u64>,
    /// Whether additional delta pages remain.
    #[serde(default)]
    pub hasmore: Option<serde_json::Value>,
    /// Newly added recent-activity entries.
    #[serde(default)]
    pub addlist: Vec<serde_json::Value>,
    /// Deleted recent-activity entries.
    #[serde(default)]
    pub dellist: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RecentDiff {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/recent/diff";
    type Response = RecentDiffResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("cursor", &self.cursor);
        Ok(form.into_form())
    }
}

/// Deletes specific recent-activity records by `id_list` or clears all (`clear=true`).
///
/// Ref: `browserengine.dll @ 0x180b0a0f0, 0x180b0aae0`.
///
/// # Responses
///
/// - `0`: Success — records deleted.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct RecentDelete {
    /// `true` clears all recent records (`clear=1`); `false` deletes `id_list`.
    pub clear: bool,
    /// JSON array of operation IDs (`id_list`, ignored when `clear == true`).
    pub id_list: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecentDeleteResponse {
    /// API status code (`0` = records deleted).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RecentDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/recent/delete";
    type Response = RecentDeleteResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        if self.clear {
            form.push("clear", 1);
        } else {
            form.push_json("id_list", &self.id_list)?;
        }
        Ok(form.into_form())
    }
}

/// Single recent-access event item submitted to [`RecentReport`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentReportItem {
    /// Event type code (e.g. `1` = file view/open).
    #[serde(rename = "type")]
    pub kind: u32,
    /// Remote POSIX path of the accessed file.
    pub path: RemotePath,
    /// Optional 64-bit unique file ID (`fs_id`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fs_id: Option<u64>,
    /// File category code (`1`=video, `2`=audio, `3`=image, `4`=doc, `6`=other).
    pub category: u8,
    /// Operation Unix timestamp in seconds.
    pub op_time: u64,
    /// Optional viewing timestamp in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view_time: Option<u64>,
}

/// Reports local file-view/open activity events to the recent feed (`/recent/report`).
///
/// Ref: `browserengine.dll @ 0x180b0ead0, 0x180b0fa30`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct RecentReport {
    /// JSON array of recent-activity event objects (`detail`).
    pub detail: Vec<RecentReportItem>,
}

impl Endpoint for RecentReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/recent/report";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("detail", &self.detail)?;
        Ok(form.into_form())
    }
}

/// Lists recently watched videos with duration and metadata (`/recent/video/list`).
///
/// Ref: `browserengine.dll @ 0x180b115a0, 0x180b11750`.
///
/// # Responses
///
/// - `0`: Success — returns the recent video listing payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct RecentVideoList;

impl Endpoint for RecentVideoList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/recent/video/list";
    type Response = RecentListResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("need_detail", 1).push("duration", 1);
        Ok(form.into_form())
    }
}

/// Deletes recent video playback entries by `fsid_list` or clears all (`clear=true`).
///
/// Ref: `browserengine.dll @ 0x180b102d0, 0x180b10c20`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct RecentVideoDelete {
    /// `true` clears all recent video entries (`clear=1`); `false` deletes `fsid_list`.
    pub clear: bool,
    /// JSON array of video `fs_id` values (`fsid_list`).
    pub fsid_list: Vec<u64>,
}

impl Endpoint for RecentVideoDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/recent/video/delete";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        if self.clear {
            form.push("clear", 1);
        } else {
            form.push_json("fsid_list", &self.fsid_list)?;
        }
        Ok(form.into_form())
    }
}

// === Duplicate / Junk File Cleaner (`/api/garbage*`) ===

/// Scan category for `/api/garbage*` cleanup endpoints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GarbageType {
    /// Visually similar images (`"similar"`).
    Similar,
    /// Duplicate images (`"dup_pic"`).
    DupPic,
    /// Empty files/folders (`"empty"`).
    Empty,
    /// Rubbish/junk files (`"rub"`).
    Rub,
    /// Duplicate non-image files (`"dup_without_pic"`).
    #[default]
    DupWithoutPic,
}

impl GarbageType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Similar => "similar",
            Self::DupPic => "dup_pic",
            Self::Empty => "empty",
            Self::Rub => "rub",
            Self::DupWithoutPic => "dup_without_pic",
        }
    }
}

impl fmt::Display for GarbageType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Starts or cancels a cloud duplicate/junk scan task (`/api/garbagescan`).
///
/// Ref: `browserengine.dll @ 0x180d59990, 0x180d5a3a0`.
///
/// # Responses
///
/// - `0`: Success — scan started or canceled; returns optional `taskid` and `start_time`.
/// - `110`: Server error returned with response payload.
/// - `7001`: Server error returned with response payload.
/// - `31171`: Server error returned with response payload.
/// - `!= 0`: Other `errno` / `error_code`: request failed.
#[derive(Debug, Clone)]
pub struct GarbageScan {
    /// Target directory to scan (`dir`).
    pub dir: RemotePath,
    /// Cleanup category (`type`).
    pub kind: GarbageType,
    /// Optional cancel flag (`1` to cancel an existing `taskid`).
    pub cancel: Option<u8>,
    /// Optional existing `taskid` when cancelling.
    pub taskid: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GarbageScanResponse {
    /// API status code (`0` = scan started or canceled).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Scan task identifier.
    #[serde(default)]
    pub taskid: Option<serde_json::Value>,
    /// Scan start Unix timestamp in seconds.
    #[serde(default)]
    pub start_time: Option<u64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for GarbageScan {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/garbagescan";
    type Response = GarbageScanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("dir", &self.dir)
            .push("type", self.kind)
            .push_opt("cancel", self.cancel)
            .push_opt("taskid", self.taskid.as_deref());
        Ok(form.into_form())
    }
}

/// Lists detected duplicate/junk files for a completed scan task (`/api/garbagelist`).
///
/// Ref: `browserengine.dll @ 0x180d580a0, 0x180d588a0`.
///
/// # Responses
///
/// - `0`: Success — returns `info` (containing `has_more` and `cursor`) and `list`.
/// - `110`: Server error returned with response payload.
/// - `7002`: Server error returned with response payload.
/// - `!= 0`: Other `errno` / `error_code`: request failed.
#[derive(Debug, Clone)]
pub struct GarbageList {
    /// Scan task ID (`taskid`).
    pub taskid: String,
    /// Cleanup category (`type`).
    pub kind: GarbageType,
    /// Pagination offset or cursor (`start`).
    pub start: String,
    /// Items per page (`limit`).
    pub limit: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GarbageListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Summary and pagination metadata object (contains `has_more` and `cursor`).
    #[serde(default)]
    pub info: Option<serde_json::Value>,
    /// Duplicate or junk candidate file groups.
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for GarbageList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/garbagelist";
    type Response = GarbageListResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("taskid", &self.taskid)
            .push("type", self.kind)
            .push("start", &self.start)
            .push("limit", self.limit);
        Ok(form.into_form())
    }
}

/// Query mode (`option`) for [`GarbageTaskQuery`] (`/api/garbagetaskquery`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GarbageTaskOption {
    /// Poll active cloud garbage scan progress (`"scan"`).
    #[default]
    Scan,
    /// Poll async garbage deletion progress (`"delete"`).
    Delete,
    /// Fetch previous scan summary history (`"history"`).
    History,
    /// Poll lightweight pre-scan estimate (omits `option` and `taskid` on wire) (`"prescan"`).
    Prescan,
}

impl GarbageTaskOption {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Scan => "scan",
            Self::Delete => "delete",
            Self::History => "history",
            Self::Prescan => "prescan",
        }
    }
}

impl fmt::Display for GarbageTaskOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Polls scan, delete, history, or prescan progress for `/api/garbagetaskquery`.
///
/// Ref: `browserengine.dll @ 0x180d5b1c0, 0x180d5bbc0`.
///
/// # Responses
///
/// - `0`: Success — returns `status` and `info` (plus `progress` for active tasks).
/// - `110`: Server error returned with response payload.
/// - `31034`: Server error returned with response payload.
/// - `31160`: Server error returned with response payload.
/// - `!= 0`: Other `errno` / `error_code`: request failed.
#[derive(Debug, Clone)]
pub struct GarbageTaskQuery {
    /// Query mode.
    pub option: GarbageTaskOption,
    /// Cleanup category (`type`).
    pub kind: GarbageType,
    /// Optional task ID (`taskid`, omit for `Prescan`).
    pub taskid: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GarbageTaskQueryResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Task status (`"success"` | `"running"` | `"pending"` | `"failed"`).
    #[serde(default)]
    pub status: Option<serde_json::Value>,
    /// Task progress value.
    #[serde(default)]
    pub progress: Option<serde_json::Value>,
    /// Task summary object (contains `totalSize` and `fileNum` for `history` mode).
    #[serde(default)]
    pub info: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for GarbageTaskQuery {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/garbagetaskquery";
    type Response = GarbageTaskQueryResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        if self.option == GarbageTaskOption::Prescan {
            form.push("type", self.kind);
        } else {
            form.push("option", self.option)
                .push("type", self.kind)
                .push_opt("taskid", self.taskid.as_deref());
        }
        Ok(form.into_form())
    }
}

/// Target file item submitted to [`GarbageDelete`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GarbageDeleteItem {
    /// 64-bit unique file ID (`fs_id`) to delete.
    pub fs_id: u64,
    /// Zero-based group/result index returned by [`GarbageList`].
    pub index: u32,
}

/// Deletes selected duplicate/junk files from a scan task (`/api/garbagedelete`).
///
/// Ref: `browserengine.dll @ 0x180d547e0, 0x180d55c90`.
///
/// # Responses
///
/// - `0`: Success — returns `delete_id` or `status` (`"success"`).
/// - `110`: Server error returned with response payload.
/// - `131`: Server error returned with response payload.
/// - `31171`: Server error returned with response payload.
/// - `!= 0`: Other `errno` / `error_code`: request failed.
#[derive(Debug, Clone)]
pub struct GarbageDelete {
    /// Cleanup category (`type`).
    pub kind: GarbageType,
    /// JSON array of `{ fs_id, index }` targets (`filelist`).
    pub filelist: Vec<GarbageDeleteItem>,
    /// Associated scan `taskid`.
    pub taskid: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GarbageDeleteResponse {
    /// API status code (`0` = deletion queued or finished).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Deletion batch identifier for asynchronous deletions.
    #[serde(default)]
    pub delete_id: Option<serde_json::Value>,
    /// Deletion task status string (e.g. `"success"`).
    #[serde(default)]
    pub status: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for GarbageDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/garbagedelete";
    type Response = GarbageDeleteResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("type", self.kind)
            .push("check", "false")
            .push("onekey", "false")
            .push_json("filelist", &self.filelist)?
            .push("taskid", &self.taskid);
        Ok(form.into_form())
    }
}

/// File entry submitted to [`GarbageGuide`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GarbageGuideItem {
    /// 64-bit unique file ID (`fs_id`).
    pub fs_id: u64,
    /// 32-char lowercase hex MD5 of the file.
    pub md5: HexMd5Lower,
}

/// Checks whether cleanup guidance should be prompted for a set of files (`/api/garbageguid`).
///
/// Ref: `browserengine.dll @ 0x180d56a30, 0x180d574b0`.
///
/// # Responses
///
/// - `0`: Success — returns `guid` (`1` = show cleanup guide).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct GarbageGuide {
    /// JSON array of `{ fs_id, md5 }` items (`filelist`).
    pub filelist: Vec<GarbageGuideItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GarbageGuideResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Guidance flag (`1` = show cleanup guide).
    #[serde(default)]
    pub guid: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for GarbageGuide {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/garbageguid";
    type Response = GarbageGuideResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("filelist", &self.filelist)?;
        Ok(form.into_form())
    }
}
