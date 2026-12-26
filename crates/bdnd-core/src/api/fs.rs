//! Personal file system, incremental sync (`filediff`), search, metadata, quota, and batch ops.

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{
    AppId, AsyncMode, FileCategory, GenericPanResponse, HexMd5Lower, OnDup, RemotePath, SortOrder,
    deserialize_bool_or_int_or_null, deserialize_i64_or_string,
    deserialize_opt_string_vec_or_json_string, deserialize_opt_u64_or_string,
    deserialize_string_map_or_empty_seq_or_null, deserialize_string_or_null,
    deserialize_u8_or_string_or_null, deserialize_u64_or_string_or_null,
    deserialize_vec_or_map_values_or_null, deserialize_vec_or_null,
};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fmt;

/// File or directory metadata entry returned by `/api/list`, `/api/filemetas`, `/api/search`, etc.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMeta {
    /// 64-bit unique file or directory ID (`fs_id`).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub fs_id: u64,
    /// Absolute remote POSIX path (e.g. `"/My Docs/report.pdf"`).
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub path: String,
    /// Entry basename without directory prefix (`server_filename`).
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub server_filename: String,
    /// File size in bytes (`0` for directories).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub size: u64,
    /// `1` if directory, `0` if regular file (`isdir`).
    #[serde(default, deserialize_with = "deserialize_u8_or_string_or_null")]
    pub isdir: u8,
    /// File category code (`1`=video, `2`=audio, `3`=image, `4`=doc, `5`=app, `6`=other, `7`=bt).
    #[serde(default, deserialize_with = "deserialize_u8_or_string_or_null")]
    pub category: u8,
    /// Server-stored file MD5 digest (`md5`, omitted for directories).
    ///
    /// Baidu Pan may return an obfuscated 32-character string where character index `9` is in
    /// `'g'..='v'`; use [`FileMeta::decoded_md5`] for the standard lowercase hex digest.
    #[serde(default)]
    pub md5: Option<String>,
    /// Server creation Unix timestamp in seconds (`server_ctime`).
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub server_ctime: Option<u64>,
    /// Server modification Unix timestamp in seconds (`server_mtime`).
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub server_mtime: Option<u64>,
    /// Client-supplied local creation Unix timestamp in seconds (`local_ctime`).
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub local_ctime: Option<u64>,
    /// Client-supplied local modification Unix timestamp in seconds (`local_mtime`).
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub local_mtime: Option<u64>,
    /// Signed web download link (`dlink`, populated when `dlink=1` on [`FileMetas`]).
    #[serde(default)]
    pub dlink: Option<String>,
    /// Map of thumbnail size keys (`url1`, `url2`, `url3`, `icon`) to thumbnail URLs (`thumb=1`).
    #[serde(
        default,
        deserialize_with = "deserialize_string_map_or_empty_seq_or_null"
    )]
    pub thumbs: Option<HashMap<String, String>>,
    /// Ordered array of 32-char lowercase hex MD5 chunk digests (`blocks=1`).
    #[serde(
        default,
        deserialize_with = "deserialize_opt_string_vec_or_json_string"
    )]
    pub block_list: Option<Vec<String>>,
}

impl FileMeta {
    /// Returns [`Self::md5`] decoded into standard lowercase hex via
    /// [`crate::crypto::decode_baidu_md5`], preserving `None` if absent.
    pub fn decoded_md5(&self) -> Option<String> {
        self.md5.as_deref().map(crate::crypto::decode_baidu_md5)
    }
}

/// Lists files and folders inside a remote directory with sorting and offset pagination.
///
/// Enterprise drives use `/mid_enterprise_v2/api/list` with `app_id` and `cid`.
///
/// Ref: `browserengine.dll @ 0x1805cfc20`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]` of `FileMeta` entries.
/// - `-9`: Target directory does not exist.
///
/// # Example
/// ```ignore
/// let listing = client.execute(&fs::ListDir::new(RemotePath::new("/My Docs")?)).await?;
/// ```
///
/// # See also
/// - [`FileMetas`]
/// - [`SearchFiles`]
#[derive(Debug, Clone)]
pub struct ListDir {
    /// Absolute directory path (URL-percent-encoded automatically on the wire).
    pub dir: RemotePath,
    /// Sort key: `name` | `time` | `size`.
    pub order: SortOrder,
    /// `0`=ascending, `1`=descending.
    pub desc: bool,
    /// 0-based offset.
    pub start: u32,
    /// Max entries per page.
    pub limit: u32,
    /// Include empty directory flag (`showempty`).
    pub show_empty: bool,
}

impl ListDir {
    pub fn new(dir: RemotePath) -> Self {
        Self {
            dir,
            order: SortOrder::Name,
            desc: false,
            start: 0,
            limit: 1000,
            show_empty: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ListDirResponse {
    /// API status code (`0` = success; `-9` = directory does not exist).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Directory entries sorted by the requested `order` and `desc` direction (`list[]`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub list: Vec<FileMeta>,
}

impl Endpoint for ListDir {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/list";
    type Response = ListDirResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("dir", &self.dir)
            .push("order", self.order)
            .push_bool("desc", self.desc)
            .push("start", self.start)
            .push("limit", self.limit)
            .push_bool("showempty", self.show_empty);
        Ok(query.into_vec())
    }
}

/// Cursor-based incremental file tree delta feed (pass `cursor="null"` initially).
///
/// Enterprise drives use `/mid_enterprise_v2/api/filediff` with `app_id` and `cid` (with `block_list=1`).
///
/// Ref: `browserengine.dll @ 0x1805ce650, 0x1805ce836`.
///
/// # Responses
///
/// - `0`: Success - returns `cursor`, `has_more`, `reset`, and `entries[]`.
///
/// # Example
/// ```ignore
/// let delta = client.execute(&fs::FileDiff::initial()).await?;
/// ```
#[derive(Debug, Clone)]
pub struct FileDiff {
    /// Previous cursor or `"null"` for an initial full snapshot.
    pub cursor: String,
    /// Include chunk MD5 `block_list` in delta entries.
    pub block_list: bool,
}

impl FileDiff {
    pub fn initial() -> Self {
        Self {
            cursor: "null".to_owned(),
            block_list: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileDiffResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Opaque incremental sync cursor to pass back on the next [`FileDiff`] call.
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub cursor: String,
    /// `true` if more delta pages are immediately available.
    #[serde(default, deserialize_with = "deserialize_bool_or_int_or_null")]
    pub has_more: bool,
    /// `true` if the client must clear its local index and perform a full resync.
    #[serde(default, deserialize_with = "deserialize_bool_or_int_or_null")]
    pub reset: bool,
    /// Delta file/folder add, update, and delete records (`entries`).
    ///
    /// PHP encodes non-empty diffs as a path-keyed JSON object and empty diffs as `[]`;
    /// `browserengine.dll @ 0x1804b2cb0` iterates children uniformly via `boost::property_tree`.
    #[serde(default, deserialize_with = "deserialize_vec_or_map_values_or_null")]
    pub entries: Vec<serde_json::Value>,
    /// Server Unix timestamp (`serverTime`).
    #[serde(
        default,
        alias = "serverTime",
        deserialize_with = "deserialize_opt_u64_or_string"
    )]
    pub server_time: Option<u64>,
    /// Additional diff metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FileDiff {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/filediff";
    type Response = FileDiffResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("cursor", &self.cursor)
            .push("c", "diff")
            .push("action", "manual")
            .push_bool("block_list", self.block_list);
        Ok(form.into_form())
    }
}

/// Lookup key selector for [`FileMetas`]: either remote POSIX paths (`target=[...]`) or 64-bit `fs_id`s (`fsids=[...]`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileMetasSelector {
    /// Lookup by absolute remote paths (serialized as form field `target=[...]`).
    Paths(Vec<RemotePath>),
    /// Lookup by 64-bit `fs_id` values (serialized as form field `fsids=[...]`).
    FsIds(Vec<u64>),
}

