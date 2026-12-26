//! Sync engine, auto-backup center, differential check, and personal/enterprise workspace
//! revision endpoints.

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{
    AppId, GenericPanResponse, HexMd5Lower, OnDup, RemotePath,
    deserialize_vec_or_map_values_or_null,
};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Reports desktop auto-backup folder configuration to the backup center.
///
/// `path_list` is sent as a deduplicated, sorted JSON array of directory paths. On the wire,
/// `switch` uses `1` when `path_list` is non-empty (enabled) and `2` when empty (disabled).
///
/// Ref: `browserengine.dll @ 0x180ca6920, 0x180ca75c0`.
///
/// # Responses
/// - `0`: Success - response carries `data`.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct BackupCenterReport {
    /// Subsystem application ID (`Personal` default).
    pub app_id: AppId,
    /// Desktop device identifier (`device_id`).
    pub device_id: String,
    /// Human-readable computer name (`device_name`).
    pub device_name: String,
    /// Auto-backup switch (`true` = enabled / wire `1`, `false` = disabled / wire `2`).
    pub switch: bool,
    /// JSON array of backed-up directory paths (`path_list`).
    pub path_list: Vec<RemotePath>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BackupCenterDataResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Backup configuration or device-report payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for BackupCenterReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/backupcenter/report";
    type Response = BackupCenterDataResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", self.app_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("device_name", &self.device_name)
            .push_bool("switch", self.switch)
            .push_json("path_list", &self.path_list)?;
        Ok(form.into_form())
    }
}

/// Lists auto-backup center devices and folder entries with 1-based pagination.
///
/// Ref: `browserengine.dll @ 0x180ca7fd0, 0x180ca82e0`.
///
/// # Responses
/// - `0`: Success - response carries `data`.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct BackupCenterList {
    /// Subsystem application ID (`Personal` default).
    pub app_id: AppId,
    /// 1-based page number.
    pub page: u32,
    /// Items per page.
    pub num: u32,
}

impl Endpoint for BackupCenterList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/backupcenter/list";
    type Response = BackupCenterDataResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", self.app_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("page", self.page).push("num", self.num);
        Ok(form.into_form())
    }
}

/// Validates local incremental `filediff` state against the server (`/api/filediffcheck`).
///
/// When `md5` is omitted, `agver`, `md5`, and `path` are omitted from the query and only
/// `cursor` and `count` are sent. When `md5` is provided, `agver` and `md5` are included along
/// with optional `path`. `deviceid` is included when non-empty.
///
/// Ref: `browserengine.dll @ 0x1804aeee0, 0x1804af680`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct FileDiffCheck {
    /// Subsystem application ID (`appid`).
    pub appid: AppId,
    /// Current `filediff` cursor.
    pub cursor: String,
    /// Local entry count (`count`).
    pub count: u32,
    /// Optional aggregate version (`agver`).
    pub agver: Option<u32>,
    /// Optional local index digest (`md5`).
    pub md5: Option<HexMd5Lower>,
    /// Optional scoped path (`path`).
    pub path: Option<RemotePath>,
    /// Local device ID (`deviceid`).
    pub deviceid: String,
}

impl Endpoint for FileDiffCheck {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/filediffcheck";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("appid", self.appid)
            .push("cursor", &self.cursor)
            .push("count", self.count)
            .push_opt("agver", self.agver)
            .push_opt("md5", self.md5.as_ref())
            .push_opt("path", self.path.as_ref())
            .push("deviceid", &self.deviceid);
        Ok(query.into_vec())
    }
}

/// Validates a full local file-tree key (`filekey`) against the server (`/api/filefullcheck`).
///
/// Ref: `browserengine.dll @ 0x1804b01e0, 0x1804b0860`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct FileFullCheck {
    /// Subsystem application ID (`appid`).
    pub appid: AppId,
    /// Current `filediff` cursor.
    pub cursor: String,
    /// Local entry count (`count`).
    pub count: u32,
    /// Full-tree digest key (`filekey`).
    pub filekey: String,
    /// Local device ID (`deviceid`).
    pub deviceid: String,
}

impl Endpoint for FileFullCheck {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/filefullcheck";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("appid", self.appid)
            .push("cursor", &self.cursor)
            .push("count", self.count)
            .push("agver", 0)
            .push("filekey", &self.filekey)
            .push("deviceid", &self.deviceid);
        Ok(query.into_vec())
    }
}

/// Trigger source for incremental `filediff` polling (`polling`, `push`, or `manual`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FileDiffAction {
    /// Periodic background sync polling (`action=polling`).
    #[default]
    Polling,
    /// Server-push triggered incremental diff (`action=push`).
    Push,
    /// User-initiated manual refresh (`action=manual`).
    Manual,
}

impl FileDiffAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Polling => "polling",
            Self::Push => "push",
            Self::Manual => "manual",
        }
    }
}

impl std::fmt::Display for FileDiffAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Shared response structure for enterprise and workspace `filediff` endpoints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncFileDiffResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional nested diff container (`data`); when present, diff fields are read from this object.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Whether additional diff pages remain (`has_more`, or alias `hasmore`).
    #[serde(default, alias = "hasmore")]
    pub has_more: Option<serde_json::Value>,
    /// Full-resync flag (`reset`).
    #[serde(default)]
    pub reset: Option<serde_json::Value>,
    /// Next incremental sync cursor token.
    #[serde(default)]
    pub cursor: Option<String>,
    /// Delta file/folder change records (`entries[]`; includes `isdelete` and file metadata).
    #[serde(default, deserialize_with = "deserialize_vec_or_map_values_or_null")]
    pub entries: Vec<serde_json::Value>,
    /// Additional diff metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Fetches incremental file-tree changes in Enterprise Netdisk (`/mid_enterprise_v2/api/filediff`).
