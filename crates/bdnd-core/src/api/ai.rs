//! AI search, query intent, OCR, screenshot cleanup (`/aipic/online/screenclear/*`),
//! AIGC image editing, document conversion (`/api/img2doc/*`), and enterprise AI image
//! metadata endpoints.

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{AppId, GenericPanResponse};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Performs full-text document content search (`/richsearch/fulltext/get`).
///
/// Ref: `browserengine.dll @ 0x181844d78, 0x1804acfa0`.
///
/// # Responses
/// - `0`: Success - returns matching entries in `data` and optional `has_more`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct RichSearchFullTextGet {
    /// UTF-8 full-text search query (`query`).
    pub query: String,
    /// Document file-type filter (`0` = all).
    pub filetype: u32,
}

/// Response for `/richsearch/fulltext/get`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RichSearchFullTextGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Search-hit collection (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Whether additional search pages are available.
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional search highlight and facet metadata (e.g. optional `errmsg`).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RichSearchFullTextGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/richsearch/fulltext/get";
    type Response = RichSearchFullTextGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("query", &self.query)
            .push("filetype", self.filetype);
        Ok(query.into_vec())
    }
}

/// Fetches related search query recommendations (`/richsearch/recquery/get`).
///
/// Ref: `browserengine.dll @ 0x181845410, 0x180db0ab0`.
///
/// # Responses
/// - `0`: Success - returns related query recommendations.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct RichSearchRecQueryGet {
    /// UTF-8 search query (`query`).
    pub query: String,
}

impl Endpoint for RichSearchRecQueryGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/richsearch/recquery/get";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("diffmeta", 0)
            .push("diffcontent", 0)
            .push("diffimage", 0)
            .push("from", "search_res")
            .push("query", &self.query)
            .push("app_id", AppId::Personal);
        Ok(query.into_vec())
    }
}

/// Predicts AI search query intent and suggestions (`/searchintent/aiqueryintent`).
///
/// Ref: `browserengine.dll @ 0x180daee50`.
///
/// # Responses
/// - `0`: Success - returns predicted query intent and suggestions.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiQueryIntent {
    /// UTF-8 search query (`query`).
    pub query: String,
}

impl Endpoint for AiQueryIntent {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/searchintent/aiqueryintent";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("query", &self.query)
            .push("user_type", 1)
            .push("sug_type", 1)
            .push("intent_version", 1);
        Ok(query.into_vec())
    }
}

/// Parses natural-language search query understanding metadata (`/queryintent/queryunderstand`).
///
/// Ref: `browserengine.dll @ 0x180dafc80`.
///
/// # Responses
/// - `0`: Success - returns parsed query understanding metadata.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct QueryUnderstand {
    /// UTF-8 natural-language search query (`query`).
    pub query: String,
}

impl Endpoint for QueryUnderstand {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/queryintent/queryunderstand";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("query", &self.query);
        Ok(query.into_vec())
    }
}

/// OCR image card status inside `OcrStatusData`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OcrImageCard {
    /// OCR indexing status indicator.
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional OCR image card fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested `data` payload for `/api/addocr` and `/api/statusocr`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OcrStatusData {
    /// OCR image card status object.
    #[serde(default)]
    pub ocr_image_card: Option<OcrImageCard>,
    /// Additional OCR data fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Shared response structure for `/api/addocr` and `/api/statusocr`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OcrStatusResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Nested OCR status payload (`data`).
    #[serde(default)]
    pub data: Option<OcrStatusData>,
    /// Additional OCR metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Enables image OCR indexing for the current account (`/api/addocr`).
///
/// Ref: `browserengine.dll @ 0x1809688b0, 0x180968a60`.
///
/// # Responses
/// - `0`: Success - OCR indexing enabled; returns `data.ocr_image_card.status` when present.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct AddOcr;

impl Endpoint for AddOcr {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/addocr";
    type Response = OcrStatusResponse;
}

/// Queries image OCR indexing status and OCR card availability (`/api/statusocr`).
///
/// Ref: `browserengine.dll @ 0x1809688b0, 0x180968a60`.
///
/// # Responses
/// - `0`: Success - returns `data.ocr_image_card.status` when present.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct StatusOcr;

impl Endpoint for StatusOcr {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/statusocr";
    type Response = OcrStatusResponse;
}

/// Starts an online screenshot-cleanup scan task (`/aipic/online/screenclear/createtask`).
///
/// Ref: `browserengine.dll @ 0x180d5dba0, 0x180d5dd50`.
///
/// # Responses
/// - `0`: Success - screenshot scan task created.
/// - `110`: Authentication or session error.
/// - `7001`: Screenshot cleanup task error.
/// - `31171`: Service error.
/// - `!= 0`: Other `errno` / `error_code`: request failed.
#[derive(Debug, Clone, Default)]
pub struct ScreenClearCreateTask;

/// Response for `/aipic/online/screenclear/createtask`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScreenClearCreateTaskResponse {
    /// API status code (`0` = screenshot scan started).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Created scan task identifier, when returned by the server.
    #[serde(default)]
    pub taskid: Option<serde_json::Value>,
    /// Additional task initialization fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ScreenClearCreateTask {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aipic/online/screenclear/createtask";
    type Response = ScreenClearCreateTaskResponse;
}

/// Polls progress and totals for the active screenshot-cleanup scan task (`/aipic/online/screenclear/gettask`).
///
/// Ref: `browserengine.dll @ 0x180d5e720, 0x180d5e8d0`.
///
/// # Responses
/// - `0`: Success - returns `schedule`, `status` (`1` = running, `2` = failed, `3` = success), and on completion `file_size` and `file_num`.
/// - `110`: Authentication or session error.
/// - `7001`: Screenshot cleanup task error.
/// - `31171`: Service error.
/// - `!= 0`: Other `errno` / `error_code`: request failed.
#[derive(Debug, Clone, Default)]
pub struct ScreenClearGetTask;

/// Response for `/aipic/online/screenclear/gettask`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScreenClearGetTaskResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Scan progress value (`schedule`).
    #[serde(default)]
    pub schedule: Option<serde_json::Value>,
    /// Task status (`1` = running, `2` = failed, `3` = success).
    #[serde(default)]
    pub status: Option<i64>,
    /// Cumulative size in bytes of detected screenshots (returned when `status == 3`).
    #[serde(default)]
    pub file_size: Option<u64>,
    /// Count of detected screenshots (returned when `status == 3`).
    #[serde(default)]
    pub file_num: Option<u64>,
    /// Failure reason message (may be returned when `status == 2`).
    #[serde(default)]
    pub fail_msg: Option<String>,
    /// Error message for unrecognized or failed task states.
    #[serde(default)]
    pub error_msg: Option<String>,
    /// Additional task status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ScreenClearGetTask {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aipic/online/screenclear/gettask";
    type Response = ScreenClearGetTaskResponse;
}

/// Lists detected screenshots for cleanup with cursor pagination (`/aipic/online/screenclear/listfile`).
///
/// Ref: `browserengine.dll @ 0x180d62920, 0x180d63d80`.
///
/// # Responses
/// - `0`: Success - returns `list` and optional pagination `cursor`.
/// - `110`: Authentication or session error.
/// - `7002`: Screenshot cleanup list error.
/// - `!= 0`: Other `errno` / `error_code`: request failed.
#[derive(Debug, Clone)]
pub struct ScreenClearListFile {
    /// Pagination cursor (`cursor`).
    pub cursor: String,
}

/// Response for `/aipic/online/screenclear/listfile`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScreenClearListFileResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Detected screenshot file metadata items (`list`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Next pagination cursor (`cursor`) for fetching further results.
    #[serde(default)]
    pub cursor: Option<String>,
    /// Additional pagination metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ScreenClearListFile {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aipic/online/screenclear/listfile";
    type Response = ScreenClearListFileResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("cursor", &self.cursor);
        Ok(form.into_form())
    }
}

/// Deletes selected screenshots by JSON body `{"fsids": [...]}` (`/aipic/online/screenclear/delete`).
///
/// Ref: `browserengine.dll @ 0x180d64a40, 0x180d654f0`.
///
/// # Responses
/// - `0`: Success - selected screenshots deleted.
/// - `110`: Authentication or session error.
/// - `131`: Delete request rejected.
/// - `31171`: Service error.
/// - `!= 0`: Other `errno` / `error_code`: request failed.
#[derive(Debug, Clone)]
pub struct ScreenClearDelete {
    /// Target screenshot `fs_id` values sent as JSON body `{"fsids":[...]}`.
    pub fsids: Vec<u64>,
}

impl Endpoint for ScreenClearDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aipic/online/screenclear/delete";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(
            serde_json::json!({ "fsids": self.fsids }),
        ))
    }
}

/// Fetches AI image metadata for enterprise Netdisk files (`/mid_enterprise_v2/aipic/image/filemetas`).
///
/// Ref: `EntBaiduNetdiskImageViewer.exe`.
///
/// # Responses
/// - `0`: Success - returns AI image metadata for the requested files.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseAiPicFileMetas {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// JSON array of image `fs_id` values (`fids`).
    pub fids: Vec<u64>,
}

/// Response for `/mid_enterprise_v2/aipic/image/filemetas`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseAiPicFileMetasResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseAiPicFileMetas {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/aipic/image/filemetas";
    type Response = EnterpriseAiPicFileMetasResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push_json("fids", &self.fids)?;
        Ok(query.into_vec())
    }
}