/// Fetches detailed metadata, `block_list`, thumbnails, and web `dlink` by paths or `fs_id`s.
///
/// Enterprise drives use `/mid_enterprise_v2/api/filemetas` with `app_id` and `cid`.
///
/// Ref: `browserengine.dll @ 0x1805d0340, core.asar @ 94675024`.
///
/// # Responses
///
/// - `0`: Success - returns matching entries in `info[]`.
/// - `-9`: One or more requested paths/IDs were not found.
///
/// # Example
/// ```ignore
/// let metas = client.execute(&fs::FileMetas {
///     selector: fs::FileMetasSelector::FsIds(vec![fs_id]),
///     dlink: true,
///     thumb: true,
///     extra: true,
///     blocks: true,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct FileMetas {
    /// JSON array of paths (`target`) or 64-bit `fs_id` values (`fsids`).
    pub selector: FileMetasSelector,
    /// Include web download link (`dlink`).
    pub dlink: bool,
    /// Include thumbnail URLs.
    pub thumb: bool,
    /// Include extra EXIF/media metadata.
    pub extra: bool,
    /// Include chunk MD5 `block_list`.
    pub blocks: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileMetasResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Detailed metadata records matching the requested `target` paths or `fsids` (`info[]`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub info: Vec<FileMeta>,
}

impl Endpoint for FileMetas {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/filemetas";
    type Response = FileMetasResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_bool("dlink", self.dlink)
            .push_bool("thumb", self.thumb)
            .push_bool("extra", self.extra)
            .push_bool("blocks", self.blocks);
        match &self.selector {
            FileMetasSelector::Paths(paths) => {
                form.push_json("target", paths)?;
            }
            FileMetasSelector::FsIds(ids) => {
                form.push_json("fsids", ids)?;
            }
        }
        Ok(form.into_form())
    }
}

/// Operation type for [`FileManager`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileManagerOpera {
    /// Copy files/folders to a destination directory (`opera=copy`).
    Copy,
    /// Move files/folders to a destination directory (`opera=move`).
    Move,
    /// Rename files/folders in place (`opera=rename`).
    Rename,
    /// Move files/folders to the recycle bin (`opera=delete`).
    Delete,
}

impl FileManagerOpera {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::Move => "move",
            Self::Rename => "rename",
            Self::Delete => "delete",
        }
    }
}

impl fmt::Display for FileManagerOpera {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Typed item in the `filelist` JSON-in-form parameter of [`FileManager`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FileManagerItem {
    /// For `opera=delete`: raw remote POSIX path string.
    DeletePath(RemotePath),
    /// For `opera=rename`: `{ "path": "...", "newname": "..." }`.
    Rename {
        /// Existing remote POSIX path of the file or folder.
        path: RemotePath,
        /// New basename (without leading slash).
        newname: String,
    },
    /// For `opera=copy` / `opera=move`: `{ "path": "...", "dest": "...", "newname": "...", "ondup": "..." }`.
    CopyOrMove {
        /// Existing source remote POSIX path.
        path: RemotePath,
        /// Target destination directory POSIX path.
        dest: RemotePath,
        /// Target basename inside `dest`.
        newname: String,
        /// Optional conflict policy.
        #[serde(skip_serializing_if = "Option::is_none")]
        ondup: Option<OnDup>,
    },
}

/// Executes batch copy, move, rename, or delete operations (`async=2` returns `taskid`).
///
/// When `async=2` returns a `taskid`, poll completion via [`crate::api::share::ShareTaskQuery`].
/// Enterprise drives use `/mid_enterprise_v2/api/filemanager` with `app_id` and `cid`.
///
/// Ref: `browserengine.dll @ 0x1805cdf60, core.asar @ 88246100`.
///
/// # Responses
///
/// - `0`: Operation succeeded (or async task accepted - check `taskid`).
/// - `12`: Batch operation failed for one or more entries (check per-item `info[].errno`).
/// - `-8`: Target filename already exists (`ondup=fail`).
/// - `-9`: Source path not found.
///
/// # Example
/// ```ignore
/// let res = client.execute(&fs::FileManager {
///     opera: fs::FileManagerOpera::Rename,
///     async_mode: AsyncMode::Async,
///     onnest: OnDup::Fail,
///     filelist,
/// }).await?;
/// ```
///
/// # See also
/// - [`crate::api::share::ShareTaskQuery`]
#[derive(Debug, Clone)]
pub struct FileManager {
    /// Batch file operation.
    pub opera: FileManagerOpera,
    /// Execution mode (`Async` returns a pollable `taskid`).
    pub async_mode: AsyncMode,
    /// Optional nested conflict policy (omitted on `rename`/`delete`).
    pub onnest: Option<OnDup>,
    /// JSON array of operation descriptors (`FileManagerItem`).
    pub filelist: Vec<FileManagerItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileManagerResponse {
    /// API status code (`0` = success or async task accepted; `12` = batch partial failure).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Async operation task ID (`taskid`) when `async=2`; poll via [`TaskQuery`].
    #[serde(
        default,
        alias = "task_id",
        deserialize_with = "deserialize_opt_u64_or_string"
    )]
    pub taskid: Option<u64>,
    /// Per-item operation status entries (`path`, `errno`) for synchronous or failed items.
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub info: Vec<serde_json::Value>,
}

impl Endpoint for FileManager {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/filemanager";
    type Response = FileManagerResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("opera", self.opera)
            .push("async", self.async_mode)
            .push_opt("onnest", self.onnest);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("filelist", &self.filelist)?;
        Ok(form.into_form())
    }
}

/// Searches personal drive by UTF-8 keyword (automatically RFC 3986 percent-encoded).
///
/// Enterprise drives use `/mid_enterprise_v2/api/search` with `app_id` and `cid` (without `recursion`).
///
/// Ref: `browserengine.dll @ 0x1805d183e`.
///
/// # Responses
///
/// - `0`: Success - returns matching entries in `list[]` and pagination flag `has_more`.
///
/// # Example
/// ```ignore
/// let hits = client.execute(&fs::SearchFiles {
///     keyword: "test report".into(),
///     dir: Some(RemotePath::new("/My Docs")?),
///     recursion: true,
///     page: 1,
///     num: 50,
///     category: None,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct SearchFiles {
    /// Raw UTF-8 search keyword (percent-encoded as `test%20report`).
    pub keyword: String,
    /// Optional root directory scope (`None` searches entire drive).
    pub dir: Option<RemotePath>,
    /// `1`=search subdirectories, `0`=current dir only.
    pub recursion: bool,
    /// 1-based page number.
    pub page: u32,
    /// Results per page.
    pub num: u32,
    /// Optional category filter (`1..7`).
    pub category: Option<FileCategory>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchFilesResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// `1` if additional search result pages remain, `0` otherwise (`has_more`).
    #[serde(default, deserialize_with = "deserialize_u8_or_string_or_null")]
    pub has_more: u8,
    /// Matching file and directory metadata entries (`list[]`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub list: Vec<FileMeta>,
}

impl Endpoint for SearchFiles {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/search";
    type Response = SearchFilesResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push_bool("recursion", self.recursion)
            .push("key", &self.keyword)
            .push("page", self.page)
            .push("num", self.num)
            .push_opt("dir", self.dir.as_ref())
            .push_opt("category", self.category);
        Ok(query.into_vec())
    }
}

/// Lists personal files by category via the v2 endpoint (`/api/v2/categorylist`).
///
/// Used for the video category (`[1]`); all other categories use `/api/categorylist`.
/// Personal drive only (no enterprise variant).
///
/// Ref: `browserengine.dll @ 0x1818432b8, 0x180494ee0`.
///
/// # Responses
///
/// - `0`: Success - returns matching entries (top-level list or under `data`).
/// - `!= 0`: Request failed (optional `errmsg` provides details).
/// - `4xx/5xx`: Reports `error_code` instead of `errno` in the JSON body.
#[derive(Debug, Clone)]
pub struct CategoryListV2 {
    /// Target file category (`1`=video .. `7`=torrent).
    pub category: FileCategory,
    /// 1-based page number.
    pub page: u32,
    /// Items per page.
    pub num: u32,
    /// Optional parent directory filter.
    pub parent_path: Option<RemotePath>,
    /// Recursive listing flag (`1`).
    pub recursion: bool,
}