///
/// Requires a non-empty `cid` (`cid != "0"`), with `app_id` and `block_list=1` in the query.
/// Passing `cursor = "null"` requests an initial full sync (`c=full` on the wire).
///
/// Ref: `browserengine.dll @ 0x1804b13d0, 0x1805af0c0, 0x1804b2cb0`.
///
/// # Responses
/// - `0`: Success - returns `entries[]`, optional `has_more`, `reset`, and `cursor`.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct EnterpriseFileDiff {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Previous cursor (`"null"` for initial full sync).
    pub cursor: String,
    /// Sync trigger (`polling`, `push`, or `manual`).
    pub action: FileDiffAction,
    /// Optional subtree path filter (`path`).
    pub path: Option<RemotePath>,
}

impl Endpoint for EnterpriseFileDiff {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/filediff";
    type Response = SyncFileDiffResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push("block_list", 1);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("cursor", &self.cursor)
            .push("action", self.action)
            .push_opt("path", self.path.as_ref());
        Ok(form.into_form())
    }
}

/// Fetches incremental file-tree changes in a personal sync workspace (`/workspace/filediff`).
///
/// Uses `block_list=1` and `product_type=workspace`. Passing `cursor = "null"` requests an
/// initial full sync (`c=full` on the wire).
///
/// Ref: `browserengine.dll @ 0x1804b13d0, 0x1804b2cb0`.
///
/// # Responses
/// - `0`: Success - returns `entries[]`, optional `has_more`, `reset`, and `cursor`.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct WorkspaceFileDiff {
    /// Previous cursor (`"null"` for initial full sync).
    pub cursor: String,
    /// Sync trigger (`polling`, `push`, or `manual`).
    pub action: FileDiffAction,
}

impl Endpoint for WorkspaceFileDiff {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/filediff";
    type Response = SyncFileDiffResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("block_list", 1)
            .push("product_type", "workspace");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("cursor", &self.cursor)
            .push("action", self.action);
        Ok(form.into_form())
    }
}

/// Lists completed enterprise workspace sync logs for a device (`/ent/workspace/sync/alreadylog`).
///
/// Ref: `entsyncengine.dll`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct EntWorkspaceSyncAlreadyLog {
    /// 1-based page number.
    pub page: u32,
    /// Entries per page.
    pub num: u32,
    /// Hardware device address (`device_addr`).
    pub device_addr: String,
}

impl Endpoint for EntWorkspaceSyncAlreadyLog {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/sync/alreadylog";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("page", self.page)
            .push("num", self.num)
            .push("device_addr", &self.device_addr);
        Ok(query.into_vec())
    }
}

/// Completed sync operation log entry submitted inside `logslist` for [`EntWorkspaceSyncAddAlreadyLogs`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncAlreadyLogEntry {
    /// 64-bit unique file or directory ID (`fs_id`).
    pub fs_id: u64,
    /// Remote POSIX path (`path`).
    pub path: RemotePath,
    /// Serialized sync operation log description (`log`).
    pub log: String,
    /// Operation Unix timestamp in seconds (`op_time`).
    pub op_time: u64,
    /// `1` if directory, `0` if file (`is_dir`).
    pub is_dir: u8,
    /// Desktop `clienttype` code (`8` = Windows).
    pub clienttype: u8,
    /// Persisted desktop device identifier (`devuid`).
    pub devuid: String,
    /// Sync operation type code (`op_type`).
    pub op_type: u32,
    /// Monotonic operation identifier (`oper_id`).
    pub oper_id: u64,
    /// Hardware device address (`device_addr`).
    pub device_addr: String,
}

/// Appends completed enterprise workspace sync logs (`/ent/workspace/sync/addalreadylogs`).
///
/// Posts `logslist` as a JSON array of [`SyncAlreadyLogEntry`] records (`oper_id` defaults to
/// `0` if missing or invalid).
///
/// Ref: `entsyncengine.dll @ 0x1800e7700, 0x180277920`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct EntWorkspaceSyncAddAlreadyLogs {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// 64-bit Baidu user ID (`uk`).
    pub uk: u64,
    /// JSON array of completed sync log entries (`logslist`).
    pub logslist: Vec<SyncAlreadyLogEntry>,
}

impl Endpoint for EntWorkspaceSyncAddAlreadyLogs {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/sync/addalreadylogs";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid).push("uk", self.uk);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("logslist", &self.logslist)?;
        Ok(form.into_form())
    }
}

/// Lists active enterprise workspace sync folders registered to `device_addr`
/// (`/ent/workspace/sync/list`).
///
/// Always queries with `sync_status=1`.
///
/// Ref: `entsyncengine.dll @ 0x1800e8e10`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct EntWorkspaceSyncList {
    /// Hardware device address (`device_addr`).
    pub device_addr: String,
}

impl Endpoint for EntWorkspaceSyncList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/sync/list";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sync_status", 1)
            .push("device_addr", &self.device_addr);
        Ok(query.into_vec())
    }
}

/// Registers or updates enterprise workspace sync settings for `device_name`/`device_addr`
/// (`/ent/workspace/sync/set`).
///
/// Omits `behavior` from the form body when `None`.
///
/// Ref: `entsyncengine.dll @ 0x1800e9810, 0x180372fc0`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct EntWorkspaceSyncSet {
    /// Computer display name (`device_name`).
    pub device_name: String,
    /// Hardware device address (`device_addr`).
    pub device_addr: String,
    /// JSON array of remote directory POSIX paths to configure (`paths`).
    pub paths: Vec<RemotePath>,
    /// Target sync state string (`sync_status`, e.g. `"1"`).
    pub sync_status: String,
    /// 64-bit Baidu user ID (`uk`).
    pub uk: u64,
    /// Optional sync behavior discriminator (`behavior`).
    pub behavior: Option<String>,
}