/// Queries AI search user eligibility and status (`/aisearch/user/get`).
///
/// Ref: `browserengine.dll @ 0x180adfdf0`.
///
/// # Responses
/// - `0`: Success - returns AI search user status in `data`.
/// - `!= 0`: Request failed.
///
/// # Example
/// ```ignore
/// let user = client.execute(&ai::AiSearchUserGet {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct AiSearchUserGet {}

/// Generic response envelope with an optional `data` payload for AI endpoints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiGenericDataResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Endpoint response payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional AI response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for AiSearchUserGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aisearch/user/get";
    type Response = AiGenericDataResponse;
}

/// Submits user feedback for AI translation/subtitle results (`/aitrans/feedback/add`).
///
/// Sent with a JSON body (`nodecodeURIComponent: true` in `core.asar:5239.js`).
///
/// Ref: `browserengine.dll @ 0x180ae37d0; core.asar:5239.js @ 407095`.
///
/// # Responses
/// - `0`: Success - feedback accepted.
/// - `!= 0`: Request failed (`show_msg` may contain display text).
///
/// # Example
/// ```ignore
/// let res = client.execute(&ai::AiTransFeedbackAdd {
///     fsid: 100200300,
///     share_uk: 1234567890,
///     group_id: 0,
///     msg_id: 0,
///     msg_uk: 0,
///     model_type: 4,
///     op_type: 1,
///     feedback_type: "1,2".into(),
///     feedback_content: r#"{"content":"timing off","timestamp":42}"#.into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct AiTransFeedbackAdd {
    /// Target media file ID (`fsid`).
    pub fsid: u64,
    /// File owner or sharer user ID (`share_uk`; caller defaults to current `uk`).
    pub share_uk: u64,
    /// IM group ID when opened from a group share (`group_id`; `0` for personal files).
    pub group_id: u64,
    /// IM message ID when opened from a share card (`msg_id`; `0` for personal files).
    pub msg_id: u64,
    /// Sender/recipient user ID from the IM card (`msg_uk`; `0` for personal files).
    pub msg_uk: u64,
    /// Model category code (`model_type`; desktop subtitle feedback sends `4`).
    pub model_type: u32,
    /// Feedback operation type (`op_type`; desktop subtitle feedback sends `1`).
    pub op_type: u32,
    /// Comma-separated selected feedback category IDs (`feedback_type`).
    pub feedback_type: String,
    /// JSON-serialized feedback details string (`feedback_content`, e.g. `{"content":"...","timestamp":42}`).
    pub feedback_content: String,
}

impl Endpoint for AiTransFeedbackAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aitrans/feedback/add";
    type Response = AiGenericDataResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "fsid": self.fsid,
            "share_uk": self.share_uk,
            "group_id": self.group_id,
            "msg_id": self.msg_id,
            "msg_uk": self.msg_uk,
            "model_type": self.model_type,
            "op_type": self.op_type,
            "feedback_type": self.feedback_type,
            "feedback_content": self.feedback_content,
        })))
    }
}

/// Task record identifier payload returned by AIGC creation endpoints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AigcRecordData {
    /// Created task record ID (`record_id`).
    #[serde(default)]
    pub record_id: Option<String>,
    /// Additional task payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/yike/aihub/aigc/create`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AigcCreateResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Created task record payload (`data`).
    #[serde(default)]
    pub data: Option<AigcRecordData>,
    /// Additional AIGC task fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Creates an AI image generation or editing task (`/yike/aihub/aigc/create`).
///
/// Ref: `image_edit_sdk.dll @ 0x1800eed90, 0x18054bd50`.
///
/// # Responses
/// - `0`: Success - returns created task `data.record_id`.
/// - `!= 0`: Task creation failed.
///
/// # Example
/// ```ignore
/// let task = client.execute(&ai::AigcCreate {
///     cuid: "".into(),
///     payload: serde_json::json!({}),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct AigcCreate {
    /// Client unique identifier (`cuid`).
    pub cuid: String,
    /// JSON task creation payload.
    pub payload: serde_json::Value,
}

impl Endpoint for AigcCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/yike/aihub/aigc/create";
    type Response = AigcCreateResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("cuid", &self.cuid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(self.payload.clone()))
    }
}

/// Task status and output payload for `/yike/aihub/aigc/detail`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AigcDetailData {
    /// AIGC task record ID (`record_id`).
    #[serde(default)]
    pub record_id: Option<String>,
    /// Task status (`1` indicates a completed result).
    #[serde(default)]
    pub record_status: Option<i64>,
    /// Task result payload (present when `record_status == 1`).
    #[serde(default)]
    pub result: Option<serde_json::Value>,
    /// Optional extended result metadata (present when `record_status == 1`).
    #[serde(default)]
    pub ext_info: Option<serde_json::Value>,
    /// Additional task detail fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/yike/aihub/aigc/detail`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AigcDetailResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Task status and result payload (`data`).
    #[serde(default)]
    pub data: Option<AigcDetailData>,
    /// Additional AIGC response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Polls status and result of an AIGC image task (`/yike/aihub/aigc/detail`).
///
/// Ref: `image_edit_sdk.dll @ 0x1800ef170, 0x18054c140`.
///
/// # Responses
/// - `0`: Success - returns `data.record_id` and `data.record_status`, plus `data.result` and optional `data.ext_info` when `record_status == 1`.
/// - `!= 0`: Query failed.
///
/// # Example
/// ```ignore
/// let detail = client.execute(&ai::AigcDetail {
///     cuid: "".into(),
///     record_id: "rec_1".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct AigcDetail {
    /// Client unique identifier (`cuid`).
    pub cuid: String,
    /// AIGC task record ID (`record_id`).
    pub record_id: String,
}

impl Endpoint for AigcDetail {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/yike/aihub/aigc/detail";
    type Response = AigcDetailResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("cuid", &self.cuid)
            .push("record_id", &self.record_id);
        Ok(query.into_vec())
    }
}

/// Response for `/yike/aihub/aipic/imgbosconf`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AipicImgBosConfResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Server Unix timestamp in seconds (may be returned on error for clock synchronization).
    #[serde(default)]
    pub server_time: Option<i64>,
    /// BOS upload configuration payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional BOS configuration fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Fetches BOS upload configuration for AI image editing (`/yike/aihub/aipic/imgbosconf`).
///
/// Ref: `image_edit_sdk.dll @ 0x1800eff70, 0x1801047d0, 0x18054f2e0`.
///
/// # Responses
/// - `0`: Success - returns BOS upload configuration.
/// - `!= 0`: Request failed (may include `server_time` for clock synchronization).
///
/// # Example
/// ```ignore
/// let cfg = client.execute(&ai::AipicImgBosConf {
///     cuid: "".into(),
///     time: 1_700_000_000,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct AipicImgBosConf {
    /// Client unique identifier (`cuid`).
    pub cuid: String,
    /// Request Unix timestamp in seconds (`time`).
    pub time: u64,
}

impl Endpoint for AipicImgBosConf {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/yike/aihub/aipic/imgbosconf";
    type Response = AipicImgBosConfResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("method_id", 1)
            .push("cuid", &self.cuid)
            .push("time", self.time);
        Ok(query.into_vec())
    }
}

/// Response for `/yike/aihub/aipic/imgcutout`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AipicImgCutoutResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Created cutout task record payload (`data`).
    #[serde(default)]
    pub data: Option<AigcRecordData>,
    /// Additional cutout response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Runs AI subject cutout and matting on an image (`/yike/aihub/aipic/imgcutout`).
///
/// Ref: `image_edit_sdk.dll @ 0x1800f09b0, 0x18054e3d0`.
///
/// # Responses
/// - `0`: Success - returns created cutout task `data.record_id`.
/// - `!= 0`: Request failed.
///
/// # Example
/// ```ignore
/// let res = client.execute(&ai::AipicImgCutout {
///     payload: serde_json::json!({}),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct AipicImgCutout {
    /// JSON cutout request payload.
    pub payload: serde_json::Value,
}

impl Endpoint for AipicImgCutout {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/yike/aihub/aipic/imgcutout";
    type Response = AipicImgCutoutResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("app_id", AppId::Personal);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(self.payload.clone()))
    }
}

/// Shared response envelope for `/api/img2doc/*` conversion endpoints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Img2DocResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Conversion payload (`data`); layout data may be encrypted when it does not begin with `[` or `{`.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional conversion metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Converts an image into structured layout JSON (`/api/img2doc/pic2json`).
///
/// `data` may be encrypted when it does not begin with `[` or `{`.
///
/// Ref: `image_edit_sdk.dll @ 0x1800f1ce0, 0x180550500`.
///
/// # Responses
/// - `0`: Success - returns layout `data` along with optional `layout_version`, `request_id`, and `ext`.
/// - `!= 0`: Conversion failed.
///
/// # Example
/// ```ignore
/// let res = client.execute(&ai::Img2DocPic2Json {
///     cuid: "".into(),
///     payload: serde_json::json!({}),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct Img2DocPic2Json {
    /// Client unique identifier (`cuid`).
    pub cuid: String,
    /// JSON conversion request payload.
    pub payload: serde_json::Value,
}