/// Nested `data` payload returned by [`CategoryListV2`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryListV2Data {
    /// Optional numeric group/guid identifier.
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub guid: Option<u64>,
    /// Optional opaque pagination marker (`guid_info`).
    #[serde(default)]
    pub guid_info: Option<String>,
    /// Category file entries (`data.info[]`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub info: Vec<FileMeta>,
    /// Additional nested response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload returned by [`CategoryListV2`].
///
/// `browserengine.dll @ 0x180494ee0` (`FileListProcessor::process_request_complete`) reads `info`
/// at the top level and falls back to `data.info`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryListV2Response {
    /// API status code (`0` = success).
    #[serde(
        default,
        alias = "error_code",
        deserialize_with = "deserialize_i64_or_string"
    )]
    pub errno: i64,
    /// Nested category payload returned by live `/api/v2/categorylist`.
    #[serde(default)]
    pub data: Option<CategoryListV2Data>,
    /// Top-level fallback category entries (`info[]`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub info: Vec<FileMeta>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl CategoryListV2Response {
    /// Return the effective category entries from `data.info` (when non-empty) or top-level `info`.
    pub fn items(&self) -> &[FileMeta] {
        if let Some(ref data) = self.data
            && !data.info.is_empty()
        {
            &data.info
        } else {
            &self.info
        }
    }
}

impl Endpoint for CategoryListV2 {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/v2/categorylist";
    type Response = CategoryListV2Response;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("category", self.category)
            .push("page", self.page)
            .push("num", self.num)
            .push_opt("parent_path", self.parent_path.as_ref())
            .push_bool("recursion", self.recursion);
        Ok(query.into_vec())
    }
}

/// Polls an async personal file-operation task (`/api/taskquery`).
///
/// Enterprise drives use `/mid_enterprise_v2/api/taskquery` with `app_id` and `cid`.
///
/// Ref: `browserengine.dll @ 0x181845b80, 0x1804ba3b0`.
///
/// # Responses
///
/// - `0`: Success - returns async task status payload.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct TaskQuery {
    /// Async operation task ID (`taskid`).
    pub taskid: u64,
    /// Optional subsystem application ID (`250528` personal).
    pub app_id: Option<AppId>,
}

impl Endpoint for TaskQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/taskquery";
    type Response = crate::api::share::ShareTaskQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("taskid", self.taskid)
            .push_opt("app_id", self.app_id);
        Ok(query.into_vec())
    }
}

/// Single file entry submitted to [`FileAppealAdd`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileAppealItem {
    /// Remote POSIX path of the blocked file.
    pub path: RemotePath,
    /// 32-char lowercase hex MD5 of the file.
    pub md5: HexMd5Lower,
    /// 64-bit unique file ID (`fs_id`).
    pub fs_id: u64,
    /// File category code (`1`=video, `2`=audio, `3`=image, `4`=doc, `5`=app, `6`=other, `7`=bt).
    pub category: u8,
}

/// Submits a ban/review appeal for blocked files (`appeal_channel=vip_clear_file`).
///
/// `files_info` must be non-empty.
///
/// Ref: `browserengine.dll @ 0x180d53380, 0x180d53dd0`.
///
/// # Responses
///
/// - `0`: Appeal accepted - returns per-file status details in `errno_file`.
/// - `!= 0`: Request failed.
/// - `4xx/5xx`: Reports `error_code` instead of `errno` in the JSON body.
#[derive(Debug, Clone)]
pub struct FileAppealAdd {
    /// JSON array of `{ path, md5, fs_id, category }` file descriptors (`files_info`).
    pub files_info: Vec<FileAppealItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileAppealAddResponse {
    /// API status code (`0` = appeal submitted).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Per-file appeal submission error details (`errno_file`).
    #[serde(default)]
    pub errno_file: Option<serde_json::Value>,
    /// Additional appeal status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FileAppealAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/fileappeal/add";
    type Response = FileAppealAddResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("appeal_channel", "vip_clear_file")
            .push_json("files_info", &self.files_info)?;
        Ok(form.into_form())
    }
}

/// Lists files matching a [`FileCategory`] (`1`=video, `2`=audio, `3`=image, `4`=doc,
/// `5`=app, `6`=other, `7`=bt).
///
/// Handles personal non-video categories; video (`[1]`) uses [`CategoryListV2`].
///
/// Ref: `core.asar @ 78730300`.
///
/// # Responses
///
/// - `0`: Success - returns category entries in `info[]`.
///
/// # Example
/// ```ignore
/// let vids = client.execute(&fs::CategoryList {
///     category: FileCategory::Video,
///     parent_path: RemotePath::root(),
///     recursion: true,
///     page: 1,
///     num: 100,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct CategoryList {
    /// Category enum `1..7`.
    pub category: FileCategory,
    /// Root directory to filter.
    pub parent_path: RemotePath,
    /// Search recursively.
    pub recursion: bool,
    /// 1-based page.
    pub page: u32,
    /// Page size.
    pub num: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryListResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// File entries matching the requested [`crate::types::FileCategory`] (`info[]`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub info: Vec<FileMeta>,
}

impl Endpoint for CategoryList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/categorylist";
    type Response = CategoryListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("category", self.category)
            .push("parent_path", &self.parent_path)
            .push_bool("recursion", self.recursion)
            .push("page", self.page)
            .push("num", self.num);
        Ok(query.into_vec())
    }
}

/// Returns total, used, and free Netdisk storage bytes.
///
/// Enterprise drives use `/mid_enterprise_v2/api/quota` with `app_id` and `cid`.
///
/// Ref: `browserengine.dll @ 0x181845c20`.
///
/// # Responses
///
/// - `0`: Success - returns `total`, `used`, `free`, and `expire`.
/// - `-6`: Authentication failed.
///
/// # Example
/// ```ignore
/// let q = client.execute(&fs::Quota::default()).await?;
/// ```
#[derive(Debug, Clone)]
pub struct Quota {
    /// Compute free space (`checkfree=1`).
    pub check_free: bool,
    /// Check expiring quota (`checkexpire=1`).
    pub check_expire: bool,
}

impl Default for Quota {
    fn default() -> Self {
        Self {
            check_free: true,
            check_expire: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QuotaResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Total allocated storage quota in bytes (`total`).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub total: u64,
    /// Currently used storage in bytes (`used`).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub used: u64,
    /// Remaining free storage in bytes (`free`, returned when `checkfree=1`).
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub free: Option<u64>,
    /// `true` if promotional/VIP bonus quota is expiring within 7 days (`checkexpire=1`).
    #[serde(default, deserialize_with = "deserialize_bool_or_int_or_null")]
    pub expire: bool,
}

impl Endpoint for Quota {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/quota";
    type Response = QuotaResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push_bool("checkfree", self.check_free)
            .push_bool("checkexpire", self.check_expire);
        Ok(query.into_vec())
    }
}

/// Directory scope entry inside the JSON body of [`UniSearch`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniSearchDirScope {
    /// Scoped remote directory POSIX path (`path`).
    pub path: RemotePath,
    /// Directory owner's 64-bit Baidu user ID (`uk`).
    pub uk: u64,
    /// Whether to search all private directories (`private_all`, `false` when scoped to `path`).
    pub private_all: bool,
}