impl Endpoint for EntWorkspaceSyncSet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/sync/set";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("device_name", &self.device_name)
            .push("device_addr", &self.device_addr);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("paths", &self.paths)?
            .push("sync_status", &self.sync_status)
            .push("uk", self.uk)
            .push_opt("behavior", self.behavior.as_deref());
        Ok(form.into_form())
    }
}

/// File/revision selector submitted inside `fidlist` for [`WorkspaceGetMetaInfo`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceMetaInfoItem {
    /// 64-bit unique file ID (`fsid`).
    pub fsid: u64,
    /// Target file revision number (`version`).
    pub version: u64,
}

/// Batch-queries workspace file metadata by `(fsid, version)` (`/workspace/getmetainfo`).
///
/// Posts `fidlist` as a JSON array of `{ fsid, version }` items with `type=batch`.
///
/// Ref: `entsyncengine.dll @ 0x1800eb670, 0x180281f10`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct WorkspaceGetMetaInfo {
    /// Subsystem application ID.
    pub app_id: AppId,
    /// JSON array of `{ fsid, version }` items (`fidlist`).
    pub fidlist: Vec<WorkspaceMetaInfoItem>,
}

impl Endpoint for WorkspaceGetMetaInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/getmetainfo";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", self.app_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fidlist", &self.fidlist)?
            .push("type", "batch");
        Ok(form.into_form())
    }
}

/// Checks auto-backup storage/traffic quota (`/api/backupquota/check`).
///
/// For VIP accounts (`is_vip != 0`), auto-backup quota is effectively unlimited
/// (`backup_total` treated as `i64::MAX`, `backup_used` as `0`).
///
/// Ref: `browserengine.dll @ 0x1805bf020, 0x180ca60f0, 0x180ca5a10`.
///
/// # Responses
/// - `0`: Success - returns `backup_total`, `backup_used`, and `is_vip`.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let q = client.execute(&sync::BackupQuotaCheck {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct BackupQuotaCheck {}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BackupQuotaCheckResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Total allowed auto-backup quota in bytes (`backup_total`).
    #[serde(default)]
    pub backup_total: Option<u64>,
    /// Used auto-backup quota in bytes (`backup_used`).
    #[serde(default)]
    pub backup_used: Option<u64>,
    /// VIP flag (`is_vip`; non-zero indicates effectively unlimited quota).
    #[serde(default)]
    pub is_vip: Option<i64>,
    /// Additional backup quota fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for BackupQuotaCheck {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/backupquota/check";
    type Response = BackupQuotaCheckResponse;
}

/// Shared response envelope for workspace revision & sync-check endpoints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceRevisionResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional nested payload wrapper (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Revision/entry items (`list[]`: `owner_uk`, `server_path`, `server_revision`, `local_revision`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Current head revision number (`max_revision`, located at `data.list[0].max_revision` in [`EntWorkspaceHeadRevision`]).
    #[serde(default)]
    pub max_revision: Option<i64>,
    /// Pagination flag (`has_more`; for [`EntWorkspaceDiffRevision`], pagination is inferred from `list.len() >= limit`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Whether the local sync database must be reset (`reset`, from `data.reset` in [`EntWorkspaceDiffRevision`]).
    #[serde(default)]
    pub reset: Option<i64>,
    /// Next pagination offset (`start`).
    #[serde(default)]
    pub start: Option<u64>,
    /// Additional workspace sync fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists workspace activity/behavior events (`/workspace/behaviorlist`).
///
/// Uses `product=workspace` (not `product_type`) and requires `bdstoken`.
///
/// Ref: `browserengine.dll @ 0x1805f1d30`.
///
/// # Responses
/// - `0`: Success - returns workspace behavior entries.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let list = client.execute(&sync::WorkspaceBehaviorList {
///     bdstoken: "<bdstoken>".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct WorkspaceBehaviorList {
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
}

impl Endpoint for WorkspaceBehaviorList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/behaviorlist";
    type Response = WorkspaceRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("product", "workspace")
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }
}

/// Queries incremental revision diffs for the personal workspace (`/workspace/diffrevision`).
///
/// Uses `product_type=workspace`.
///
/// Ref: `browserengine.dll @ 0x1805f03b0`.
///
/// # Responses
/// - `0`: Success - returns revision entries in `list[]`, `has_more`, and `reset`.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let diff = client.execute(&sync::WorkspaceDiffRevision {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct WorkspaceDiffRevision {}

impl Endpoint for WorkspaceDiffRevision {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/diffrevision";
    type Response = WorkspaceRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }
}

/// Queries file version history in the personal workspace (`/workspace/fileversion`).
///
/// Uses `product_type=workspace`.
///
/// Ref: `browserengine.dll @ 0x1805f0c30, entsyncengine.dll @ 0x180833138`.
///
/// # Responses
/// - `0`: Success - returns file version entries.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let vers = client.execute(&sync::WorkspaceFileVersion {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct WorkspaceFileVersion {}

impl Endpoint for WorkspaceFileVersion {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/fileversion";
    type Response = WorkspaceRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }
}

/// Runs a content fingerprint check on the personal workspace (`/workspace/fingerprintcheck`).
///
/// Uses `product_type=workspace`.
///
/// Ref: `browserengine.dll @ 0x1805f1070`.
///
/// # Responses
/// - `0`: Success - fingerprint check passed.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let res = client.execute(&sync::WorkspaceFingerprintCheck {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct WorkspaceFingerprintCheck {}

impl Endpoint for WorkspaceFingerprintCheck {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/fingerprintcheck";
    type Response = WorkspaceRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }
}