impl Endpoint for Img2DocPic2Json {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/img2doc/pic2json";
    type Response = Img2DocResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("cuid", &self.cuid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(self.payload.clone()))
    }
}

/// Starts an image-to-PDF conversion job (`/api/img2doc/pdfcreate`).
///
/// Ref: `image_edit_sdk.dll @ 0x1800f1520, 0x180550d40`.
///
/// # Responses
/// - `0`: Success - returns `task_id` and/or `fsid`.
/// - `!= 0`: Job creation failed.
///
/// # Example
/// ```ignore
/// let job = client.execute(&ai::Img2DocPdfCreate {
///     cuid: "".into(),
///     payload: serde_json::json!({}),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct Img2DocPdfCreate {
    /// Client unique identifier (`cuid`).
    pub cuid: String,
    /// JSON PDF creation payload.
    pub payload: serde_json::Value,
}

impl Endpoint for Img2DocPdfCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/img2doc/pdfcreate";
    type Response = Img2DocResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("cuid", &self.cuid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(self.payload.clone()))
    }
}

/// Polls an image-to-PDF conversion job (`/api/img2doc/pdfquery`).
///
/// Ref: `image_edit_sdk.dll @ 0x1800f1900, 0x180551050`.
///
/// # Responses
/// - `0`: Success - returns `status`, `process`, plus `fsid` when `status == 30` or `cnv_errcode` when `status == 20` or `21`.
/// - `cnv_errcode`: Conversion error code reported when `status == 20` or `21`.
/// - `!= 0`: Query failed.
///
/// # Example
/// ```ignore
/// let st = client.execute(&ai::Img2DocPdfQuery {
///     cuid: "".into(),
///     task_id: "task_1".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct Img2DocPdfQuery {
    /// Client unique identifier (`cuid`).
    pub cuid: String,
    /// Conversion task ID (`task_id`).
    pub task_id: String,
}

impl Endpoint for Img2DocPdfQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/img2doc/pdfquery";
    type Response = Img2DocResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("cuid", &self.cuid)
            .push("task_id", &self.task_id);
        Ok(query.into_vec())
    }
}

/// Starts an image-to-Word conversion job (`/api/img2doc/wordcreate`).
///
/// Ref: `image_edit_sdk.dll @ 0x1800f2fc0, 0x1805507f0`.
///
/// # Responses
/// - `0`: Success - returns `task_id`.
/// - `!= 0`: Job creation failed.
///
/// # Example
/// ```ignore
/// let job = client.execute(&ai::Img2DocWordCreate {
///     cuid: "".into(),
///     payload: serde_json::json!({}),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct Img2DocWordCreate {
    /// Client unique identifier (`cuid`).
    pub cuid: String,
    /// JSON Word creation payload.
    pub payload: serde_json::Value,
}

impl Endpoint for Img2DocWordCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/img2doc/wordcreate";
    type Response = Img2DocResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("cuid", &self.cuid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(self.payload.clone()))
    }
}

/// Polls an image-to-Word conversion job (`/api/img2doc/wordquery`).
///
/// Ref: `image_edit_sdk.dll @ 0x1800f33a0, 0x180550ab0`.
///
/// # Responses
/// - `0`: Success - returns `status`, plus `dlink` when `status == 30` or `cnv_errcode` when `status == 20` or `21`.
/// - `cnv_errcode`: Conversion error code reported when `status == 20` or `21`.
/// - `!= 0`: Query failed.
///
/// # Example
/// ```ignore
/// let st = client.execute(&ai::Img2DocWordQuery {
///     cuid: "".into(),
///     task_id: "task_1".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct Img2DocWordQuery {
    /// Client unique identifier (`cuid`).
    pub cuid: String,
    /// Conversion task ID (`task_id`).
    pub task_id: String,
}

impl Endpoint for Img2DocWordQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/img2doc/wordquery";
    type Response = Img2DocResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("cuid", &self.cuid)
            .push("task_id", &self.task_id);
        Ok(query.into_vec())
    }
}

// ---------------------------------------------------------------------------
// AI Knowledge (`/aiknowledgeapi/*`)
// Note: `/aiknowledgeapi/msg/msgread` and `/aiknowledgeapi/msg/unreadmsglist`
// are already implemented in `crate::api::im`.
// ---------------------------------------------------------------------------

/// Quota totals payload inside [`AiKnowledgeQuotaQueryResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiKnowledgeQuotaData {
    /// Total allocated AI knowledge quota (server wire spelling: `all_qouta`).
    #[serde(default)]
    pub all_qouta: Option<i64>,
    /// Used AI knowledge quota (server wire spelling: `used_qouta`).
    #[serde(default)]
    pub used_qouta: Option<i64>,
    /// Additional quota fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/aiknowledgeapi/quota/query`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiKnowledgeQuotaQueryResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Quota totals payload (`data`).
    #[serde(default)]
    pub data: Option<AiKnowledgeQuotaData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries the account's AI knowledge analysis quota (`/aiknowledgeapi/quota/query`).
///
/// Ref: `core.asar:renderer.js#m948879 (p3), core.asar:2842.js`.
///
/// # Responses
/// - `0`: Success - returns `data.all_qouta` and `data.used_qouta`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct AiKnowledgeQuotaQuery;

impl Endpoint for AiKnowledgeQuotaQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aiknowledgeapi/quota/query";
    type Response = AiKnowledgeQuotaQueryResponse;
}

/// Retries failed AI knowledge analysis for a record (`/aiknowledgeapi/record/analysisretry`).
///
/// Ref: `core.asar:renderer.js#m948879 (rk), core.asar:6068.js`.
///
/// # Responses
/// - `0`: Success - retry scheduled.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiKnowledgeAnalysisRetry {
    /// Knowledge base identifier (`kid`).
    pub kid: String,
    /// Target file `fs_id` (`fsid`).
    pub fsid: String,
}

impl Endpoint for AiKnowledgeAnalysisRetry {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aiknowledgeapi/record/analysisretry";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("kid", &self.kid).push("fsid", &self.fsid);
        Ok(form.into_form())
    }
}

// ---------------------------------------------------------------------------
// AI Picture (`/aipic/*`)
// ---------------------------------------------------------------------------

/// Metadata item returned by `/aipic/image/filemetas`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiPicImageMetaItem {
    /// Capture timestamp (`date_taken`).
    #[serde(default)]
    pub date_taken: Option<serde_json::Value>,
    /// Remote file path (`path`).
    #[serde(default)]
    pub path: Option<String>,
    /// Image resolution string (`resolution`).
    #[serde(default)]
    pub resolution: Option<String>,
    /// AI classification tag identifiers (`tag`).
    #[serde(default)]
    pub tag: Vec<serde_json::Value>,
    /// File size in bytes (`size`).
    #[serde(default)]
    pub size: Option<u64>,
    /// Server modification time in Unix seconds (`server_mtime`).
    #[serde(default)]
    pub server_mtime: Option<i64>,
    /// Camera manufacturer EXIF field (`make`).
    #[serde(default)]
    pub make: Option<String>,
    /// Country name (`country`).
    #[serde(default)]
    pub country: Option<String>,
    /// Province name (`province`).
    #[serde(default)]
    pub province: Option<String>,
    /// City name (`city`).
    #[serde(default)]
    pub city: Option<String>,
    /// District name (`district`).
    #[serde(default)]
    pub district: Option<String>,
    /// Additional AI image metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/aipic/image/filemetas`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiPicImageFileMetasResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Image metadata items (`list`).
    #[serde(default)]
    pub list: Vec<AiPicImageMetaItem>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Fetches AI image metadata for personal Netdisk files (`/aipic/image/filemetas`).
///
/// Desktop JS calls `GET /aipic/image/filemetas?fids=[...]` (with optional `cid`).
/// `BaiduNetdiskImageViewer.exe @ 0x140060200, 0x14025e200` also issues `POST` with
/// `fids=[%1]` in both the query string and form body.
///
/// Ref: `core.asar:1199.js#m408160 (Rb), core.asar:6217.js, core.asar:8219.js, BaiduNetdiskImageViewer.exe @ 0x140060200`.
///
/// # Responses
/// - `0`: Success - returns AI image metadata entries in `list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiPicImageFileMetas {
    /// JSON array of image `fs_id` values (`fids`).
    pub fids: Vec<u64>,
    /// Optional space or organization identifier (`cid`).
    pub cid: Option<String>,
}

impl Endpoint for AiPicImageFileMetas {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aipic/image/filemetas";
    type Response = AiPicImageFileMetasResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push_json("fids", &self.fids)?
            .push_opt("cid", self.cid.as_deref());
        Ok(query.into_vec())
    }
}

/// Tag dimension filter (`type`) for `/aipic/image/gettagsv2`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum AiPicImageTagType {
    /// Classification tags (`type=1`).
    #[default]
    Classify = 1,
    /// Location tags (`type=2`).
    Location = 2,
    /// Person / face tags (`type=3`).
    Person = 3,
}

/// Nested `data` payload for `/aipic/image/gettagsv2`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiPicImageTagsV2Data {
    /// Whether additional tag pages are available (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Tag entries (`list`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional tag list fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/aipic/image/gettagsv2`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiPicImageGetTagsV2Response {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Tag list payload (`data`).
    #[serde(default)]
    pub data: Option<AiPicImageTagsV2Data>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists AI image tags with pagination (`/aipic/image/gettagsv2`).