/// Desktop comprehensive search across personal/enterprise files and AI index.
///
/// Sends `POST /api/unisearch` with `Content-Type: application/json`.
/// `auto` indicates whether `search_type` is supplied (`1` if present, `0` otherwise).
/// The JSON body sends `is_share` (default `false`) and optional `dirs` scopes.
///
/// Ref: `browserengine.dll @ 0x1804a6d90, 0x1804a6ad0, 0x1804a68e0`.
///
/// # Responses
///
/// - `0`: Success - returns matching entries and pagination metadata.
///
/// # Example
/// ```ignore
/// let res = client.execute(&fs::UniSearch {
///     query: "quarterly plan".into(),
///     cid: "0".into(),
///     auto: 1,
///     app_id: AppId::Personal,
///     dir: None,
///     category: None,
///     dirs: None,
///     is_share: false,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct UniSearch {
    /// UTF-8 search query.
    pub query: String,
    /// `0` for personal or organization `cid`.
    pub cid: String,
    /// Whether `search_type` is supplied (`1` when supplied, `0` otherwise).
    pub auto: u8,
    /// Personal or Enterprise `app_id`.
    pub app_id: AppId,
    /// Optional directory filter.
    pub dir: Option<RemotePath>,
    /// Optional category filter.
    pub category: Option<FileCategory>,
    /// Optional scoped directory filters (`dirs` JSON array in request body).
    pub dirs: Option<Vec<UniSearchDirScope>>,
    /// Whether to include shared files in search results (`is_share` JSON body field; defaults to `false`).
    pub is_share: bool,
}

/// Response returned by [`UniSearch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UniSearchResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Matching file and directory entries returned by unified search.
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Whether additional search result pages exist (`0` or `1`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional search metadata and facet fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for UniSearch {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/unisearch";
    type Response = UniSearchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("query", &self.query)
            .push("cid", &self.cid)
            .push("auto", self.auto)
            .push("app_id", self.app_id)
            .push("stream", 0)
            .push("scene", "mainsearch_aisearch_comprehensive")
            .push_opt("dir", self.dir.as_ref())
            .push_opt("category", self.category);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut obj = serde_json::Map::new();
        if let Some(ref dirs) = self.dirs {
            obj.insert("dirs".into(), serde_json::to_value(dirs)?);
        }
        obj.insert("is_share".into(), serde_json::Value::Bool(self.is_share));
        Ok(RequestBody::Json(serde_json::Value::Object(obj)))
    }
}

/// Prefetches resource metadata/edge cache (`/api/resource/prefetch`).
///
/// This endpoint is not FSC-signed.
///
/// Ref: `browserengine.dll @ 0x1802ff850`.
///
/// # Responses
///
/// - `0`: Success - prefetch accepted.
///
/// # Example
/// ```ignore
/// let res = client.execute(&fs::ResourcePrefetch {
///     payload: serde_json::json!({}),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct ResourcePrefetch {
    /// JSON prefetch request payload.
    pub payload: serde_json::Value,
}

impl Endpoint for ResourcePrefetch {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/resource/prefetch";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(self.payload.clone()))
    }
}

/// File entry descriptor submitted inside `param.list[]` of [`FsCheckRepeated`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsCheckRepeatedItem {
    /// Target absolute remote POSIX path inside the enterprise drive (`path`).
    pub path: RemotePath,
    /// `1` if the entry is a directory, `0` if a regular file (`isdir`).
    pub isdir: u8,
    /// Local filesystem source path on the desktop client (`user_path`).
    pub user_path: String,
    /// Optional platform bookmark string (`bookmark`, empty string when unused).
    pub bookmark: String,
}

/// Checks whether candidate local upload paths collide with existing enterprise files (`/api/checkrepeated`).
///
/// Desktop callers send `POST /api/checkrepeated?cid=<cid>` with form field
/// `param={"list":[...]}`.
///
/// Ref: `core.asar:renderer.js#m738071, core.asar:1192.js#m121245`.
///
/// # Responses
///
/// - `0`: Success - returns `data.repeated_count` and `data.repeated_list[]`.
#[derive(Debug, Clone)]
pub struct FsCheckRepeated {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Candidate upload entries serialized under `param.list`.
    pub list: Vec<FsCheckRepeatedItem>,
}

/// Nested payload returned inside `data` by [`FsCheckRepeated`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsCheckRepeatedData {
    /// Number of colliding entries detected (`repeated_count`).
    #[serde(default)]
    pub repeated_count: u64,
    /// Colliding entry descriptors (`repeated_list[]`).
    #[serde(default)]
    pub repeated_list: Vec<serde_json::Value>,
    /// Additional duplicate-check payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`FsCheckRepeated`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsCheckRepeatedResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Duplicate-check result payload (`data`).
    #[serde(default)]
    pub data: Option<FsCheckRepeatedData>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsCheckRepeated {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/checkrepeated";
    type Response = FsCheckRepeatedResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        let param = serde_json::json!({ "list": self.list });
        form.push("param", param.to_string());
        Ok(form.into_form())
    }
}

/// Directory path descriptor submitted inside `list[]` of [`FsDirSize`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsDirSizePathItem {
    /// Absolute remote POSIX directory path (`path`).
    pub path: RemotePath,
}

/// Starts asynchronous directory-size calculation (`/api/dirsize`).
///
/// Enterprise drives call `/mid_enterprise_v2/api/dirsize` with the same query shape
/// (`async=2`, `list=[{"path":"..."}]`) and poll completion via [`TaskQuery`] /
/// `enterprise::EnterpriseTaskQuery`.
///
/// Ref: `core.asar:main.js @ 72162, core.asar:renderer.js#m370998`.
///
/// # Responses
///
/// - `0`: Success - returns async `taskid` for polling.
#[derive(Debug, Clone)]
pub struct FsDirSize {
    /// Execution mode (`async`, desktop client passes `AsyncMode::Async` = `2`).
    pub async_mode: AsyncMode,
    /// Target directory descriptors serialized as JSON array `list`.
    pub list: Vec<FsDirSizePathItem>,
}

/// Response returned by [`FsDirSize`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsDirSizeResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Asynchronous calculation task ID (`taskid`).
    #[serde(default)]
    pub taskid: Option<u64>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsDirSize {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/dirsize";
    type Response = FsDirSizeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("async", self.async_mode)
            .push_json("list", &self.list)?;
        Ok(query.into_vec())
    }
}

/// Online document export status endpoint registered in the desktop URL table (`/api/docol/exportstatus`).
///
/// No active call site was observed in `core.asar` or `video_player.asar`; only the URL mapping
/// and `GET` verb are cataloged.
///
/// Ref: `core.asar:main.js @ 73241, video_player.asar:main.js @ 97962`.
///
/// # Responses
///
/// - `0`: Success - export status payload returned in flattened `extra`.
#[derive(Debug, Clone, Default)]
pub struct FsDocolExportStatus;

/// Response returned by [`FsDocolExportStatus`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsDocolExportStatusResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Additional unmodeled export status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsDocolExportStatus {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/docol/exportstatus";
    type Response = FsDocolExportStatusResponse;
}

/// Controls an in-flight directory-tree export job (`/api/exportop`).
///
/// Observed desktop caller sends `op="stop"` with `export_id` to abort an export task.
///
/// Ref: `core.asar:main.js @ 69161, core.asar:2842.js @ 3217980`.
///
/// # Responses
///
/// - `0`: Success - operation accepted.
#[derive(Debug, Clone)]
pub struct FsExportOp {
    /// Export control operation (observed value: `"stop"`).
    pub op: String,
    /// Target export job identifier (`export_id`).
    pub export_id: String,
}

/// Response returned by [`FsExportOp`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsExportOpResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsExportOp {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/exportop";
    type Response = FsExportOpResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("op", &self.op).push("export_id", &self.export_id);
        Ok(form.into_form())
    }
}

/// Polls status and percentage progress for a directory-tree export job (`/api/exportstatus`).
///
/// Ref: `core.asar:main.js @ 69116, core.asar:2842.js @ 3215712`.
///
/// # Responses
///
/// - `0`: Success - `data.status` is `0` (running), `1` (done, with `data.file`), or `2` (failed).
#[derive(Debug, Clone)]
pub struct FsExportStatus {
    /// Export job identifier (`export_id`).
    pub export_id: String,
}