/// Queries workspace sync traffic/flow quota (`/workspace/flowinfoquery`).
///
/// Uses `product_type=workspace`.
///
/// Ref: `browserengine.dll @ 0x1805f22a0, entsyncengine.dll @ 0x1808330d0`.
///
/// # Responses
/// - `0`: Success - returns flow usage/limit data.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let flow = client.execute(&sync::WorkspaceFlowInfoQuery {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct WorkspaceFlowInfoQuery {}

impl Endpoint for WorkspaceFlowInfoQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/flowinfoquery";
    type Response = WorkspaceRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }
}

/// Runs a full workspace sync consistency check (`/workspace/fullcheck`).
///
/// Uses `product_type=workspace`.
///
/// Ref: `browserengine.dll @ 0x1805f14b0`.
///
/// # Responses
/// - `0`: Success - full consistency check result.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let res = client.execute(&sync::WorkspaceFullCheck {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct WorkspaceFullCheck {}

impl Endpoint for WorkspaceFullCheck {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/fullcheck";
    type Response = WorkspaceRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }
}

/// Fetches the head revision of the personal workspace (`/workspace/headrevision`).
///
/// Uses `product_type=workspace`.
///
/// Ref: `browserengine.dll @ 0x1805f18f0`.
///
/// # Responses
/// - `0`: Success - returns `max_revision`.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let head = client.execute(&sync::WorkspaceHeadRevision {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct WorkspaceHeadRevision {}

impl Endpoint for WorkspaceHeadRevision {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/headrevision";
    type Response = WorkspaceRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }
}

/// Commits an incremental binary patch upload in the workspace (`/workspace/increasecommit`).
///
/// Uses `product_type=workspace` with a form-encoded body.
///
/// Ref: `browserengine.dll @ 0x1805c2e70, 0x1808d6050`.
///
/// # Responses
/// - `0`: Success - incremental revision committed.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let res = client.execute(&sync::WorkspaceIncreaseCommit {
///     payload: String::new(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct WorkspaceIncreaseCommit {
    /// Form-encoded incremental commit payload.
    pub payload: String,
}

impl Endpoint for WorkspaceIncreaseCommit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/increasecommit";
    type Response = WorkspaceRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/x-www-form-urlencoded",
            bytes: self.payload.as_bytes().to_vec(),
        })
    }
}

/// Queries workspace sync user settings/status (`/workspace/userquery`).
///
/// Uses `product_type=workspace`.
///
/// Ref: `browserengine.dll @ 0x1805f26e0`.
///
/// # Responses
/// - `0`: Success - returns sync user metadata.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let u = client.execute(&sync::WorkspaceUserQuery {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct WorkspaceUserQuery {}

impl Endpoint for WorkspaceUserQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/userquery";
    type Response = WorkspaceRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }
}

/// Enterprise workspace content fingerprint check (`/ent/workspace/check/fingerprintcheck`).
///
/// Ref: `entsyncengine.dll @ 0x1800ea9b0, 0x180280950`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let res = client.execute(&sync::EntWorkspaceFingerprintCheck {
///     payload: String::new(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EntWorkspaceFingerprintCheck {
    /// Form-encoded fingerprint check payload.
    pub payload: String,
}

impl Endpoint for EntWorkspaceFingerprintCheck {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/check/fingerprintcheck";
    type Response = WorkspaceRevisionResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/x-www-form-urlencoded",
            bytes: self.payload.as_bytes().to_vec(),
        })
    }
}

/// Enterprise workspace full consistency check (`/ent/workspace/check/fullcheck`).
///
/// Ref: `entsyncengine.dll @ 0x1800eadf0, 0x1802816c0`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let res = client.execute(&sync::EntWorkspaceFullCheck {
///     payload: String::new(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EntWorkspaceFullCheck {
    /// Form-encoded full-check payload.
    pub payload: String,
}

impl Endpoint for EntWorkspaceFullCheck {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/check/fullcheck";
    type Response = WorkspaceRevisionResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/x-www-form-urlencoded",
            bytes: self.payload.as_bytes().to_vec(),
        })
    }
}

/// Enterprise workspace incremental revision diff (`/ent/workspace/revision/diffrevision`).
///
/// Uses `product_type=workspace` and posts `r2`, `r1`, `path`, `start`, `limit`, and
/// `ignore_del_v2`. When `r1` is empty, it defaults to `"0"` with `ignore_del_v2=1` for the
/// initial sync (otherwise `ignore_del_v2=0`).
///
/// Ref: `entsyncengine.dll @ 0x1800ea130, 0x18027b4c0, 0x18027ba30`.
///
/// # Responses
/// - `0`: Success - returns `data.list[]` (`local_revision`, `owner_uk`, `server_path`,
///   `server_revision`), optional `data.reset` (default `false`), and `start`.
///   `has_more` is inferred from `list.len() >= limit`.
/// - `!= 0`: Top-level `errno` or nested `data.errno`: server error.
///
/// # Example
/// ```ignore
/// let diff = client.execute(&sync::EntWorkspaceDiffRevision {
///     r1: "0".into(),
///     r2: "10".into(),
///     path: RemotePath::new("/_pcs_.workspace")?,
///     start: 0,
///     limit: 100,
///     ignore_del_v2: 0,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EntWorkspaceDiffRevision {
    /// Starting revision (`r1`).
    pub r1: String,
    /// Target revision (`r2`).
    pub r2: String,
    /// Workspace root path (`path`, typically `/_pcs_.workspace`).
    pub path: RemotePath,
    /// Pagination start offset (`start`).
    pub start: u32,
    /// Maximum entries per page (`limit`).
    pub limit: u32,
    /// Ignore deleted v2 entries flag (`ignore_del_v2`).
    pub ignore_del_v2: u8,
}

impl Endpoint for EntWorkspaceDiffRevision {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/revision/diffrevision";
    type Response = WorkspaceRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("r2", &self.r2)
            .push("r1", &self.r1)
            .push("path", &self.path)
            .push("start", self.start)
            .push("limit", self.limit)
            .push("ignore_del_v2", self.ignore_del_v2);
        Ok(form.into_form())
    }
}