///
/// Ref: `core.asar:renderer.js#m229601 (Pb), core.asar:1441.js`.
///
/// # Responses
/// - `0`: Success - returns `data.has_more` and `data.list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiPicImageGetTagsV2 {
    /// Tag dimension (`type`: `1` = classify, `2` = location, `3` = person).
    pub tag_type: AiPicImageTagType,
    /// Starting offset (`start`).
    pub start: u64,
    /// Page size limit (`limit`, desktop client uses `200`).
    pub limit: u64,
}

impl Endpoint for AiPicImageGetTagsV2 {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aipic/image/gettagsv2";
    type Response = AiPicImageGetTagsV2Response;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("key", "tag")
            .push("type", self.tag_type as u32)
            .push("start", self.start)
            .push("limit", self.limit);
        Ok(query.into_vec())
    }
}

/// Nested `data` payload for `/aipic/manage/user/info`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiPicManageUserInfoData {
    /// P2P download switch flag (`p2p_download_switch`).
    #[serde(default)]
    pub p2p_download_switch: Option<serde_json::Value>,
    /// Additional user info fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/aipic/manage/user/info`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiPicManageUserInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// User configuration payload (`data`).
    #[serde(default)]
    pub data: Option<AiPicManageUserInfoData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries AI photo/image management user settings (`/aipic/manage/user/info`).
///
/// Desktop JS (`core.asar @ 96140861`) sends `POST /aipic/manage/user/info?space_type=2` with
/// JSON body `{"state":1}`. Sending an empty body without `space_type=2` returns HTTP 400
/// (`errno: 2`). `BaiduNetdiskImageViewer.exe @ 0x14001a4a0` also calls
/// `GET /aipic/manage/user/info?space_type=2`.
///
/// Ref: `core.asar @ 96140861, core.asar:3334.js#m779668 (l), core.asar:6134.js, BaiduNetdiskImageViewer.exe @ 0x14001a4a0`.
///
/// # Responses
/// - `0`: Success - returns `data.p2p_download_switch` and additional account settings.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct AiPicManageUserInfo;

impl Endpoint for AiPicManageUserInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aipic/manage/user/info";
    type Response = AiPicManageUserInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        Ok(vec![(Cow::Borrowed("space_type"), "2".to_owned())])
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({ "state": 1 })))
    }
}

// ---------------------------------------------------------------------------
// AI Search & Memory Center (`/aisearch/*`)
// ---------------------------------------------------------------------------

/// Response for `/aisearch/agent/memorycenter/getmemorycenteruserinfo`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchMemoryCenterUserInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Master memory center switch (`1` = enabled).
    #[serde(default)]
    pub switch: Option<i64>,
    /// Proactive service recommendation switch (`1` = enabled).
    #[serde(default)]
    pub proactive_service_switch: Option<i64>,
    /// Additional user status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries AI search memory-center switch status (`/aisearch/agent/memorycenter/getmemorycenteruserinfo`).
///
/// Ref: `core.asar:2842.js (Nr.Ovv)`.
///
/// # Responses
/// - `0`: Success - returns `switch` and `proactive_service_switch`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct AiSearchMemoryCenterUserInfo;

impl Endpoint for AiSearchMemoryCenterUserInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aisearch/agent/memorycenter/getmemorycenteruserinfo";
    type Response = AiSearchMemoryCenterUserInfoResponse;
}

/// Recommendation card entry returned by `/aisearch/agent/memorycenter/getrecommendcards`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchRecommendCard {
    /// Unique recommendation card ID (`card_id`).
    #[serde(default)]
    pub card_id: Option<serde_json::Value>,
    /// Display query text (`display_query`).
    #[serde(default)]
    pub display_query: Option<String>,
    /// Fallback bubble message text (`bubble_msg`).
    #[serde(default)]
    pub bubble_msg: Option<String>,
    /// Fallback push message text (`push_msg`).
    #[serde(default)]
    pub push_msg: Option<String>,
    /// Fallback push title text (`push_title`).
    #[serde(default)]
    pub push_title: Option<String>,
    /// Fallback query input text (`query_input`).
    #[serde(default)]
    pub query_input: Option<String>,
    /// Additional card metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/aisearch/agent/memorycenter/getrecommendcards`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchMemoryCenterRecommendCardsResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional nested response payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Recommendation cards (`cards`).
    #[serde(default)]
    pub cards: Vec<AiSearchRecommendCard>,
    /// Alternate recommendation card array (`card_list`).
    #[serde(default)]
    pub card_list: Vec<AiSearchRecommendCard>,
    /// Alternate recommendation card array (`list`).
    #[serde(default)]
    pub list: Vec<AiSearchRecommendCard>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Fetches proactive AI search recommendation cards (`/aisearch/agent/memorycenter/getrecommendcards`).
///
/// Sent as JSON (`nodecodeURIComponent: true` in `core.asar:2842.js`).
///
/// Ref: `core.asar:2842.js (Nr.eDI)`.
///
/// # Responses
/// - `0`: Success - returns cards in `data` or top-level `cards`/`card_list`/`list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiSearchMemoryCenterRecommendCards {
    /// Entry source identifier (`from`, desktop client sends `1`).
    pub from: u32,
    /// Agent protocol version (`agent_version`, desktop client sends `1`).
    pub agent_version: u32,
    /// Maximum number of cards requested (`rn`, desktop client sends `3`).
    pub rn: u32,
}

impl Endpoint for AiSearchMemoryCenterRecommendCards {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aisearch/agent/memorycenter/getrecommendcards";
    type Response = AiSearchMemoryCenterRecommendCardsResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "from": self.from,
            "agent_version": self.agent_version,
            "rn": self.rn,
        })))
    }
}

/// Reports user interaction with memory-center recommendation cards (`/aisearch/agent/memorycenter/reportusercard`).
///
/// Sent as JSON (`nodecodeURIComponent: true` in `core.asar:2842.js`).
///
/// Ref: `core.asar:2842.js (Nr.MSw)`.
///
/// # Responses
/// - `0`: Success - card event recorded.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiSearchMemoryCenterReportUserCard {
    /// Reported recommendation card IDs (`card_ids`).
    pub card_ids: Vec<u64>,
    /// Entry source identifier (`from`, desktop client sends `1`).
    pub from: u32,
    /// Agent protocol version (`agent_version`, desktop client sends `1`).
    pub agent_version: u32,
    /// Event report type (`report_type`).
    pub report_type: serde_json::Value,
}

impl Endpoint for AiSearchMemoryCenterReportUserCard {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aisearch/agent/memorycenter/reportusercard";
    type Response = AiGenericDataResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "card_ids": self.card_ids,
            "from": self.from,
            "agent_version": self.agent_version,
            "report_type": self.report_type,
        })))
    }
}

/// Nested `history_info` payload inside [`AiSearchGlobalStatusResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchHistoryInfo {
    /// AI search history/user status (`1` = enabled, `2` = default/inactive).
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional history info fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/aisearch/assearch/globalstatus`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchGlobalStatusResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// History status block (`history_info`).
    #[serde(default)]
    pub history_info: Option<AiSearchHistoryInfo>,
    /// Additional global status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries global AI search status (`/aisearch/assearch/globalstatus`).
///
/// Ref: `core.asar:renderer.js#m229601 (iH), core.asar:renderer.js`.
///
/// # Responses
/// - `0`: Success - returns `history_info.status`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct AiSearchGlobalStatus;

impl Endpoint for AiSearchGlobalStatus {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aisearch/assearch/globalstatus";
    type Response = AiSearchGlobalStatusResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("app_id", AppId::Personal);
        Ok(form.into_form())
    }
}

/// Query suggestion item inside [`AiSearchQuerySugData`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchQuerySugItem {
    /// Suggested query text (`query`).
    #[serde(default)]
    pub query: Option<String>,
    /// Additional suggestion metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested `data` payload inside [`AiSearchQuerySugResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchQuerySugData {
    /// Recommended search queries (`recommendations`).
    #[serde(default)]
    pub recommendations: Vec<AiSearchQuerySugItem>,
    /// Additional suggestion data fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/aisearch/assearch/querysug`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchQuerySugResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional server error message (`msg`).
    #[serde(default)]
    pub msg: Option<String>,
    /// Suggestion payload (`data`).
    #[serde(default)]
    pub data: Option<AiSearchQuerySugData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Fetches AI search query suggestions for GenFlow (`/aisearch/assearch/querysug`).
///
/// Sent with `Content-Type: application/json` and fixed `channel="wangpan_pc_genflow_v4"`.
///
/// Ref: `core.asar:renderer.js#m229601 (YT), core.asar:renderer.js`.
///
/// # Responses
/// - `0`: Success - returns `data.recommendations`.
/// - `!= 0`: Request failed (or non-empty `msg`).
#[derive(Debug, Clone)]
pub struct AiSearchQuerySug {
    /// Client unique identifier (`cuid`).
    pub cuid: String,
    /// Number of suggestions requested (`req_num`, desktop default `30`).
    pub req_num: u32,
}