/// Nested status object returned inside `data` by [`FsExportStatus`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsExportStatusData {
    /// Export job state (`0`=in progress, `1`=succeeded, `2`=failed).
    #[serde(default)]
    pub status: Option<i64>,
    /// Export completion percentage (`0..=100`).
    #[serde(default)]
    pub process: Option<f64>,
    /// Output file descriptor returned when `status=1` (includes `parent_path`).
    #[serde(default)]
    pub file: Option<serde_json::Value>,
    /// Additional export job metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`FsExportStatus`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsExportStatusResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Export job status payload (`data`).
    #[serde(default)]
    pub data: Option<FsExportStatusData>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsExportStatus {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/exportstatus";
    type Response = FsExportStatusResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("export_id", &self.export_id);
        Ok(query.into_vec())
    }
}

/// Queries task progress in the enterprise/file task list (`/api/file/tasklist`).
///
/// Ref: `core.asar:renderer.js#m827167, core.asar:9899.js @ 906552`.
///
/// # Responses
///
/// - `0`: Success - returns `data.task_list[]` entries with `status` (`running`/`success`/`failed`) and `progress`.
#[derive(Debug, Clone)]
pub struct FsFileTaskList {
    /// Target task identifier (`taskid`).
    pub taskid: String,
    /// Optional enterprise organization ID (`cid`).
    pub cid: Option<String>,
}

/// Task entry returned inside `data.task_list[]` of [`FsFileTaskList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsFileTaskItem {
    /// Task state string (`"running"`, `"success"`, or `"failed"`).
    #[serde(default)]
    pub status: Option<String>,
    /// Completion progress percentage (`progress`).
    #[serde(default)]
    pub progress: Option<f64>,
    /// Additional task metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested payload returned inside `data` by [`FsFileTaskList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsFileTaskListData {
    /// Matching task entries (`task_list[]`).
    #[serde(default)]
    pub task_list: Vec<FsFileTaskItem>,
    /// Additional task-list wrapper fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`FsFileTaskList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsFileTaskListResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Optional server-provided error/display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Task-list payload (`data`).
    #[serde(default)]
    pub data: Option<FsFileTaskListData>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsFileTaskList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/file/tasklist";
    type Response = FsFileTaskListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("taskid", &self.taskid)
            .push_opt("cid", self.cid.as_deref());
        Ok(query.into_vec())
    }
}

/// Lists files filtered by user action type (`/api/filesgetbyaction`).
///
/// The desktop caller in `core.asar:1930.js` prefixes this route with `/mid_enterprise_v2`.
///
/// Ref: `core.asar:1930.js @ 12769, 73952`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]` and pagination flag `has_more`.
#[derive(Debug, Clone)]
pub struct FsFilesGetByAction {
    /// Action filter code (`action_type`, observed value: `1`).
    pub action_type: u32,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Page size (`num`, observed value: `50`).
    pub num: u32,
}

/// Response returned by [`FsFilesGetByAction`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsFilesGetByActionResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Matching file records (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Whether additional result pages exist (`has_more`, bool or `0`/`1`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsFilesGetByAction {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/filesgetbyaction";
    type Response = FsFilesGetByActionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("action_type", self.action_type)
            .push("page", self.page)
            .push("num", self.num);
        Ok(query.into_vec())
    }
}

/// Full-text document content search (`/api/fullsearch`).
///
/// Enterprise callers in `core.asar` prefix this route with `/mid_enterprise_v2` and force
/// `is_all=1`.
///
/// Ref: `core.asar:renderer.js @ 8405793, core.asar:1857.js#m22005, core.asar:6780.js @ 375431`.
///
/// # Responses
///
/// - `0`: Success - returns matching entries in `list[]`.
#[derive(Debug, Clone)]
pub struct FsFullSearch {
    /// Include all scopes flag (`is_all`, default `1`).
    pub is_all: u8,
    /// Search keyword (`key`).
    pub key: String,
    /// Optional duplicate query string sent alongside `key` (`query`).
    pub query: Option<String>,
    /// Optional file category filter (`category`).
    pub category: Option<FileCategory>,
    /// Optional root directory filter (`path`).
    pub path: Option<RemotePath>,
    /// Optional 1-based page number (`page`).
    pub page: Option<u32>,
    /// Optional page size (`num`).
    pub num: Option<u32>,
    /// Optional tag filter ID (`tag_id`).
    pub tag_id: Option<u64>,
    /// Optional start Unix timestamp filter (`start_time`).
    pub start_time: Option<u64>,
    /// Optional end Unix timestamp filter (`end_time`).
    pub end_time: Option<u64>,
}

/// Response returned by [`FsFullSearch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsFullSearchResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Matching full-text search entries (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional search metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsFullSearch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/fullsearch";
    type Response = FsFullSearchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("is_all", self.is_all)
            .push("key", &self.key)
            .push_opt("query", self.query.as_deref())
            .push_opt("category", self.category)
            .push_opt("path", self.path.as_ref())
            .push_opt("page", self.page)
            .push_opt("num", self.num)
            .push_opt("tag_id", self.tag_id)
            .push_opt("start_time", self.start_time)
            .push_opt("end_time", self.end_time);
        Ok(query.into_vec())
    }
}

/// Lists adjacent images for `BaiduNetdiskImageViewer.exe` (`/api/picviewlist`).
///
/// Native binary `sub_14007E9B0` issues `POST` (not `GET`) with fixed query params
/// `desc=1&order=time`, pagination/cursor-count query params, and form field `path`.
///
/// Ref: `BaiduNetdiskImageViewer.exe @ 0x14007e9b0`.
///
/// # Responses
///
/// - `0`: Success - image viewer pagination payload returned in flattened `extra`.
#[derive(Debug, Clone)]
pub struct FsPicViewList {
    /// Target directory or anchor image remote POSIX path (form field `path`).
    pub path: RemotePath,
    /// Page index (`page`).
    pub page: u32,
    /// Maximum entries per page (`limit`).
    pub limit: u32,
    /// Accumulated count parameter A (`total_a`).
    pub total_a: u32,
    /// Accumulated count parameter B (`total_b`).
    pub total_b: u32,
    /// Pagination direction / has-more type flag (`hsmore_type`).
    pub hsmore_type: u32,
}

/// Response returned by [`FsPicViewList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsPicViewListResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Additional viewer list response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsPicViewList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/picviewlist";
    type Response = FsPicViewListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("desc", 1)
            .push("order", "time")
            .push("page", self.page)
            .push("limit", self.limit)
            .push("total_a", self.total_a)
            .push("total_b", self.total_b)
            .push("hsmore_type", self.hsmore_type);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path);
        Ok(form.into_form())
    }
}

/// Lists historical revisions for a personal drive file (`/api/revision/list`).
///
/// Desktop caller (`mod229601._B`) passes `desc=1`, `app_id=250528`, and `clienttype=8`.
///
/// Ref: `core.asar:main.js @ 73349, core.asar:renderer.js#m229601, core.asar:2842.js @ 3324550`.
///
/// # Responses
///
/// - `0`: Success - returns revision entries in `data.list[]`.
#[derive(Debug, Clone)]
pub struct RevisionList {
    /// Target file remote POSIX path (`path`).
    pub path: RemotePath,
    /// Sort descending by revision timestamp (`desc=1`).
    pub desc: bool,
    /// Application ID (`app_id`, desktop uses `AppId::Personal` = `250528`).
    pub app_id: AppId,
    /// Desktop client type code (`clienttype`, observed value: `8`).
    pub clienttype: u32,
}

/// Nested payload returned inside `data` by [`RevisionList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RevisionListData {
    /// Historical file revision records (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional revision-list wrapper fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`RevisionList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RevisionListResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Revision-list payload (`data`).
    #[serde(default)]
    pub data: Option<RevisionListData>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RevisionList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/revision/list";
    type Response = RevisionListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("path", &self.path)
            .push_bool("desc", self.desc)
            .push("app_id", self.app_id)
            .push("clienttype", self.clienttype);
        Ok(query.into_vec())
    }
}