/// Enterprise workspace head revision query (`/ent/workspace/revision/headrevision`).
///
/// Uses `product_type=workspace`. The head revision (`max_revision`) is returned in
/// `data.list[0]` alongside `server_path` and `owner_uk`.
///
/// Ref: `entsyncengine.dll @ 0x1800eb230, 0x180279d10`.
///
/// # Responses
/// - `0`: Success - `max_revision` in `data.list[0]` (`0` or empty if unavailable).
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let head = client.execute(&sync::EntWorkspaceHeadRevision {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct EntWorkspaceHeadRevision {}

impl Endpoint for EntWorkspaceHeadRevision {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/revision/headrevision";
    type Response = WorkspaceRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("product_type", "workspace");
        Ok(query.into_vec())
    }
}

/// Enterprise workspace sync user query (`/ent/workspace/sync/userquery`).
///
/// Ref: `entsyncengine.dll @ 0x1800ec650`.
///
/// # Responses
/// - `0`: Success - returns enterprise workspace sync user settings.
/// - `!= 0`: Server error.
///
/// # Example
/// ```ignore
/// let u = client.execute(&sync::EntWorkspaceUserQuery {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct EntWorkspaceUserQuery {}

impl Endpoint for EntWorkspaceUserQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/sync/userquery";
    type Response = WorkspaceRevisionResponse;
}

/// Fetches desktop auto-backup center state and aggregation metadata (`/api/backupcenter/info`).
///
/// The desktop renderer sends `app_id=250528` (`AppId::Personal`) in the query string and
/// form-encoded `device_id` and `need_aggr=1` in the POST body (`core.asar:main.js` uses
/// `qs.stringify` whenever `nodecodeURIComponent` is absent).
///
/// Ref: `core.asar:renderer.js (mod 542908, mod 685027.iPn)`.
///
/// # Responses
/// - `0`: Success - returns `data.backup_stat` (object or array of entries with `client_type`
///   and `start_time`; desktop matches `client_type == 3`).
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct BackupCenterInfo {
    /// Subsystem application ID (`app_id`; desktop sends `AppId::Personal` = `250528`).
    pub app_id: AppId,
    /// Desktop device identifier (`device_id`, empty string when unavailable).
    pub device_id: String,
    /// Whether to include aggregated backup status (`need_aggr`; desktop sends `1`).
    pub need_aggr: u8,
}

/// Nested payload inside [`BackupCenterInfoResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BackupCenterInfoData {
    /// Per-client backup statistics (`backup_stat`; may be a single object or an array of
    /// objects containing `client_type` and `start_time`).
    #[serde(default)]
    pub backup_stat: Option<serde_json::Value>,
    /// Additional backup center info fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`BackupCenterInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BackupCenterInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Auto-backup center info payload (`data`).
    #[serde(default)]
    pub data: Option<BackupCenterInfoData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for BackupCenterInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/backupcenter/info";
    type Response = BackupCenterInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", self.app_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("need_aggr", self.need_aggr);
        Ok(form.into_form())
    }
}

/// Lists historical revisions of a file in an enterprise workspace
/// (`/ent/workspace/revision/listrevision`).
///
/// `core.asar:6678.js` invokes `app.$fetch.get(...)` with `cid` and `path` in the query string
/// (note: `core.asar:main.js` `fetchApi` defaults its internal dispatch verb to `"post"` via
/// `browser_engine_http_upload_memory` while keeping all parameters on the URL).
///
/// Ref: `core.asar:6678.js; core.asar:renderer.js (mod 926982.NO)`.
///
/// # Responses
/// - `0`: Success - returns `data.list[]` with revision metadata.
/// - `!= 0`: Server error; `show_msg` carries an optional display message.
#[derive(Debug, Clone)]
pub struct EntWorkspaceListRevision {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Remote file path (`path`).
    pub path: RemotePath,
}

/// Single file revision entry returned in [`EntWorkspaceListRevisionData::list`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntWorkspaceRevisionItem {
    /// 64-bit unique file identifier (`fs_id`).
    #[serde(default)]
    pub fs_id: Option<u64>,
    /// Server POSIX file path (`path`).
    #[serde(default)]
    pub path: Option<String>,
    /// File content MD5 digest (`md5`).
    #[serde(default)]
    pub md5: Option<String>,
    /// File size in bytes (`size`).
    #[serde(default)]
    pub size: Option<u64>,
    /// Revision number or opaque version token (`revision`).
    #[serde(default)]
    pub revision: Option<serde_json::Value>,
    /// Server modification Unix timestamp in seconds (`server_mtime`).
    #[serde(default)]
    pub server_mtime: Option<u64>,
    /// Display name of the user who performed the operation (`file_opname`).
    #[serde(default)]
    pub file_opname: Option<String>,
    /// Operation type code (`file_optype`, e.g. `10200` upload, `11600` online edit).
    #[serde(default)]
    pub file_optype: Option<u32>,
    /// 64-bit Baidu user ID of the operator (`file_opuk`).
    #[serde(default)]
    pub file_opuk: Option<u64>,
    /// Additional revision item fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested payload inside [`EntWorkspaceListRevisionResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntWorkspaceListRevisionData {
    /// Historical revision entries (`list`).
    #[serde(default)]
    pub list: Vec<EntWorkspaceRevisionItem>,
    /// Additional revision list container fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntWorkspaceListRevision`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntWorkspaceListRevisionResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional server-provided error/display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Revision list payload (`data`).
    #[serde(default)]
    pub data: Option<EntWorkspaceListRevisionData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntWorkspaceListRevision {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/revision/listrevision";
    type Response = EntWorkspaceListRevisionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid).push("path", &self.path);
        Ok(query.into_vec())
    }
}