impl Endpoint for AiSearchQuerySug {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aisearch/assearch/querysug";
    type Response = AiSearchQuerySugResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "channel": "wangpan_pc_genflow_v4",
            "cuid": self.cuid,
            "req_num": self.req_num,
        })))
    }
}

/// Switch identifier for `/aisearch/kukuai/getswitch` and `/aisearch/kukuai/setswitch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum AiSearchKukuAiSwitch {
    /// AI note switch (`2`).
    Note = 2,
    /// Deep search switch (`4`).
    Deep = 4,
}

/// Response for `/aisearch/kukuai/getswitch`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchKukuAiGetSwitchResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Map of switch ID string to state value (`"1"` = enabled).
    #[serde(default)]
    pub list: BTreeMap<String, serde_json::Value>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries a KukuAI feature switch state (`/aisearch/kukuai/getswitch`).
///
/// Ref: `video_player.asar:renderer.js#m69817 (BEU), video_player.asar:renderer.js#m89501`.
///
/// # Responses
/// - `0`: Success - returns switch values in `list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiSearchKukuAiGetSwitch {
    /// Target feature switch ID (`switch`).
    pub switch: AiSearchKukuAiSwitch,
}

impl Endpoint for AiSearchKukuAiGetSwitch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aisearch/kukuai/getswitch";
    type Response = AiSearchKukuAiGetSwitchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("switch", self.switch as u32);
        Ok(query.into_vec())
    }
}

/// Toggles a KukuAI feature switch on or off (`/aisearch/kukuai/setswitch`).
///
/// Ref: `video_player.asar:renderer.js#m69817 (Hh2), video_player.asar:renderer.js#m89501`.
///
/// # Responses
/// - `0`: Success - switch updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiSearchKukuAiSetSwitch {
    /// Target feature switch ID.
    pub switch: AiSearchKukuAiSwitch,
    /// `true` sends `switch_on=<id>`; `false` sends `switch_off=<id>`.
    pub enabled: bool,
}

impl Endpoint for AiSearchKukuAiSetSwitch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aisearch/kukuai/setswitch";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        let key = if self.enabled {
            "switch_on"
        } else {
            "switch_off"
        };
        query.push(key, self.switch as u32);
        Ok(query.into_vec())
    }
}

/// Experiment flag entry sent to `/aisearch/recommend/tool`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchRecommendExperiment {
    /// Experiment identifier (`id`).
    pub id: String,
    /// Experiment hit flag (`hit`, `0` or `1`).
    pub hit: i64,
}

/// Recommended tool entry inside [`AiSearchRecommendToolData`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchRecommendedTool {
    /// Tool identifier list (`tool_id`).
    #[serde(default)]
    pub tool_id: Vec<serde_json::Value>,
    /// Additional tool metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested `data` payload inside [`AiSearchRecommendToolResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchRecommendToolData {
    /// Recommended tool entries (`tools`).
    #[serde(default)]
    pub tools: Vec<AiSearchRecommendedTool>,
    /// Additional recommendation data fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/aisearch/recommend/tool`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchRecommendToolResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Recommendation payload (`data`).
    #[serde(default)]
    pub data: Option<AiSearchRecommendToolData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Fetches recommended AI tools for given files (`/aisearch/recommend/tool`).
///
/// Sent as JSON (`nodecodeURIComponent: true` in `core.asar:renderer.js`).
///
/// Ref: `core.asar:renderer.js#m581243 (u.Xjd)`.
///
/// # Responses
/// - `0`: Success - returns `data.tools`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiSearchRecommendTool {
    /// User ID (`uk`).
    pub uk: u64,
    /// Target file `fs_id` list (`fs_ids`).
    pub fs_ids: Vec<u64>,
    /// Request source identifier (`source`, desktop client sends `1`).
    pub source: u32,
    /// Active experiment hits (`experiment`).
    pub experiment: Vec<AiSearchRecommendExperiment>,
}

impl Endpoint for AiSearchRecommendTool {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aisearch/recommend/tool";
    type Response = AiSearchRecommendToolResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "uk": self.uk,
            "fs_ids": self.fs_ids,
            "source": self.source,
            "experiment": self.experiment,
        })))
    }
}

/// Nested `data` payload inside [`AiSearchSidebarStatusResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchSidebarStatusData {
    /// Whether the AI sidebar opens by default (`default_open`).
    #[serde(default)]
    pub default_open: Option<serde_json::Value>,
    /// Additional sidebar status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/aisearch/sidebar/status`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiSearchSidebarStatusResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Sidebar status payload (`data`).
    #[serde(default)]
    pub data: Option<AiSearchSidebarStatusData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries AI search sidebar expansion status (`/aisearch/sidebar/status`).
///
/// Ref: `core.asar:renderer.js#m167121 (n2), core.asar:8642.js`.
///
/// # Responses
/// - `0`: Success - returns `data.default_open`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiSearchSidebarStatus {
    /// Action method (`method`, desktop client sends `"query"`).
    pub method: String,
    /// Content type (`content_type`, desktop client sends `"video"`).
    pub content_type: String,
}

impl Endpoint for AiSearchSidebarStatus {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aisearch/sidebar/status";
    type Response = AiSearchSidebarStatusResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("method", &self.method)
            .push("content_type", &self.content_type);
        Ok(form.into_form())
    }
}

/// Updates AI search user authorization/setting state (`/aisearch/userinfo/update`).
///
/// Ref: `core.asar:renderer.js#m167121 (LZ), core.asar:3334.js`.
///
/// # Responses
/// - `0`: Success - user setting updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiSearchUserInfoUpdate {
    /// Setting template type (`tpl_type`, e.g. `1001` for AI authorization).
    pub tpl_type: u32,
    /// Setting state (`status`, `0` = disabled, `1` = enabled).
    pub status: u32,
}

impl Endpoint for AiSearchUserInfoUpdate {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aisearch/userinfo/update";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("tpl_type", self.tpl_type)
            .push("status", self.status);
        Ok(query.into_vec())
    }
}

// ---------------------------------------------------------------------------
// AI Transcription & Notes (`/aitrans/*`, `/api/ainote/*`)
// ---------------------------------------------------------------------------

/// Language-grouped transcription segment list inside [`AiTransAudioApplyData`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiTransAudioContentGroup {
    /// Language code identifier (`lantype`).
    #[serde(default)]
    pub lantype: Option<String>,
    /// Transcription segment items (`content`).
    #[serde(default)]
    pub content: Vec<serde_json::Value>,
    /// Additional content group fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested `data` payload inside [`AiTransAudioApplyResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiTransAudioApplyData {
    /// Processing status code (`1` = pending, `2` = ready page, `3` = failed).
    #[serde(default)]
    pub res_code: Option<i64>,
    /// Current transcript page index (`page`).
    #[serde(default)]
    pub page: Option<u32>,
    /// Total transcript page count (`page_count`).
    #[serde(default)]
    pub page_count: Option<u32>,
    /// Completion flag (`finished`).
    #[serde(default)]
    pub finished: Option<serde_json::Value>,
    /// Detected original language identifier (`org_lan`).
    #[serde(default)]
    pub org_lan: Option<String>,
    /// Language-grouped transcript content (`content_list`).
    #[serde(default)]
    pub content_list: Vec<AiTransAudioContentGroup>,
    /// Additional audio transcription fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/aitrans/audio/apply`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiTransAudioApplyResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Transcription state and page payload (`data`).
    #[serde(default)]
    pub data: Option<AiTransAudioApplyData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Requests or polls paginated audio-to-text transcription (`/aitrans/audio/apply`).
///
/// Ref: `core.asar:8936.js (g._Ae)`.
///
/// # Responses
/// - `0`: Success - returns `data.res_code` (`1` = pending, `2` = page available, `3` = failed).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiTransAudioApply {
    /// File owner's user ID (`owner_uk`).
    pub owner_uk: u64,
    /// Audio/video file `fs_id` (`fs_id`).
    pub fs_id: u64,
    /// File MD5 checksum (`md5`).
    pub md5: String,
    /// File name (`file_name`).
    pub file_name: String,
    /// Transcript page index (`page`, `0`-based).
    pub page: u32,
    /// Whether this is the initial request (`is_first`, `1` = first, `0` = poll/next page).
    pub is_first: u32,
    /// Target translation language (`tolan`, empty string for original language).
    pub tolan: String,
}

impl Endpoint for AiTransAudioApply {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aitrans/audio/apply";
    type Response = AiTransAudioApplyResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("owner_uk", self.owner_uk)
            .push("fs_id", self.fs_id)
            .push("md5", &self.md5)
            .push("file_name", &self.file_name)
            .push("page", self.page)
            .push("is_first", self.is_first)
            .push("tolan", &self.tolan)
            .push("op_type", 8)
            .push("app_id", AppId::Personal);
        Ok(form.into_form())
    }
}

/// Operation method for `/aitrans/ppt/common`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AiTransPptCommonMethod {
    /// Query PPT extraction status (`method=status`).
    Status,
    /// Trigger PPT extraction (`method=apply`).
    Apply,
}

impl AiTransPptCommonMethod {
    /// Wire value for the `method` query parameter.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Apply => "apply",
        }
    }
}