/// Reverts a personal drive file to a prior revision (`/api/revision/revert`).
///
/// Desktop caller (`mod229601.tw` / `6189.js`) uses `POST` (not `GET`) with form fields
/// `path`, `revision`, `type` (`2`), and `dir` (parent directory of `path`).
///
/// Ref: `core.asar:main.js @ 73396, core.asar:renderer.js#m229601, core.asar:6189.js @ 88182`.
///
/// # Responses
///
/// - `0`: Success - file reverted to requested revision.
#[derive(Debug, Clone)]
pub struct RevisionRevert {
    /// Target file remote POSIX path (`path`).
    pub path: RemotePath,
    /// Revision identifier from [`RevisionList`] (`revision`).
    pub revision: String,
    /// Revert mode code (`type`, observed value: `2`).
    pub revert_type: u32,
    /// Parent directory POSIX path (`dir`).
    pub dir: RemotePath,
}

/// Response returned by [`RevisionRevert`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RevisionRevertResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RevisionRevert {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/revision/revert";
    type Response = RevisionRevertResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("revision", &self.revision)
            .push("type", self.revert_type)
            .push("dir", &self.dir);
        Ok(form.into_form())
    }
}

/// Lookup method selector for [`FsTagGet`] (`mod702616`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum FsTagGetMethod {
    /// Match files by MD5 digest (`method=1`).
    #[default]
    Md5 = 1,
    /// Match files by remote path (`method=2`).
    Path = 2,
}

/// File entry inside the JSON `file_list[]` array of [`FsTagGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsTagGetFileItem {
    /// 64-bit unique file ID (`fs_id`).
    pub fs_id: u64,
    /// `1` if directory, `0` if regular file (`isdir`).
    pub isdir: u8,
    /// Optional 32-char lowercase hex MD5 digest (used when `method=1`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub md5: Option<HexMd5Lower>,
    /// Optional remote POSIX path (used when `method=2`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<RemotePath>,
}

/// Retrieves AI/scene classification tags for one or more files (`/api/tag/get`).
///
/// Desktop caller (`mod56541.Wg`) passes `nodecodeURIComponent: true`, sending a JSON body via
/// `POST` with `file_list`, `method` (`1`=MD5, `2`=PATH), `realtime=1`, and `from="ai_moment_pc"`.
///
/// Ref: `core.asar:main.js @ 74034, core.asar:renderer.js#m56541, core.asar:8642.js @ 1458020`.
///
/// # Responses
///
/// - `0`: Success - returns `data.classify_info[]`.
#[derive(Debug, Clone)]
pub struct FsTagGet {
    /// Files to classify (`file_list[]`).
    pub file_list: Vec<FsTagGetFileItem>,
    /// Lookup method (`1`=MD5, `2`=PATH).
    pub method: FsTagGetMethod,
    /// Real-time classification flag (`realtime`, observed value: `1`).
    pub realtime: u8,
    /// Source scene identifier (`from`, observed value: `"ai_moment_pc"`).
    pub from: String,
}

/// Nested payload returned inside `data` by [`FsTagGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsTagGetData {
    /// Per-file classification tag entries (`classify_info[]`).
    #[serde(default)]
    pub classify_info: Vec<serde_json::Value>,
    /// Additional tag payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`FsTagGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsTagGetResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Tag classification payload (`data`).
    #[serde(default)]
    pub data: Option<FsTagGetData>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsTagGet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/tag/get";
    type Response = FsTagGetResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "file_list": self.file_list,
            "method": self.method as u8,
            "realtime": self.realtime,
            "from": self.from,
        })))
    }
}

/// Extracts files from a personal-drive archive (`/api/zipfile/copy`).
///
/// Desktop callers (`5212.js`, `8697.js`) issue `POST` (not `GET`) with form fields
/// `size=0`, `isdir=1`, `block_list=[]`, and `method=post` alongside archive parameters.
///
/// Ref: `core.asar:main.js @ 69436, core.asar:5212.js @ 43265, core.asar:8697.js @ 55171`.
///
/// # Responses
///
/// - `0`: Success - extraction completed or async `taskid` returned.
/// - `31180`: Archive requires a password (`passwd`).
/// - `3010` / `3011`: Insufficient quota / extraction limit error.
#[derive(Debug, Clone)]
pub struct ZipFileCopy {
    /// Archive remote POSIX path (`path`).
    pub path: RemotePath,
    /// Path inside the archive to extract (`subpath`).
    pub subpath: String,
    /// Destination directory remote POSIX path (`topath`).
    pub topath: String,
    /// Extraction operation type (`type`).
    pub extract_type: String,
    /// Optional organization ID (`cid`; `"0"` or `None` for personal drive).
    pub cid: Option<String>,
    /// Optional archive password (`passwd`).
    pub passwd: Option<String>,
}

/// Response returned by [`ZipFileCopy`] and [`ZipFileEnterpriseCopy`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ZipFileCopyResponse {
    /// API status code (`0` = success; `31180` = password required).
    #[serde(default)]
    pub errno: i64,
    /// Optional async extraction task ID (`taskid`).
    #[serde(default)]
    pub taskid: Option<u64>,
    /// Additional archive extraction fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ZipFileCopy {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/zipfile/copy";
    type Response = ZipFileCopyResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("subpath", &self.subpath)
            .push("topath", &self.topath)
            .push("type", &self.extract_type)
            .push_opt("cid", self.cid.as_deref())
            .push_opt("passwd", self.passwd.as_deref())
            .push("size", 0)
            .push("isdir", 1)
            .push("block_list", "[]")
            .push("method", "post");
        Ok(form.into_form())
    }
}

/// Lists entries inside a personal-drive archive (`/api/zipfile/list`).
///
/// Ref: `core.asar:main.js @ 69391, core.asar:5212.js @ 46129, core.asar:8697.js @ 56003`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]` and `total`, or `taskid` when indexing asynchronously.
/// - `31180`: Archive requires a password (`passwd`).
/// - `31189` / `31195`: Archive is corrupted.
#[derive(Debug, Clone)]
pub struct ZipFileList {
    /// Archive remote POSIX path (`path`).
    pub path: RemotePath,
    /// Directory path inside the archive (`subpath`, `"/"` for root).
    pub subpath: String,
    /// Optional 0-based entry offset (`start`).
    pub start: Option<u32>,
    /// Optional maximum entries per page (`limit`).
    pub limit: Option<u32>,
    /// Optional organization ID (`cid`; `"0"` or `None` for personal drive).
    pub cid: Option<String>,
    /// Optional archive password (`passwd`).
    pub passwd: Option<String>,
}

/// Response returned by [`ZipFileList`] and [`ZipFileEnterpriseList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ZipFileListResponse {
    /// API status code (`0` = success; `31180` = password required; `31189`/`31195` = corrupt).
    #[serde(default)]
    pub errno: i64,
    /// Optional async indexing task ID (`taskid`).
    #[serde(default)]
    pub taskid: Option<u64>,
    /// Archive member entries (`list[]`, containing `file_name`, `size`, `isdir`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Total number of archive entries at `subpath` (`total`).
    #[serde(default)]
    pub total: Option<u64>,
    /// Additional archive listing fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ZipFileList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/zipfile/list";
    type Response = ZipFileListResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("subpath", &self.subpath)
            .push_opt("start", self.start)
            .push_opt("limit", self.limit)
            .push_opt("cid", self.cid.as_deref())
            .push_opt("passwd", self.passwd.as_deref())
            .push("size", 0)
            .push("isdir", 1)
            .push("block_list", "[]")
            .push("method", "post");
        Ok(form.into_form())
    }
}