/// Saves or restores a historical revision of an enterprise workspace file
/// (`/ent/workspace/revision/revertrevision`).
///
/// `core.asar:6678.js` invokes `app.$fetch.get(...)` with `cid`, `path`, `fs_id`, `revision`,
/// `size`, `ondup=newcopy`, and `type=new` in the query string (note: `core.asar:main.js`
/// `fetchApi` defaults its internal dispatch verb to `"post"` via
/// `browser_engine_http_upload_memory` while keeping all parameters on the URL).
///
/// Ref: `core.asar:6678.js; core.asar:renderer.js (mod 926982.v5)`.
///
/// # Responses
/// - `0`: Success - historical revision saved/restored.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct EntWorkspaceRevertRevision {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target remote path for the restored revision (`path`).
    pub path: RemotePath,
    /// 64-bit unique file identifier (`fs_id`).
    pub fs_id: u64,
    /// Target revision identifier to restore (`revision`).
    pub revision: String,
    /// File size in bytes of the target revision (`size`).
    pub size: u64,
    /// Duplicate filename conflict policy (`ondup`; desktop sends `OnDup::NewCopy`).
    pub ondup: OnDup,
    /// Restore mode discriminator (`type`; desktop sends `"new"`).
    pub r#type: String,
}

impl Endpoint for EntWorkspaceRevertRevision {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/revision/revertrevision";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("path", &self.path)
            .push("fs_id", self.fs_id)
            .push("revision", &self.revision)
            .push("size", self.size)
            .push("ondup", self.ondup)
            .push("type", &self.r#type);
        Ok(query.into_vec())
    }
}

/// Checks which specified enterprise members have synced given files locally
/// (`/ent/workspace/sync/checkmembers`).
///
/// `core.asar:9899.js` invokes `mod 41285.Dw` (`app.$fetch.get`) with `cid` and JSON-encoded
/// `fs_ids` and `uks` arrays (note: `core.asar:main.js` `T.get` appends params to the URL and
/// delegates to `fetchApi` with default verb `"post"`).
///
/// Ref: `core.asar:9899.js; core.asar:renderer.js (mod 41285.Dw, mod 606940.mU)`.
///
/// # Responses
/// - `0`: Success - returns `data.list[]`, where each item contains `synced_uname[]`.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct EntWorkspaceSyncCheckMembers {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// JSON-serialized array of file/folder IDs to check (`fs_ids`).
    pub fs_ids: Vec<u64>,
    /// JSON-serialized array of member Baidu user IDs to check (`uks`).
    pub uks: Vec<u64>,
}

/// Synced member entry returned in [`EntWorkspaceSyncCheckMembersData::list`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntWorkspaceSyncedMemberEntry {
    /// Display names of members who have synced the file or folder locally (`synced_uname`).
    #[serde(default)]
    pub synced_uname: Vec<String>,
    /// Additional entry fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested payload inside [`EntWorkspaceSyncCheckMembersResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntWorkspaceSyncCheckMembersData {
    /// Per-item synced member entries (`list`).
    #[serde(default)]
    pub list: Vec<EntWorkspaceSyncedMemberEntry>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`EntWorkspaceSyncCheckMembers`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntWorkspaceSyncCheckMembersResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Synced member check payload (`data`).
    #[serde(default)]
    pub data: Option<EntWorkspaceSyncCheckMembersData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EntWorkspaceSyncCheckMembers {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/sync/checkmembers";
    type Response = EntWorkspaceSyncCheckMembersResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push_json("fs_ids", &self.fs_ids)?
            .push_json("uks", &self.uks)?;
        Ok(query.into_vec())
    }
}

/// Enterprise workspace sync members endpoint (`/ent/workspace/sync/members`).
///
/// Present in the URL constant tables of `core.asar` and `video_player.asar` as
/// `co_get_sync_members` with no active JS call site observed in the desktop bundle.
///
/// Ref: `core.asar:main.js @ 72251; core.asar:renderer.js @ 6329680 (co_get_sync_members)`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
#[derive(Debug, Clone, Default)]
pub struct EntWorkspaceSyncMembers {}

impl Endpoint for EntWorkspaceSyncMembers {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ent/workspace/sync/members";
    type Response = GenericPanResponse;
}

/// Fetches the workspace aside behavior card recommendation (`/workspace/behaviorcard`).
///
/// `core.asar:renderer.js` (`mod 248535.ni`) invokes `app.$fetch.get(...)` with `has_set_dir`
/// (`0` or `1`) in the query string (note: `core.asar:main.js` `fetchApi` defaults its internal
/// dispatch verb to `"post"` via `browser_engine_http_upload_memory` while keeping parameters on
/// the URL).
///
/// Ref: `core.asar:renderer.js (mod 248535.ni, mod 680377, mod 685027.PC_); core.asar:2842.js`.
///
/// # Responses
/// - `0`: Success - returns `data.card` (`-1` means no card should be shown).
/// - `!= 0`: Server error.
#[derive(Debug, Clone, Default)]
pub struct WorkspaceBehaviorCard {
    /// Whether the user has already configured a local workspace sync directory (`has_set_dir`,
    /// wire `1` when `true`, `0` when `false`).
    pub has_set_dir: bool,
}

/// Nested payload inside [`WorkspaceBehaviorCardResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceBehaviorCardData {
    /// Card type index matching `workspace_pc_config` (`card`; `-1` hides the card).
    #[serde(default)]
    pub card: Option<i64>,
    /// Additional behavior card fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`WorkspaceBehaviorCard`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceBehaviorCardResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Behavior card payload (`data`).
    #[serde(default)]
    pub data: Option<WorkspaceBehaviorCardData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WorkspaceBehaviorCard {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/behaviorcard";
    type Response = WorkspaceBehaviorCardResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_bool("has_set_dir", self.has_set_dir);
        Ok(query.into_vec())
    }
}