/// Nested `data` payload inside [`AiTransPptCommonResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiTransPptCommonData {
    /// Feature ROI eligibility flag (`1` = eligible).
    #[serde(default)]
    pub roi_status: Option<i64>,
    /// Echoed operation method (`"status"` or `"apply"`).
    #[serde(default)]
    pub method: Option<String>,
    /// Status value for `method=status` (`100` = can apply, `200` = generating, `300` = generated, `400` = failed).
    #[serde(default)]
    pub ppt_status: Option<i64>,
    /// Status value for `method=apply` (`0` = fail, `100` = can apply, `200` = generating, `300` = generated).
    #[serde(default)]
    pub apply_status: Option<i64>,
    /// Optional server status message (`msg`).
    #[serde(default)]
    pub msg: Option<String>,
    /// Additional PPT extraction fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/aitrans/ppt/common`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiTransPptCommonResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// PPT extraction status payload (`data`).
    #[serde(default)]
    pub data: Option<AiTransPptCommonData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Checks or requests AI video-to-PPT extraction (`/aitrans/ppt/common`).
///
/// Ref: `core.asar:renderer.js#m960132 (hR)`.
///
/// # Responses
/// - `0`: Success - returns `data.roi_status`, `data.ppt_status`, and/or `data.apply_status`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiTransPptCommon {
    /// Operation method (`"status"` or `"apply"`).
    pub method: AiTransPptCommonMethod,
    /// Video file `fs_id` (`fsid`).
    pub fsid: u64,
    /// Share owner or file owner user ID (`share_uk`).
    pub share_uk: u64,
}

impl Endpoint for AiTransPptCommon {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aitrans/ppt/common";
    type Response = AiTransPptCommonResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", self.method.as_str())
            .push("fsid", self.fsid)
            .push("share_uk", self.share_uk)
            .push("client_type", "2");
        Ok(query.into_vec())
    }
}

/// Fetches generated AI video-to-PPT slides (`/aitrans/ppt/get`).
///
/// Ref: `app.asar:node_modules/@baidu/netdisk-video-course/dist/videocourse.js (Ya)`.
///
/// # Responses
/// - `0`: Success - returns extracted PPT payload in `data`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiTransPptGet {
    /// Video file `fs_id` (`fsid`).
    pub fsid: u64,
    /// Share owner or file owner user ID (`share_uk`).
    pub share_uk: u64,
}

impl Endpoint for AiTransPptGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aitrans/ppt/get";
    type Response = AiGenericDataResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("fsid", self.fsid)
            .push("share_uk", self.share_uk)
            .push("client_type", "2");
        Ok(query.into_vec())
    }
}

/// AI note task/record item shared by `/api/ainote/create` and `/api/ainote/list`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiNoteRecordItem {
    /// Created note identifier (`note_id`).
    #[serde(default)]
    pub note_id: Option<serde_json::Value>,
    /// Note processing status (`1` indicates polling continues).
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional note record fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/api/ainote/create`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiNoteCreateResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Created note summary (`data`).
    #[serde(default)]
    pub data: Option<AiNoteRecordItem>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Creates an AI audio note generation task (`/api/ainote/create`).
///
/// Ref: `core.asar:8936.js (g.L$S)`.
///
/// # Responses
/// - `0`: Success - returns `data.note_id` and `data.status`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiNoteCreate {
    /// File owner's user ID (`owner_uk`).
    pub owner_uk: u64,
    /// Target file `fs_id` (`fsid`).
    pub fsid: u64,
    /// File name (`name`).
    pub name: String,
}

impl Endpoint for AiNoteCreate {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ainote/create";
    type Response = AiNoteCreateResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("owner_uk", self.owner_uk)
            .push("fsid", self.fsid)
            .push("name", &self.name)
            .push("type", 5)
            .push("op_type", 8)
            .push("app_id", AppId::Personal);
        Ok(query.into_vec())
    }
}

/// Nested `data` payload inside [`AiNoteListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiNoteListData {
    /// Note record items (`result`).
    #[serde(default)]
    pub result: Vec<AiNoteRecordItem>,
    /// Additional note list fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/api/ainote/list`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiNoteListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Note record list payload (`data`).
    #[serde(default)]
    pub data: Option<AiNoteListData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists AI note records for a file (`/api/ainote/list`).
///
/// Ref: `core.asar:8936.js (g.lkB)`.
///
/// # Responses
/// - `0`: Success - returns `data.result` with `note_id` and `status`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiNoteList {
    /// Target file `fs_id` (`fsid`).
    pub fsid: u64,
    /// Page number (`page`, desktop client sends `1`).
    pub page: u32,
    /// Page size (`num`, desktop client sends `1`).
    pub num: u32,
    /// Sort direction (`desc`, desktop client sends `0`).
    pub desc: u32,
    /// Comma-separated or single note ID string (`note_ids`).
    pub note_ids: String,
}

impl Endpoint for AiNoteList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ainote/list";
    type Response = AiNoteListResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("type", 0)
            .push("fsid", self.fsid)
            .push("page", self.page)
            .push("num", self.num)
            .push("desc", self.desc)
            .push("op_type", 8)
            .push("note_ids", &self.note_ids)
            .push("app_id", AppId::Personal);
        Ok(form.into_form())
    }
}

// ---------------------------------------------------------------------------
// Intelligent Search (`/api/intelligent/*`, `/mid_enterprise_v2/api/intelligent/*`)
// ---------------------------------------------------------------------------

/// Nested `data` payload inside [`AiIntelligentAikuSearchResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiIntelligentListData {
    /// Matching search result items (`list`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional search data fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/api/intelligent/aikusearch`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiIntelligentAikuSearchResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Search result payload (`data`).
    #[serde(default)]
    pub data: Option<AiIntelligentListData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Shared response envelope for intelligent search endpoints returning top-level `list`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiIntelligentListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Matching search result items (`list`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional search metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Runs AI knowledge search across Netdisk content (`/api/intelligent/aikusearch`).
///
/// Ref: `core.asar:renderer.js#m173242 (xQ), core.asar:6780.js`.
///
/// # Responses
/// - `0`: Success - returns matching entries in `data.list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiIntelligentAikuSearch {
    /// Search query (`query`).
    pub query: String,
    /// Search keyword (`key`).
    pub key: String,
    /// Category filter (`category`).
    pub category: String,
    /// Directory scope path (`path`).
    pub path: String,
    /// Search across all files flag (`is_all`).
    pub is_all: u32,
    /// Page number (`page`).
    pub page: u32,
    /// Results per page (`num`).
    pub num: u32,
}

impl Endpoint for AiIntelligentAikuSearch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/intelligent/aikusearch";
    type Response = AiIntelligentAikuSearchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("query", &self.query)
            .push("key", &self.key)
            .push("category", &self.category)
            .push("path", &self.path)
            .push("is_all", self.is_all)
            .push("page", self.page)
            .push("num", self.num);
        Ok(query.into_vec())
    }
}

/// Runs intelligent category-based search (`/api/intelligent/categorysearch`).
///
/// Ref: `core.asar:1857.js#m22005 (y), core.asar:6780.js`.
///
/// # Responses
/// - `0`: Success - returns matching entries in `list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiIntelligentCategorySearch {
    /// Search query (`query`).
    pub query: String,
    /// Search keyword (`key`).
    pub key: String,
    /// Category filter (`category`).
    pub category: String,
    /// Directory scope path (`path`).
    pub path: String,
    /// Search across all files flag (`is_all`).
    pub is_all: u32,
    /// Page number (`page`).
    pub page: u32,
    /// Results per page (`num`).
    pub num: u32,
}

impl Endpoint for AiIntelligentCategorySearch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/intelligent/categorysearch";
    type Response = AiIntelligentListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("query", &self.query)
            .push("key", &self.key)
            .push("category", &self.category)
            .push("path", &self.path)
            .push("is_all", self.is_all)
            .push("page", self.page)
            .push("num", self.num);
        Ok(query.into_vec())
    }
}

/// Runs intelligent image-content semantic search (`/api/intelligent/imgcontentsearch`).
///
/// Ref: `core.asar:1857.js#m22005 (d), core.asar:6780.js`.
///
/// # Responses
/// - `0`: Success - returns matching entries in `list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiIntelligentImgContentSearch {
    /// Search query (`query`).
    pub query: String,
    /// Search keyword (`key`).
    pub key: String,
    /// Category filter (`category`).
    pub category: String,
    /// Directory scope path (`path`).
    pub path: String,
    /// Search across all files flag (`is_all`, helper defaults to `1`).
    pub is_all: u32,
    /// Page number (`page`).
    pub page: u32,
    /// Results per page (`num`).
    pub num: u32,
}

impl Endpoint for AiIntelligentImgContentSearch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/intelligent/imgcontentsearch";
    type Response = AiIntelligentListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("query", &self.query)
            .push("key", &self.key)
            .push("category", &self.category)
            .push("path", &self.path)
            .push("is_all", self.is_all)
            .push("page", self.page)
            .push("num", self.num);
        Ok(query.into_vec())
    }
}

/// Runs intelligent OCR text search across images (`/api/intelligent/ocrsearch`).
///
/// Ref: `core.asar:1857.js#m22005 (h), core.asar:6780.js`.
///
/// # Responses
/// - `0`: Success - returns matching entries in `list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiIntelligentOcrSearch {
    /// Search query (`query`).
    pub query: String,
    /// Search keyword (`key`).
    pub key: String,
    /// Category filter (`category`).
    pub category: String,
    /// Directory scope path (`path`).
    pub path: String,
    /// Search across all files flag (`is_all`, helper defaults to `1`).
    pub is_all: u32,
    /// Page number (`page`).
    pub page: u32,
    /// Results per page (`num`).
    pub num: u32,
}