/// Response returned by [`RecycleEnterpriseDelete`] and [`RecycleEnterpriseRestore`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecycleEnterpriseTaskResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Optional server-provided display message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Optional asynchronous task identifier (`taskid`).
    #[serde(default)]
    pub taskid: Option<u64>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Permanently deletes selected items from the enterprise recycle bin (`/mid_enterprise_v2/api/recycle/delete`).
///
/// Ref: `core.asar:renderer.js @ 8408415, core.asar:8122.js @ 213365`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Failure (see `show_msg`).
#[derive(Debug, Clone)]
pub struct RecycleEnterpriseDelete {
    /// JSON array of `fs_id` values to delete permanently (`fidlist`).
    pub fidlist: Vec<u64>,
    /// Execution mode (`async`, desktop caller passes `AsyncMode::Adaptive` = `1`).
    pub async_mode: AsyncMode,
    /// CSRF session token (`bdstoken`).
    pub bdstoken: String,
}

impl Endpoint for RecycleEnterpriseDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/recycle/delete";
    type Response = RecycleEnterpriseTaskResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fidlist", &self.fidlist)?
            .push("async", self.async_mode)
            .push("bdstoken", &self.bdstoken);
        Ok(form.into_form())
    }
}

/// Restores selected items from the enterprise recycle bin (`/mid_enterprise_v2/api/recycle/restore`).
///
/// Ref: `core.asar:renderer.js @ 8409224, core.asar:8122.js @ 212571`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Failure (see `show_msg`).
#[derive(Debug, Clone)]
pub struct RecycleEnterpriseRestore {
    /// JSON array of `fs_id` values to restore (`fidlist`).
    pub fidlist: Vec<u64>,
    /// Execution mode (`async`, desktop caller passes `AsyncMode::Adaptive` = `1`).
    pub async_mode: AsyncMode,
    /// CSRF session token (`bdstoken`).
    pub bdstoken: String,
}

impl Endpoint for RecycleEnterpriseRestore {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/recycle/restore";
    type Response = RecycleEnterpriseTaskResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fidlist", &self.fidlist)?
            .push("async", self.async_mode)
            .push("bdstoken", &self.bdstoken);
        Ok(form.into_form())
    }
}

/// Searches deleted items in the enterprise recycle bin (`/mid_enterprise_v2/api/recycle/search`).
///
/// Ref: `core.asar:renderer.js @ 8406737, core.asar:8122.js @ 204780`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]`, `truncated`, and `can_complete_delete`.
#[derive(Debug, Clone)]
pub struct RecycleEnterpriseSearch {
    /// Search keyword (`key`).
    pub key: String,
    /// Recycle bin scope (`table_type`: `0`=self, `1`=group, `2`=all members, `3`=default).
    pub table_type: u8,
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Response returned by [`RecycleEnterpriseSearch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecycleEnterpriseSearchResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Matching recycle bin entries (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// `1` if search results were truncated by the backend (`truncated`).
    #[serde(default)]
    pub truncated: Option<u8>,
    /// Whether the caller may permanently delete items (`can_complete_delete`).
    #[serde(default)]
    pub can_complete_delete: Option<bool>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RecycleEnterpriseSearch {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/recycle/search";
    type Response = RecycleEnterpriseSearchResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("key", &self.key)
            .push("table_type", self.table_type)
            .push("cid", &self.cid);
        Ok(form.into_form())
    }
}

/// Extracts files from an enterprise-drive archive (`/mid_enterprise_v2/api/zipfile/copy`).
///
/// Ref: `core.asar:main.js @ 70720, core.asar:5212.js @ 43265, core.asar:8697.js @ 55171`.
///
/// # Responses
///
/// - `0`: Success - extraction completed or async `taskid` returned.
/// - `31180`: Archive requires a password (`passwd`).
#[derive(Debug, Clone)]
pub struct ZipFileEnterpriseCopy {
    /// Archive remote POSIX path (`path`).
    pub path: RemotePath,
    /// Path inside the archive to extract (`subpath`).
    pub subpath: String,
    /// Destination directory remote POSIX path (`topath`).
    pub topath: String,
    /// Extraction operation type (`type`).
    pub extract_type: String,
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Optional archive password (`passwd`).
    pub passwd: Option<String>,
}

impl Endpoint for ZipFileEnterpriseCopy {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/zipfile/copy";
    type Response = ZipFileCopyResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("subpath", &self.subpath)
            .push("topath", &self.topath)
            .push("type", &self.extract_type)
            .push("cid", &self.cid)
            .push_opt("passwd", self.passwd.as_deref())
            .push("size", 0)
            .push("isdir", 1)
            .push("block_list", "[]")
            .push("method", "post");
        Ok(form.into_form())
    }
}

/// Lists entries inside an enterprise-drive archive (`/mid_enterprise_v2/api/zipfile/list`).
///
/// Ref: `core.asar:main.js @ 70656, core.asar:5212.js @ 46129, core.asar:8697.js @ 56003`.
///
/// # Responses
///
/// - `0`: Success - returns `list[]` and `total`, or `taskid` when indexing asynchronously.
/// - `31180`: Archive requires a password (`passwd`).
/// - `31189` / `31195`: Archive is corrupted.
#[derive(Debug, Clone)]
pub struct ZipFileEnterpriseList {
    /// Archive remote POSIX path (`path`).
    pub path: RemotePath,
    /// Directory path inside the archive (`subpath`, `"/"` for root).
    pub subpath: String,
    /// Optional 0-based entry offset (`start`).
    pub start: Option<u32>,
    /// Optional maximum entries per page (`limit`).
    pub limit: Option<u32>,
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Optional archive password (`passwd`).
    pub passwd: Option<String>,
}

impl Endpoint for ZipFileEnterpriseList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/zipfile/list";
    type Response = ZipFileListResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("subpath", &self.subpath)
            .push_opt("start", self.start)
            .push_opt("limit", self.limit)
            .push("cid", &self.cid)
            .push_opt("passwd", self.passwd.as_deref())
            .push("size", 0)
            .push("isdir", 1)
            .push("block_list", "[]")
            .push("method", "post");
        Ok(form.into_form())
    }
}

/// Polls an async shared-space (`mid_mucw`) file-operation task (`/mid_mucw/api/taskquery`).
///
/// Ref: `core.asar:renderer.js @ 6300482, core.asar:1857.js#m606583`.
///
/// # Responses
///
/// - `0`: Success - check `task_errno`, `status`, and `progress`.
#[derive(Debug, Clone)]
pub struct FsMucwTaskQuery {
    /// Async task ID (`taskid`).
    pub taskid: u64,
    /// Shared space ID (`sharedSpaceId`).
    pub shared_space_id: String,
    /// Optional OSTP shared-space app ID (`app_id`).
    pub app_id: Option<AppId>,
}

/// Response returned by [`FsMucwTaskQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsMucwTaskQueryResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Underlying async task error code (`task_errno`).
    #[serde(default)]
    pub task_errno: Option<i64>,
    /// Async task status string (`status`, e.g. `"success"`, `"failed"`).
    #[serde(default)]
    pub status: Option<String>,
    /// Optional completion percentage (`progress`).
    #[serde(default)]
    pub progress: Option<f64>,
    /// Additional shared-space task fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsMucwTaskQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/taskquery";
    type Response = FsMucwTaskQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("taskid", self.taskid)
            .push("sharedSpaceId", &self.shared_space_id)
            .push_opt("app_id", self.app_id);
        Ok(query.into_vec())
    }
}