/// Marks the workspace beginner guide task as completed (`/workspace/completetask`).
///
/// `core.asar:renderer.js` (`mod 248535.MG`) invokes `app.$fetch.get(...)` with no
/// endpoint-specific parameters (note: `core.asar:main.js` `fetchApi` defaults its internal
/// dispatch verb to `"post"` via `browser_engine_http_upload_memory`).
///
/// Ref: `core.asar:renderer.js (mod 248535.MG, mod 685027.JTg); core.asar:3219.js; core.asar:8296.js`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
#[derive(Debug, Clone, Default)]
pub struct WorkspaceCompleteTask {}

impl Endpoint for WorkspaceCompleteTask {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/completetask";
    type Response = GenericPanResponse;
}

/// Lists historical snapshots of a folder in the personal workspace
/// (`/workspace/folderrevisionlist`).
///
/// `core.asar:renderer.js` (`mod 248535.wh`) invokes `app.$fetch.get(...)` with
/// `product_type=workspace`, `path`, `page` (0-based, default `0`), `page_size` (default `20`),
/// and optional `fsid` (note: `core.asar:main.js` `fetchApi` defaults its internal dispatch verb
/// to `"post"` via `browser_engine_http_upload_memory` while keeping parameters on the URL).
///
/// Ref: `core.asar:renderer.js (mod 248535.wh, mod 685027.GSx); core.asar:3219.js`.
///
/// # Responses
/// - `0`: Success - returns `data.list[]` of folder revision snapshots.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct WorkspaceFolderRevisionList {
    /// Remote folder path (`path`).
    pub path: RemotePath,
    /// Optional 64-bit folder ID (`fsid`, omitted when `None`).
    pub fsid: Option<u64>,
    /// 0-based page index (`page`, desktop default `0`).
    pub page: u32,
    /// Entries per page (`page_size`, desktop default `20`).
    pub page_size: u32,
}

/// Nested payload inside [`WorkspaceFolderRevisionListResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceFolderRevisionListData {
    /// Historical folder snapshot records (`list`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional folder revision list fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`WorkspaceFolderRevisionList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceFolderRevisionListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Folder revision list payload (`data`).
    #[serde(default)]
    pub data: Option<WorkspaceFolderRevisionListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WorkspaceFolderRevisionList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/folderrevisionlist";
    type Response = WorkspaceFolderRevisionListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("product_type", "workspace")
            .push("path", &self.path)
            .push("page", self.page)
            .push("page_size", self.page_size)
            .push_opt("fsid", self.fsid);
        Ok(query.into_vec())
    }
}

/// Restores a folder in the personal workspace to a previous snapshot
/// (`/workspace/folderrevisionrevert`).
///
/// Sends form-encoded body fields `revision_id`, `revision`, `path`, `fsid`, and
/// `product_type=workspace` (`core.asar:main.js` uses `qs.stringify` when `nodecodeURIComponent`
/// is absent).
///
/// Ref: `core.asar:renderer.js (mod 248535.Wi, mod 685027.RL6); core.asar:6189.js`.
///
/// # Responses
/// - `0`: Success - optional `data` payload is forwarded to callers.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct WorkspaceFolderRevisionRevert {
    /// Folder snapshot revision ID (`revision_id`).
    pub revision_id: String,
    /// Target revision identifier (`revision`).
    pub revision: String,
    /// Target remote folder path (`path`).
    pub path: RemotePath,
    /// Folder ID encoded as a string (`fsid`; empty string if unavailable).
    pub fsid: String,
}

/// Response payload for [`WorkspaceFolderRevisionRevert`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceFolderRevisionRevertResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional revert result payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WorkspaceFolderRevisionRevert {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/folderrevisionrevert";
    type Response = WorkspaceFolderRevisionRevertResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("revision_id", &self.revision_id)
            .push("revision", &self.revision)
            .push("path", &self.path)
            .push("fsid", &self.fsid)
            .push("product_type", "workspace");
        Ok(form.into_form())
    }
}

/// Manually saves a revision snapshot of a folder in the personal workspace
/// (`/workspace/folderrevisionsave`).
///
/// Sends form-encoded body fields `path`, `fsid`, `source`, and `product_type=workspace`
/// (`core.asar:main.js` uses `qs.stringify` when `nodecodeURIComponent` is absent).
///
/// Ref: `core.asar:renderer.js (mod 248535.AU, mod 685027.PDy); core.asar:9124.js`.
///
/// # Responses
/// - `0`: Success - snapshot saved.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct WorkspaceFolderRevisionSave {
    /// Remote folder path to snapshot (`path`).
    pub path: RemotePath,
    /// Folder ID encoded as a string (`fsid`; empty string if unavailable).
    pub fsid: String,
    /// Save trigger source code (`source`; desktop default `1`).
    pub source: u32,
}

impl Endpoint for WorkspaceFolderRevisionSave {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/folderrevisionsave";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("fsid", &self.fsid)
            .push("source", self.source)
            .push("product_type", "workspace");
        Ok(form.into_form())
    }
}

/// Lists historical revisions of a file in the personal workspace (`/workspace/revisionlist`).
///
/// `core.asar:renderer.js` (`mod 248535.Qw`) invokes `app.$fetch.get(...)` with
/// `product_type=workspace`, `path`, and `desc=0` (note: `core.asar:main.js` `fetchApi` defaults
/// its internal dispatch verb to `"post"` via `browser_engine_http_upload_memory` while keeping
/// parameters on the URL).
///
/// Ref: `core.asar:renderer.js (mod 248535.Qw, mod 685027.GtN); core.asar:3219.js`.
///
/// # Responses
/// - `0`: Success - returns `data.list[]` of file revision records.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct WorkspaceRevisionList {
    /// Remote file path (`path`).
    pub path: RemotePath,
    /// Sort order flag (`desc`; desktop sends `0`).
    pub desc: u8,
}