impl Endpoint for AiIntelligentOcrSearch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/intelligent/ocrsearch";
    type Response = AiIntelligentListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("query", &self.query)
            .push("key", &self.key)
            .push("category", &self.category)
            .push("path", &self.path)
            .push("is_all", self.is_all)
            .push("page", self.page)
            .push("num", self.num);
        Ok(query.into_vec())
    }
}

/// Searches enterprise images by reference image `fs_id`s (`/mid_enterprise_v2/api/intelligent/searchbyimg`).
///
/// Ref: `core.asar:1857.js (T.o2), core.asar:renderer.js#m926982`.
///
/// # Responses
/// - `0`: Success - returns matching image entries in `list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseSearchByImg {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Comma-separated reference image `fs_id` values (`fs_ids`).
    pub fs_ids: String,
    /// Maximum results to return (`limit`, desktop client sends `100`).
    pub limit: u32,
    /// Directory scope path (`path`).
    pub path: String,
    /// Search across all files flag (`is_all`).
    pub is_all: u32,
    /// Optional start timestamp filter (`start_time`).
    pub start_time: Option<i64>,
    /// Optional end timestamp filter (`end_time`).
    pub end_time: Option<i64>,
    /// Optional tag ID filter (`tag_ids`).
    pub tag_ids: Option<String>,
}

impl Endpoint for EnterpriseSearchByImg {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/intelligent/searchbyimg";
    type Response = AiIntelligentListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("fs_ids", &self.fs_ids)
            .push("limit", self.limit)
            .push("path", &self.path)
            .push("is_all", self.is_all)
            .push_opt("start_time", self.start_time)
            .push_opt("end_time", self.end_time)
            .push_opt("tag_ids", self.tag_ids.as_deref());
        Ok(query.into_vec())
    }
}

/// Nested `data` payload inside [`EnterpriseVideoSearchResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseVideoSearchData {
    /// Alternate video search result list (`res_list`, each item may contain `bvideo_subtitles`).
    #[serde(default)]
    pub res_list: Vec<serde_json::Value>,
    /// Additional video search data fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/mid_enterprise_v2/api/intelligent/videosearch`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseVideoSearchResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Video search hit items (`list`, each item may contain `bvideo_subtitles`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Nested fallback payload containing `res_list`.
    #[serde(default)]
    pub data: Option<EnterpriseVideoSearchData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Searches enterprise video subtitles/content (`/mid_enterprise_v2/api/intelligent/videosearch`).
///
/// Desktop helper `core.asar:1857.js#m22005 (u)` appends all arguments as query parameters
/// (with defaults `app_id=24029990`, `category=1`) and sends an empty `POST` body.
///
/// Ref: `core.asar:1857.js#m22005 (u), core.asar:5239.js, core.asar:6780.js`.
///
/// # Responses
/// - `0`: Success - returns matches in `list` or `data.res_list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseVideoSearch {
    /// Search query (`query`).
    pub query: String,
    /// Media category filter (`category`, defaults to `1` in desktop client).
    pub category: u32,
    /// Optional single video `fs_id` scope (`fs_id`).
    pub fs_id: Option<u64>,
    /// Optional search keyword (`key`).
    pub key: Option<String>,
    /// Optional directory scope path (`path`).
    pub path: Option<String>,
    /// Optional search-all flag (`is_all`).
    pub is_all: Option<u32>,
    /// Optional page number (`page`).
    pub page: Option<u32>,
    /// Optional results per page (`num`).
    pub num: Option<u32>,
}

impl Endpoint for EnterpriseVideoSearch {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/intelligent/videosearch";
    type Response = EnterpriseVideoSearchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("category", self.category)
            .push("query", &self.query)
            .push_opt("fs_id", self.fs_id)
            .push_opt("key", self.key.as_deref())
            .push_opt("path", self.path.as_deref())
            .push_opt("is_all", self.is_all)
            .push_opt("page", self.page)
            .push_opt("num", self.num);
        Ok(query.into_vec())
    }
}

// ---------------------------------------------------------------------------
// AI Study & Learning (`/api/study/*`, `/learn/query/*`)
// ---------------------------------------------------------------------------

/// Nested `data` payload inside [`AiStudyEasyLearnSniffResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiStudyEasyLearnSniffData {
    /// Sniff status (`200` = exhausted, `201` = shown today, `300` = display prompt).
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional sniff response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/api/study/easylearn/sniff`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiStudyEasyLearnSniffResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Sniff result payload (`data`).
    #[serde(default)]
    pub data: Option<AiStudyEasyLearnSniffData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Checks whether to display the EasyLearn prompt for a directory (`/api/study/easylearn/sniff`).
///
/// Sent as JSON (`nodecodeURIComponent: true` in `core.asar:2842.js`).
///
/// Ref: `core.asar:2842.js`.
///
/// # Responses
/// - `0`: Success - returns `data.status` (`200` = exhausted, `201` = shown today, `300` = show).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiStudyEasyLearnSniff {
    /// Directory path to inspect (`path`).
    pub path: String,
    /// Entry scene code (`scene`, desktop client sends `1`).
    pub scene: u32,
}

impl Endpoint for AiStudyEasyLearnSniff {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/study/easylearn/sniff";
    type Response = AiStudyEasyLearnSniffResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "path": self.path,
            "scene": self.scene,
        })))
    }
}

/// Content source filter for `/api/study/moments/info` (`core.asar:renderer.js#m702616`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum AiMomentsSource {
    /// All AI moments sections (`0`).
    #[default]
    All = 0,
    /// Abstract section (`1`).
    Abstract = 1,
    /// Chapter section (`2`).
    Chapter = 2,
    /// Moments/highlights section (`3`).
    Moments = 3,
    /// Roles section (`4`).
    Roles = 4,
    /// User marks section (`5`).
    UserMark = 5,
}

/// Triggers AI moments generation for a video (`/api/study/moments/generate`).
///
/// Sent as JSON (`nodecodeURIComponent: true` in `core.asar:renderer.js#m56541`).
///
/// Ref: `core.asar:renderer.js#m56541 (bY), core.asar:renderer.js#m702616`.
///
/// # Responses
/// - `0`: Success - generation started.
/// - `6006`: `GENERATE_CREATE_FAILED`.
/// - `6007`: `GENERATE_DURATION_TOO_SHORT`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiStudyMomentsGenerate {
    /// Video file `fs_id` (`fsid`).
    pub fsid: u64,
    /// Generation scene identifier (`scene`).
    pub scene: u32,
    /// Video owner's user ID (`owner_uk`).
    pub owner_uk: u64,
}

impl Endpoint for AiStudyMomentsGenerate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/study/moments/generate";
    type Response = AiGenericDataResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "fsid": self.fsid,
            "scene": self.scene,
            "owner_uk": self.owner_uk,
        })))
    }
}

/// Nested `data` payload inside [`AiStudyMomentsInfoResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiStudyMomentsInfoData {
    /// AI moments task status (`status`).
    #[serde(default)]
    pub status: Option<serde_json::Value>,
    /// Additional moments content fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/api/study/moments/info`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiStudyMomentsInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Moments info payload (`data`).
    #[serde(default)]
    pub data: Option<AiStudyMomentsInfoData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Fetches AI moments information for a video (`/api/study/moments/info`).
///
/// Ref: `core.asar:renderer.js#m56541 (KA), core.asar:renderer.js#m702616`.
///
/// # Responses
/// - `0`: Success - returns `data.status` and requested moments sections.
/// - `6001`: `INFO_PCS_ERROR`.
/// - `6003`: `INFO_USER_MARK_ERROR`.
/// - `6004`: `INFO_MOMENTS_ERROR`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiStudyMomentsInfo {
    /// Video file `fs_id` (`fsid`).
    pub fsid: u64,
    /// Video owner's user ID (`owner_uk`).
    pub owner_uk: u64,
    /// Section filter (`source`, desktop client sends `0` = `All`).
    pub source: AiMomentsSource,
}

impl Endpoint for AiStudyMomentsInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/study/moments/info";
    type Response = AiStudyMomentsInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("fsid", self.fsid)
            .push("owner_uk", self.owner_uk)
            .push("source", self.source as u32);
        Ok(query.into_vec())
    }
}

/// Updates AI moments user auto-enable setting (`/api/study/moments/setting`).
///
/// Sent as JSON (`nodecodeURIComponent: true` in `core.asar:renderer.js#m56541`).
///
/// Ref: `core.asar:renderer.js#m56541 (Ub)`.
///
/// # Responses
/// - `0`: Success - setting updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiStudyMomentsSetting {
    /// Whether AI moments should auto-enable (`auto_enable`).
    pub auto_enable: bool,
}

impl Endpoint for AiStudyMomentsSetting {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/study/moments/setting";
    type Response = AiGenericDataResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "auto_enable": self.auto_enable,
        })))
    }
}