/// Fetches the v2 recent access record feed (`/recent/listv2`).
///
/// Desktop callers (`2842.js` and `renderer.js`) pass either the full signed recent-card query
/// or `{ start, limit }` for smart-search recommendations.
///
/// Ref: `core.asar:main.js @ 72823, core.asar:renderer.js#m229601, core.asar:2842.js @ 2963301`.
///
/// # Responses
///
/// - `0`: Success - returns recent access records in `list[]`.
#[derive(Debug, Clone)]
pub struct FsRecentListV2 {
    /// Maximum records per request (`limit`).
    pub limit: u32,
    /// Optional 0-based start offset (`start`).
    pub start: Option<u32>,
    /// Optional page-size parameter (`pageSize`).
    pub page_size: Option<u32>,
    /// Optional direct-access filter flag (`is_direct`).
    pub is_direct: Option<u8>,
    /// Optional source filter (`source`).
    pub source: Option<u8>,
    /// Optional preview-mode flag (`new_recent_preview`).
    pub new_recent_preview: Option<u8>,
    /// Optional MD5 check signature (`recent_checksign`).
    pub recent_checksign: Option<String>,
    /// Optional scene identifier (`scene`).
    pub scene: Option<u8>,
    /// Optional Unix timestamp in seconds (`timestamp`).
    pub timestamp: Option<u64>,
    /// Optional Unix timestamp cursor (`cursor`).
    pub cursor: Option<u64>,
}

/// Response returned by [`FsRecentListV2`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsRecentListV2Response {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Recent access records (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FsRecentListV2 {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/recent/listv2";
    type Response = FsRecentListV2Response;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("limit", self.limit)
            .push_opt("start", self.start)
            .push_opt("pageSize", self.page_size)
            .push_opt("is_direct", self.is_direct)
            .push_opt("source", self.source)
            .push_opt("new_recent_preview", self.new_recent_preview)
            .push_opt("recent_checksign", self.recent_checksign.as_deref())
            .push_opt("scene", self.scene)
            .push_opt("timestamp", self.timestamp)
            .push_opt("cursor", self.cursor);
        Ok(query.into_vec())
    }
}

/// Retrieves the user's most recent share-transfer destination path (`/update/v2/lasttransferpath`).
///
/// Desktop caller (`mod504128.q`) sends `GET` with `sourcetype`, `channel`, `app_version`, and
/// fixed `scene_type=share`.
///
/// Ref: `core.asar:main.js @ 77205, core.asar:renderer.js#m504128, core.asar:1468.js @ 341773`.
///
/// # Responses
///
/// - `0`: Success - returns `data.path`.
#[derive(Debug, Clone)]
pub struct UpdateV2LastTransferPath {
    /// Client source type code (`sourcetype`).
    pub sourcetype: u32,
    /// Client distribution channel (`channel`).
    pub channel: String,
    /// Desktop client version string (`app_version`).
    pub app_version: String,
}

/// Nested payload returned inside `data` by [`UpdateV2LastTransferPath`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateV2LastTransferPathData {
    /// Last-used transfer target remote POSIX path (`path`).
    #[serde(default)]
    pub path: Option<String>,
    /// Additional last-transfer-path payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`UpdateV2LastTransferPath`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateV2LastTransferPathResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Optional error message (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Last transfer path payload (`data`).
    #[serde(default)]
    pub data: Option<UpdateV2LastTransferPathData>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for UpdateV2LastTransferPath {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/update/v2/lasttransferpath";
    type Response = UpdateV2LastTransferPathResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("sourcetype", self.sourcetype)
            .push("channel", &self.channel)
            .push("app_version", &self.app_version)
            .push("scene_type", "share");
        Ok(query.into_vec())
    }
}

/// Share-update entry descriptor inside the JSON array `data` of [`UpdateV2ResetRecords`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateV2ResetRecordItem {
    /// Share owner's 64-bit Baidu user ID (`shareuk`).
    pub shareuk: u64,
    /// 64-bit share ID (`shareid`).
    pub shareid: u64,
}

/// Resets unread update records for subscribed shares (`/update/v2/resetRecords`).
///
/// Desktop caller (`mod229601.$R`) sends `POST` (not `GET`) with form field `data` containing a
/// JSON array of `{ shareuk, shareid }`.
///
/// Ref: `core.asar:main.js @ 72916, core.asar:renderer.js#m229601, core.asar:4987.js @ 179456`.
///
/// # Responses
///
/// - `0`: Success - update records marked read.
#[derive(Debug, Clone)]
pub struct UpdateV2ResetRecords {
    /// Share-update items serialized as JSON string under form field `data`.
    pub data: Vec<UpdateV2ResetRecordItem>,
}

/// Response returned by [`UpdateV2ResetRecords`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateV2ResetRecordsResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for UpdateV2ResetRecords {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/update/v2/resetRecords";
    type Response = UpdateV2ResetRecordsResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("data", &self.data)?;
        Ok(form.into_form())
    }
}

/// Fetches the v2 subscribed-share update feed (`/update/v2/updatelist`).
///
/// Desktop caller (`mod229601.getUpdateListV2`) sends `POST` (not `GET`) with form fields
/// `page` and `limit`.
///
/// Ref: `core.asar:main.js @ 72866, core.asar:renderer.js#m229601, core.asar:2842.js @ 2964173`.
///
/// # Responses
///
/// - `0`: Success - returns update groups in `data.data[]`.
#[derive(Debug, Clone)]
pub struct UpdateV2List {
    /// 1-based page number (`page`).
    pub page: u32,
    /// Items per page (`limit`, desktop caller passes `50`).
    pub limit: u32,
}

/// Nested payload returned inside `data` by [`UpdateV2List`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateV2ListData {
    /// Subscribed-share update entries (`data.data[]`, containing `shareid`, `uk`, `share_name`, `pwd`, `shorturl`, `last_mtime`, `update_list`).
    #[serde(default)]
    pub data: Vec<serde_json::Value>,
    /// Additional update-list wrapper fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`UpdateV2List`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateV2ListResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Update-list payload (`data`).
    #[serde(default)]
    pub data: Option<UpdateV2ListData>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for UpdateV2List {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/update/v2/updatelist";
    type Response = UpdateV2ListResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("page", self.page).push("limit", self.limit);
        Ok(form.into_form())
    }
}

#[cfg(test)]
mod tests {
    use super::{CategoryListV2Response, FileDiffResponse};

    #[test]
    fn filediff_response_parses_map_and_empty_array() {
        let map_json = r#"{
            "errno": 0,
            "reset": true,
            "cursor": "abc",
            "serverTime": 1700000000,
            "has_more": false,
            "entries": {
                "/example.txt": {"fs_id": 1, "isdir": 0, "size": 6}
            }
        }"#;
        let r1: FileDiffResponse = serde_json::from_str(map_json).unwrap();
        assert_eq!(r1.errno, 0);
        assert!(r1.reset);
        assert!(!r1.has_more);
        assert_eq!(r1.cursor, "abc");
        assert_eq!(r1.server_time, Some(1700000000));
        assert_eq!(r1.entries.len(), 1);
        assert_eq!(r1.entries[0]["path"], "/example.txt");

        let arr_json = r#"{
            "errno": 0,
            "reset": false,
            "cursor": "def",
            "has_more": false,
            "entries": []
        }"#;
        let r2: FileDiffResponse = serde_json::from_str(arr_json).unwrap();
        assert_eq!(r2.errno, 0);
        assert!(!r2.reset);
        assert!(r2.entries.is_empty());
    }

    #[test]
    fn category_list_v2_response_reads_nested_and_top_level_info() {
        let nested_json = r#"{
            "errno": 0,
            "data": {
                "guid": 0,
                "guid_info": "",
                "info": [{"fs_id": 42, "path": "/doc.txt", "server_filename": "doc.txt", "size": 10, "isdir": 0}]
            }
        }"#;
        let r1: CategoryListV2Response = serde_json::from_str(nested_json).unwrap();
        assert_eq!(r1.items().len(), 1);
        assert_eq!(r1.items()[0].fs_id, 42);

        let top_json = r#"{
            "errno": 0,
            "info": [{"fs_id": 99, "path": "/top.txt", "server_filename": "top.txt", "size": 20, "isdir": 0}]
        }"#;
        let r2: CategoryListV2Response = serde_json::from_str(top_json).unwrap();
        assert_eq!(r2.items().len(), 1);
        assert_eq!(r2.items()[0].fs_id, 99);
    }
}