/// Single file revision entry returned in [`WorkspaceRevisionListData::list`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceRevisionEntry {
    /// Server POSIX file path (`path`).
    #[serde(default)]
    pub path: Option<String>,
    /// File category code (`category`).
    #[serde(default)]
    pub category: Option<u8>,
    /// File size in bytes (`size`).
    #[serde(default)]
    pub size: Option<u64>,
    /// Client modification Unix timestamp in seconds (`mtime`).
    #[serde(default)]
    pub mtime: Option<u64>,
    /// Server modification Unix timestamp in seconds (`server_mtime`).
    #[serde(default)]
    pub server_mtime: Option<u64>,
    /// Directory flag (`isdir`).
    #[serde(default)]
    pub isdir: Option<u8>,
    /// 64-bit unique file ID (`fs_id`).
    #[serde(default)]
    pub fs_id: Option<u64>,
    /// Alternate file ID field (`fsid`).
    #[serde(default)]
    pub fsid: Option<u64>,
    /// Revision number or opaque version token (`revision`).
    #[serde(default)]
    pub revision: Option<serde_json::Value>,
    /// Additional revision entry fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested payload inside [`WorkspaceRevisionListResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceRevisionListData {
    /// File revision entries (`list`).
    #[serde(default)]
    pub list: Vec<WorkspaceRevisionEntry>,
    /// Additional revision list fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`WorkspaceRevisionList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceRevisionListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// File revision list payload (`data`).
    #[serde(default)]
    pub data: Option<WorkspaceRevisionListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WorkspaceRevisionList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/revisionlist";
    type Response = WorkspaceRevisionListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("product_type", "workspace")
            .push("path", &self.path)
            .push("desc", self.desc);
        Ok(query.into_vec())
    }
}

/// Saves or restores a historical revision of a file in the personal workspace
/// (`/workspace/revisionrevert`).
///
/// `core.asar:renderer.js` (`mod 248535.O3`) invokes `app.$fetch.get(...)` with
/// `product_type=workspace`, `type=new`, `ondup=fail`, `fsid`, `revision`, and `path` (note:
/// `core.asar:main.js` `fetchApi` defaults its internal dispatch verb to `"post"` via
/// `browser_engine_http_upload_memory` while keeping parameters on the URL).
///
/// Ref: `core.asar:renderer.js (mod 248535.O3, mod 685027.f3V); core.asar:3219.js; core.asar:6189.js`.
///
/// # Responses
/// - `0`: Success - file revision saved/restored.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct WorkspaceRevisionRevert {
    /// 64-bit unique file ID (`fsid`).
    pub fsid: u64,
    /// Target revision identifier (`revision`).
    pub revision: String,
    /// Destination remote file path (`path`).
    pub path: RemotePath,
}

impl Endpoint for WorkspaceRevisionRevert {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/revisionrevert";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("product_type", "workspace")
            .push("type", "new")
            .push("ondup", OnDup::Fail)
            .push("fsid", self.fsid)
            .push("revision", &self.revision)
            .push("path", &self.path);
        Ok(query.into_vec())
    }
}

/// Registers the local sync directory path for the personal workspace (`/workspace/setsyncpath`).
///
/// `core.asar:renderer.js` (`mod 248535.q2`) invokes `app.$fetch.get(...)` with `path` in the
/// query string (note: `core.asar:main.js` `fetchApi` defaults its internal dispatch verb to
/// `"post"` via `browser_engine_http_upload_memory` while keeping parameters on the URL).
///
/// Ref: `core.asar:renderer.js (mod 248535.q2, mod 685027.XRR); core.asar:3219.js`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct WorkspaceSetSyncPath {
    /// Local workspace sync directory path (`path`).
    pub path: String,
}

impl Endpoint for WorkspaceSetSyncPath {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/setsyncpath";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("path", &self.path);
        Ok(query.into_vec())
    }
}

/// Queries workspace onboarding/guide task completion status (`/workspace/tasklist`).
///
/// `core.asar:renderer.js` (`mod 248535.Sc`) invokes `app.$fetch.get(...)` with
/// `task_type_list=[11]` (note: `core.asar:main.js` `fetchApi` defaults its internal dispatch
/// verb to `"post"` via `browser_engine_http_upload_memory` while keeping parameters on the
/// URL).
///
/// Ref: `core.asar:renderer.js (mod 248535.Sc, mod 685027.zWq); core.asar:3219.js; core.asar:8296.js`.
///
/// # Responses
/// - `0`: Success - returns `data.list[]` with `task_status` (`1` indicates completed).
/// - `!= 0`: Server error.
#[derive(Debug, Clone)]
pub struct WorkspaceTaskList {
    /// JSON-serialized array of task type IDs (`task_type_list`; desktop sends `[11]`).
    pub task_type_list: Vec<u32>,
}

/// Single task entry returned in [`WorkspaceTaskListData::list`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceTaskItem {
    /// Task completion status (`task_status`; `1` = completed).
    #[serde(default)]
    pub task_status: Option<i64>,
    /// Additional task fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested payload inside [`WorkspaceTaskListResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceTaskListData {
    /// Task entries matching the requested types (`list`).
    #[serde(default)]
    pub list: Vec<WorkspaceTaskItem>,
    /// Additional task list fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`WorkspaceTaskList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceTaskListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Task list payload (`data`).
    #[serde(default)]
    pub data: Option<WorkspaceTaskListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WorkspaceTaskList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/workspace/tasklist";
    type Response = WorkspaceTaskListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_json("task_type_list", &self.task_type_list)?;
        Ok(query.into_vec())
    }
}