/// Nested `data` payload inside [`AiStudyMomentsUserCfgResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiStudyMomentsUserCfgData {
    /// Whether AI moments auto-enable is turned on (`auto_enable`).
    #[serde(default)]
    pub auto_enable: Option<serde_json::Value>,
    /// Additional user configuration fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/api/study/moments/usercfg`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiStudyMomentsUserCfgResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// User configuration payload (`data`).
    #[serde(default)]
    pub data: Option<AiStudyMomentsUserCfgData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries AI moments user configuration for a video (`/api/study/moments/usercfg`).
///
/// Ref: `core.asar:renderer.js#m56541 (D6), core.asar:renderer.js#m702616`.
///
/// # Responses
/// - `0`: Success - returns `data.auto_enable`.
/// - `6005`: `USERCFG_QUERY_FAILED`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiStudyMomentsUserCfg {
    /// Video file `fs_id` (`fsid`).
    pub fsid: u64,
}

impl Endpoint for AiStudyMomentsUserCfg {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/study/moments/usercfg";
    type Response = AiStudyMomentsUserCfgResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("fsid", self.fsid);
        Ok(query.into_vec())
    }
}

/// Queries learning-tool ROI eligibility information for files (`/learn/query/roiinfo`).
///
/// Desktop helper sends `from=4`, `owner_uk`, and `fs_ids=[...]` as query parameters with an empty `POST` body.
///
/// Ref: `core.asar:renderer.js#m960132 (zc)`.
///
/// # Responses
/// - `0`: Success - returns ROI eligibility payload in `data`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiLearnQueryRoiInfo {
    /// Owner's user ID (`owner_uk`).
    pub owner_uk: u64,
    /// Target file `fs_id` values serialized as JSON array (`fs_ids`).
    pub fs_ids: Vec<u64>,
}

impl Endpoint for AiLearnQueryRoiInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/learn/query/roiinfo";
    type Response = AiGenericDataResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("from", 4)
            .push("owner_uk", self.owner_uk)
            .push_json("fs_ids", &self.fs_ids)?;
        Ok(query.into_vec())
    }
}

/// Display strategy object inside [`AiLearnStrategyModule`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiLearnDisplayStrategy {
    /// Whether the module should be enabled (`enable`).
    #[serde(default)]
    pub enable: Option<serde_json::Value>,
    /// Additional display strategy fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Module strategy item inside [`AiLearnQueryStrategyData`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiLearnStrategyModule {
    /// Module identifier name (`module_name`).
    #[serde(default)]
    pub module_name: Option<String>,
    /// Display strategy settings (`display_strategy`).
    #[serde(default)]
    pub display_strategy: Option<AiLearnDisplayStrategy>,
    /// Additional module fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested `data` payload inside [`AiLearnQueryStrategyResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiLearnQueryStrategyData {
    /// Module strategy entries (`module_info`).
    #[serde(default)]
    pub module_info: Vec<AiLearnStrategyModule>,
    /// Additional strategy response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/learn/query/strategy`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiLearnQueryStrategyResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Strategy payload (`data`).
    #[serde(default)]
    pub data: Option<AiLearnQueryStrategyData>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries video-player learning tool display strategies (`/learn/query/strategy`).
///
/// Query params: `resource_type=0`, `from="pause"`, `query_type=0`, `op_uk`.
/// JSON body (`nodecodeURIComponent: true`): `{"resource_info":{"file_info":{"data_type":0,"uk":...,"fsid":...}}}`.
///
/// Ref: `core.asar:renderer.js#m960132, video_player.asar:renderer.js#m89501`.
///
/// # Responses
/// - `0`: Success - returns `data.module_info`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiLearnQueryStrategy {
    /// Operator and file owner user ID (`op_uk` and `resource_info.file_info.uk`).
    pub uk: u64,
    /// Target video file `fs_id` (`resource_info.file_info.fsid`).
    pub fsid: u64,
}

impl Endpoint for AiLearnQueryStrategy {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/learn/query/strategy";
    type Response = AiLearnQueryStrategyResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("resource_type", 0)
            .push("from", "pause")
            .push("query_type", 0)
            .push("op_uk", self.uk);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "resource_info": {
                "file_info": {
                    "data_type": 0,
                    "uk": self.uk,
                    "fsid": self.fsid,
                }
            }
        })))
    }
}

// ---------------------------------------------------------------------------
// RichSearch Subtitles & Fulltext (`/richsearch/*`, `/transapi/*`)
// ---------------------------------------------------------------------------

/// Operation method for `/richsearch/autosubtitle/common`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AiAutoSubtitleMethod {
    /// Query subtitle generation status (`method=status`).
    Status,
    /// Apply for subtitle generation (`method=apply`).
    Apply,
}

impl AiAutoSubtitleMethod {
    /// Wire value for the `method` query parameter.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Apply => "apply",
        }
    }
}

/// Subtitle status details inside [`RichSearchAutoSubtitleRes`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RichSearchSubtitleStatus {
    /// Remaining subtitle quota count (`residue_count`).
    #[serde(default)]
    pub residue_count: Option<i64>,
    /// Current subtitle state (`0`, `1`, `100`, `200`, `300`).
    #[serde(default)]
    pub current_status: Option<i64>,
    /// Additional subtitle status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested `res` payload inside [`RichSearchAutoSubtitleCommonResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RichSearchAutoSubtitleRes {
    /// Subtitle status details (`subtitle_status`).
    #[serde(default)]
    pub subtitle_status: Option<RichSearchSubtitleStatus>,
    /// Feature ROI eligibility flag (`1` = eligible).
    #[serde(default)]
    pub roi_status: Option<i64>,
    /// User entitlement type (`1` = eligible/SVIP).
    #[serde(default)]
    pub user_type: Option<i64>,
    /// Additional subtitle result fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response for `/richsearch/autosubtitle/common`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RichSearchAutoSubtitleCommonResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Subtitle status payload (`res`).
    #[serde(default)]
    pub res: Option<RichSearchAutoSubtitleRes>,
    /// Additional response metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries or triggers AI auto-subtitle generation (`/richsearch/autosubtitle/common`).
///
/// Ref: `core.asar:5997.js (j.$4B), core.asar:renderer.js#m960132`.
///
/// # Responses
/// - `0`: Success - returns `res.subtitle_status`, `res.roi_status`, and `res.user_type`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct RichSearchAutoSubtitleCommon {
    /// Operation method (`"status"` or `"apply"`).
    pub method: AiAutoSubtitleMethod,
    /// Video file `fs_id` (`fsid`).
    pub fsid: u64,
    /// Share owner or file owner user ID (`share_uk`).
    pub share_uk: u64,
    /// Caller source identifier (`from`: `core.asar:5997.js` sends `0`, `core.asar:renderer.js#m960132` sends `2`).
    pub from: u32,
}

impl Endpoint for RichSearchAutoSubtitleCommon {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/richsearch/autosubtitle/common";
    type Response = RichSearchAutoSubtitleCommonResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", self.method.as_str())
            .push("fsid", self.fsid)
            .push("share_uk", self.share_uk)
            .push("from", self.from)
            .push("client_type", "2");
        Ok(query.into_vec())
    }
}

/// Response for `/richsearch/fulltext/userinfo`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RichSearchFullTextUserInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Current full-text search permission state (`state_msg`, returned when `operator=1`).
    #[serde(default)]
    pub state_msg: Option<serde_json::Value>,
    /// Application result code (`apply_msg`, `1` = success when `operator=2`).
    #[serde(default)]
    pub apply_msg: Option<serde_json::Value>,
    /// Additional user info fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries or applies for full-text document search access (`/richsearch/fulltext/userinfo`).
///
/// Ref: `core.asar:renderer.js#m229601 (b_), core.asar:9734.js`.
///
/// # Responses
/// - `0`: Success - returns `state_msg` (`operator=1`) or `apply_msg` (`operator=2`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct RichSearchFullTextUserInfo {
    /// Operation code (`operator`: `1` = query status, `2` = apply).
    pub operator: u32,
    /// Caller source identifier (`source`, default `2` in helper; `1` or `2` on apply).
    pub source: u32,
}

impl Endpoint for RichSearchFullTextUserInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/richsearch/fulltext/userinfo";
    type Response = RichSearchFullTextUserInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("operator", self.operator)
            .push("source", self.source);
        Ok(query.into_vec())
    }
}

/// Requests AI correction/translation for auto-generated subtitles (`/transapi/autosubtitle/correct`).
///
/// Ref: `core.asar:5997.js (j.MgW)`.
///
/// # Responses
/// - `0`: Success - subtitle correction/translation requested.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AiTransAutoSubtitleCorrect {
    /// File owner's user ID (`owner_uk`).
    pub owner_uk: u64,
    /// Video file `fs_id` (`fsid`).
    pub fsid: u64,
    /// File MD5 checksum (`md5`).
    pub md5: String,
    /// Source subtitle language (`language_original`).
    pub language_original: String,
    /// Target subtitle language (`language_expect`).
    pub language_expect: String,
}

impl Endpoint for AiTransAutoSubtitleCorrect {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/transapi/autosubtitle/correct";
    type Response = AiGenericDataResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("owner_uk", self.owner_uk)
            .push("fsid", self.fsid)
            .push("md5", &self.md5)
            .push("language_original", &self.language_original)
            .push("language_expect", &self.language_expect);
        Ok(query.into_vec())
    }
}
