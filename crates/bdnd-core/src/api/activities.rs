//! Promotional activities, channel banners, unread notification counters, coins/check-in,
//! reward center, recommendation suggestions, and template endpoints.

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

/// Fetches activity/campaign configuration entries by `conf_key` (`/act/api/conf`).
///
/// Ref: `browserengine.dll @ 0x180adfdf0`.
///
/// # Responses
///
/// - `0`: Success - returns activity configuration map under `data`.
///
/// # Example
/// ```ignore
/// let conf = client.execute(&activities::ActConf {
///     conf_key: Some("pc_buy".into()),
///     method: Some("get".into()),
///     channel: None,
/// }).await?;
/// ```
///
/// # See also
/// - [`ActBchannelList`]
/// - [`NoticeNewNum`]
#[derive(Debug, Clone, Default)]
pub struct ActConf {
    /// Optional campaign configuration key (`conf_key`, e.g. `pc_buy`).
    pub conf_key: Option<String>,
    /// Optional configuration action selector (`method`).
    pub method: Option<String>,
    /// Optional client distribution channel override (`channel`).
    pub channel: Option<String>,
}

/// Response payload for [`ActConf`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActConfResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Returned activity configuration payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional campaign metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ActConf {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/act/api/conf";
    type Response = ActConfResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push_opt("conf_key", self.conf_key.as_deref())
            .push_opt("method", self.method.as_deref())
            .push_opt("channel", self.channel.as_deref());
        Ok(query.into_vec())
    }
}

/// Lists promotional banner/channel entries (`/act/v2/bchannel/list`).
///
/// Ref: `browserengine.dll @ 0x180adfdf0`.
///
/// # Responses
///
/// - `0`: Success - returns channel entries inside `data` or `list`.
///
/// # Example
/// ```ignore
/// let channels = client.execute(&activities::ActBchannelList {}).await?;
/// ```
///
/// # See also
/// - [`ActConf`]
#[derive(Debug, Clone, Default)]
pub struct ActBchannelList {}

/// Response payload for [`ActBchannelList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActBchannelListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Banner/channel entry list (`list[]`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Optional nested payload wrapper (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional banner metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ActBchannelList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/act/v2/bchannel/list";
    type Response = ActBchannelListResponse;
}

/// Queries the user's unread notification badge count (`/notice/newnum`).
///
/// Note: The desktop renderer (`core.asar:renderer.js @ 6308745`) passes `?extra=1`.
///
/// Ref: `browserengine.dll @ 0x180adfdf0`.
///
/// # Responses
///
/// - `0`: Success - returns unread count payload.
///
/// # Example
/// ```ignore
/// let unread = client.execute(&activities::NoticeNewNum {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct NoticeNewNum {}

/// Response payload for [`NoticeNewNum`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NoticeNewNumResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Unread notification count (`num`).
    #[serde(default)]
    pub num: Option<u64>,
    /// Optional nested notification counter object (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional notification fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for NoticeNewNum {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/notice/newnum";
    type Response = NoticeNewNumResponse;
}

/// Fetches popup and side-activity entry configurations (`/act/api/activityentry`).
///
/// On Windows, the desktop renderer sends `GET /act/api/activityentry` with the standard
/// [`TransportProfile::PanDesktop`] query suffix (no extra endpoint-specific params). On
/// non-Windows platforms, the renderer additionally computes `time` (Unix seconds) and
/// `rand = MD5(bduss + "vfDeNX3gzCIcghw3HkZL0e6xlvtRXF71" + time)`.
///
/// Ref: `core.asar:renderer.js @ 7891523`.
///
/// # Responses
///
/// - `0`: Success - returns activity popup descriptors in `popup_list`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`ActConf`]
/// - [`ActBchannelList`]
#[derive(Debug, Clone, Default)]
pub struct ActActivityEntry {}

/// A single popup or banner entry returned in [`ActActivityEntryResponse::popup_list`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActPopupEntry {
    /// Display slot position identifier (e.g. `58` for side activity).
    #[serde(default)]
    pub show_position: Option<i64>,
    /// Target URL opened when clicking the popup or banner (`popup_content_url`).
    #[serde(default)]
    pub popup_content_url: Option<String>,
    /// Activity creative metadata object (e.g. containing `image_url`).
    #[serde(default)]
    pub activity_message: Option<serde_json::Value>,
    /// Additional popup configuration fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`ActActivityEntry`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActActivityEntryResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// List of active popup/banner activity entries (`popup_list[]`).
    #[serde(default)]
    pub popup_list: Vec<ActPopupEntry>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ActActivityEntry {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/act/api/activityentry";
    type Response = ActActivityEntryResponse;
}

/// Queries the user's activity prize history list (`/act/v2/component/prizelistv2`).
///
/// The desktop coin center (`core.asar:renderer.js`, module `419203`, export `fV`) calls this
/// endpoint with `ptid="[348911751532]"`, `page=1`, and `limit=10`.
///
/// Ref: `core.asar:renderer.js @ 6307012`.
///
/// # Responses
///
/// - `0`: Success - returns prize items in `data.list`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`CoinsSignInAward`]
/// - [`CoinsSignInList`]
#[derive(Debug, Clone, Default)]
pub struct ActPrizeListV2 {
    /// Prize-table activity identifier array encoded as JSON string (e.g. `"[348911751532]"`).
    pub ptid: String,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Maximum number of prize records per page (`limit`).
    pub limit: u32,
    /// Optional campaign configuration key filter (`conf_key`).
    pub conf_key: Option<String>,
}

/// Individual prize entry in [`ActPrizeListData::list`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActPrizeItem {
    /// Prize claim creation timestamp in Unix seconds (`ctime`).
    #[serde(default)]
    pub ctime: Option<i64>,
    /// Numeric prize type identifier (`type`).
    #[serde(default, rename = "type")]
    pub prize_type: Option<i64>,
    /// Display name of the awarded prize (`name`).
    #[serde(default)]
    pub name: Option<String>,
    /// Optional secondary prize subtype identifier (`type_sup`).
    #[serde(default)]
    pub type_sup: Option<serde_json::Value>,
    /// Additional prize record fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested `data` object inside [`ActPrizeListV2Response`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActPrizeListData {
    /// Claimed prize records (`list[]`).
    #[serde(default)]
    pub list: Vec<ActPrizeItem>,
    /// Additional pagination or metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`ActPrizeListV2`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActPrizeListV2Response {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Prize list payload wrapper (`data`).
    #[serde(default)]
    pub data: Option<ActPrizeListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ActPrizeListV2 {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/act/v2/component/prizelistv2";
    type Response = ActPrizeListV2Response;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("ptid", &self.ptid)
            .push("page", self.page)
            .push("limit", self.limit)
            .push_opt("conf_key", self.conf_key.as_deref());
        Ok(query.into_vec())
    }
}

/// Reads key-value entries from the activity component storage (`/act/v2/component/storageget`).
///
/// The desktop login-task helper (`core.asar:2842.js @ 2160564`) queries
/// `keys="pclogin_{uk}"`, `tid=463291754911`, and `ptid=873251754911`, expecting a string value
/// formatted as `"{task_id}_{task_from}"` that is then forwarded to [`TaskScoreSave`].
///
/// Ref: `core.asar:2842.js @ 2160564`.
///
/// # Responses
///
/// - `0`: Success - returns stored entries keyed by requested name inside `data`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`TaskScoreSave`]
#[derive(Debug, Clone, Default)]
pub struct ActStorageGet {
    /// Requested storage key name (e.g. `"pclogin_{uk}"`).
    pub keys: String,
    /// Activity task identifier (`tid`, e.g. `463291754911`).
    pub tid: u64,
    /// Activity prize-table / parent identifier (`ptid`, e.g. `873251754911`).
    pub ptid: u64,
}

/// Response payload for [`ActStorageGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActStorageGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Map of requested storage keys to stored values (`data`).
    #[serde(default)]
    pub data: BTreeMap<String, serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ActStorageGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/act/v2/component/storageget";
    type Response = ActStorageGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("keys", &self.keys)
            .push("tid", self.tid)
            .push("ptid", self.ptid);
        Ok(query.into_vec())
    }
}

/// Queries activity-specific user state flags (`/act/v2/uinfo/get`).
///
/// The desktop renderer (`core.asar:renderer.js @ 6312638`, module `229601`, export `KG`) calls
/// this endpoint with `action="new_user_365_real_status"`.
///
/// Ref: `core.asar:renderer.js @ 6312638`.
///
/// # Responses
///
/// - `0`: Success - returns requested user status fields under `data`.
/// - `!= 0`: Request failed; check `show_msg`.
#[derive(Debug, Clone, Default)]
pub struct ActUinfoGet {
    /// Action selector indicating which user status attribute to fetch (e.g. `"new_user_365_real_status"`).
    pub action: String,
}

/// Nested `data` object inside [`ActUinfoGetResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActUinfoData {
    /// Whether the user was active on the mobile app in the last 365 days (`new_user_365_real_status`).
    #[serde(default)]
    pub new_user_365_real_status: Option<serde_json::Value>,
    /// Additional action-specific user status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`ActUinfoGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActUinfoGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional human-readable error message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Action-specific user status payload (`data`).
    #[serde(default)]
    pub data: Option<ActUinfoData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ActUinfoGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/act/v2/uinfo/get";
    type Response = ActUinfoGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("action", &self.action);
        Ok(query.into_vec())
    }
}

/// Legacy template/CSRF token endpoint registered in the desktop URL table as `getbdstoken`
/// (`/api/get/template`).
///
/// Present in `core.asar` and `video_player.asar` URL tables with no active JS call sites
/// (superseded by `/api/loginStatus` returning `login_info.bdstoken`).
///
/// Ref: `core.asar:main.js @ 69624`.
///
/// # Responses
///
/// - `0`: Success - returns template/token data if served.
/// - `!= 0`: Request failed or endpoint deprecated.
#[derive(Debug, Clone, Default)]
pub struct GetTemplate {}

/// Response payload for [`GetTemplate`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetTemplateResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional error message (`errmsg`).
    #[serde(default, alias = "error_msg")]
    pub errmsg: Option<String>,
    /// Optional `bdstoken` value if returned directly at top level.
    #[serde(default)]
    pub bdstoken: Option<String>,
    /// Optional nested payload wrapper (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for GetTemplate {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/get/template";
    type Response = GetTemplateResponse;
}

/// Reports completion of an activity taskscore task (`/api/taskscore/tasksave`).
///
/// Sent as `application/x-www-form-urlencoded` (no `nodecodeURIComponent` flag in
/// `core.asar:2842.js @ 2160842`). The `token` field is computed as:
/// `MD5("{task_id}_{uk}_{rand}_{time}_ae82c240578eb391de93c2f4c3dfc3ba")`, where `rand` is the
/// desktop common-parameter `rand` value.
///
/// Ref: `core.asar:2842.js @ 2160842`.
///
/// # Responses
///
/// - `0`: Success - task completion recorded.
/// - `!= 0`: Request failed or invalid token/task.
///
/// # See also
/// - [`ActStorageGet`]
#[derive(Debug, Clone, Default)]
pub struct TaskScoreSave {
    /// Authenticated user's numeric `uk`.
    pub uk: u64,
    /// Activity task ID (parsed from the leading digits of [`ActStorageGet`] value).
    pub task_id: String,
    /// Unix timestamp in seconds used when computing `token`.
    pub time: u64,
    /// Task source suffix (substring after `_` in [`ActStorageGet`] value).
    pub task_from: String,
    /// Lowercase hex MD5 signature over `"{task_id}_{uk}_{rand}_{time}_ae82c240578eb391de93c2f4c3dfc3ba"`.
    pub token: String,
}

/// Response payload for [`TaskScoreSave`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TaskScoreSaveResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional error message (`errmsg`).
    #[serde(default, alias = "error_msg")]
    pub errmsg: Option<String>,
    /// Optional nested response payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for TaskScoreSave {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/taskscore/tasksave";
    type Response = TaskScoreSaveResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("uk", self.uk)
            .push("task_id", &self.task_id)
            .push("time", self.time)
            .push("task_from", &self.task_from)
            .push("token", &self.token);
        Ok(form.into_form())
    }
}

/// Fetches the user's coin/points center summary state (`/coins/center/home`).
///
/// The desktop renderer (`core.asar:renderer.js @ 6306725`, module `419203`, export `PE`) sends
/// `ptype=5` and `is_pc=1`.
///
/// Ref: `core.asar:renderer.js @ 6306725`.
///
/// # Responses
///
/// - `0`: Success - returns check-in and newbie status fields under `data`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`CoinsSignInV2`]
/// - [`CoinsSignInList`]
#[derive(Debug, Clone, Default)]
pub struct CoinsCenterHome {
    /// Product/platform type selector (`ptype`, desktop uses `5`).
    pub ptype: u32,
    /// Desktop PC client flag (`is_pc`, desktop uses `1`).
    pub is_pc: u8,
}

/// Nested `data` object inside [`CoinsCenterHomeResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsCenterHomeData {
    /// Whether the user has signed in today (`1` = signed in, `0` = not yet).
    #[serde(default)]
    pub signed: Option<i64>,
    /// Newbie campaign eligibility flag (`1` = newbie).
    #[serde(default)]
    pub is_newbie: Option<i64>,
    /// Newbie campaign end timestamp in Unix seconds (`0` if inactive).
    #[serde(default)]
    pub newbie_endtime: Option<i64>,
    /// Check-in UI/protocol version (`2` = new version).
    #[serde(default)]
    pub signin_version: Option<i64>,
    /// Whether the cumulative sign-in reward has been received (`1` = received).
    #[serde(default)]
    pub received_sign_reward: Option<i64>,
    /// Additional coin center summary fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`CoinsCenterHome`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsCenterHomeResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Coin center summary payload (`data`).
    #[serde(default)]
    pub data: Option<CoinsCenterHomeData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CoinsCenterHome {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/coins/center/home";
    type Response = CoinsCenterHomeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("ptype", self.ptype).push("is_pc", self.is_pc);
        Ok(query.into_vec())
    }
}

/// Claims a cumulative daily check-in reward milestone (`/coins/center/signinaward`).
///
/// The desktop renderer (`core.asar:renderer.js @ 6306944`, module `419203`, export `yX`) sends
/// `day` matching a milestone entry in [`CoinsSignInListData::reward_list`].
///
/// Ref: `core.asar:renderer.js @ 6306944`.
///
/// # Responses
///
/// - `0`: Success - returns awarded prize details in `data.prize.gift`.
/// - `36354`: Milestone reward already claimed or ineligible (handled explicitly by desktop client).
/// - `!= 0`: Request failed; check `error`.
///
/// # See also
/// - [`CoinsSignInList`]
/// - [`ActPrizeListV2`]
#[derive(Debug, Clone, Default)]
pub struct CoinsSignInAward {
    /// Cumulative sign-in milestone day count (`day`).
    pub day: u32,
}

/// Gift metadata inside [`CoinsAwardPrize::gift`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsAwardGift {
    /// Display title of the awarded gift (`title`).
    #[serde(default)]
    pub title: Option<String>,
    /// Numeric gift type identifier (`type`).
    #[serde(default, rename = "type")]
    pub gift_type: Option<i64>,
    /// Optional secondary gift subtype identifier (`type_sup`).
    #[serde(default)]
    pub type_sup: Option<serde_json::Value>,
    /// Additional gift descriptor fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Prize wrapper inside [`CoinsSignInAwardData::prize`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsAwardPrize {
    /// Awarded gift object (`gift`).
    #[serde(default)]
    pub gift: Option<CoinsAwardGift>,
    /// Additional prize wrapper fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested `data` object inside [`CoinsSignInAwardResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsSignInAwardData {
    /// Awarded prize payload (`prize`).
    #[serde(default)]
    pub prize: Option<CoinsAwardPrize>,
    /// Additional reward claim fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`CoinsSignInAward`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsSignInAwardResponse {
    /// API status code (`0` = success; `36354` = claim rejected/already claimed).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional error message (`error`).
    #[serde(default)]
    pub error: Option<String>,
    /// Reward claim payload (`data`).
    #[serde(default)]
    pub data: Option<CoinsSignInAwardData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CoinsSignInAward {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/coins/center/signinaward";
    type Response = CoinsSignInAwardResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("day", self.day);
        Ok(query.into_vec())
    }
}

/// Performs daily check-in at the coins center (`/coins/center/signinv2`).
///
/// The desktop renderer (`core.asar:renderer.js @ 6306811`, module `419203`, export `eD`) sends
/// `is_pc=1`.
///
/// Ref: `core.asar:renderer.js @ 6306811`.
///
/// # Responses
///
/// - `0`: Success - `data.signed == 0` indicates this call completed today's first check-in.
/// - `!= 0`: Request failed; check `error`.
///
/// # See also
/// - [`CoinsCenterHome`]
/// - [`CoinsSignInList`]
#[derive(Debug, Clone, Default)]
pub struct CoinsSignInV2 {
    /// Desktop PC client flag (`is_pc`, desktop uses `1`).
    pub is_pc: u8,
}

/// Nested `data` object inside [`CoinsSignInV2Response`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsSignInV2Data {
    /// Previous check-in status (`0` = first check-in today, `1` = already signed in).
    #[serde(default)]
    pub signed: Option<i64>,
    /// Additional check-in result fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`CoinsSignInV2`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsSignInV2Response {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional error message (`error`).
    #[serde(default)]
    pub error: Option<String>,
    /// Check-in result payload (`data`).
    #[serde(default)]
    pub data: Option<CoinsSignInV2Data>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CoinsSignInV2 {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/coins/center/signinv2";
    type Response = CoinsSignInV2Response;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("is_pc", self.is_pc);
        Ok(query.into_vec())
    }
}

/// Fetches the PC daily check-in calendar and milestone reward list (`/coins/pc/signinlist`).
///
/// The desktop renderer (`core.asar:renderer.js @ 6306882`, module `419203`, export `Ny`) sends
/// no endpoint-specific query parameters.
///
/// Ref: `core.asar:renderer.js @ 6306882`.
///
/// # Responses
///
/// - `0`: Success - returns check-in schedule (`signin_list` / `sign_list`) and milestones (`reward_list`).
/// - `!= 0`: Request failed; check `error`.
///
/// # See also
/// - [`CoinsSignInV2`]
/// - [`CoinsSignInAward`]
#[derive(Debug, Clone, Default)]
pub struct CoinsSignInList {}

/// Daily check-in entry inside [`CoinsSignInListData::signin_list`] or `sign_list`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsSignInDayItem {
    /// Numeric gift type identifier (`gift_type`).
    #[serde(default)]
    pub gift_type: Option<i64>,
    /// Human-readable reward description (`desc`).
    #[serde(default)]
    pub desc: Option<String>,
    /// Reward quantity or unit value (`unit`).
    #[serde(default)]
    pub unit: Option<serde_json::Value>,
    /// Whether this day has been checked in (`1` = signed, `0` = unsigned).
    #[serde(default)]
    pub signed: Option<i64>,
    /// Additional daily check-in fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Cumulative check-in reward milestone inside [`CoinsSignInListData::reward_list`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsAccumRewardItem {
    /// Required consecutive/cumulative check-in days (`days`).
    #[serde(default)]
    pub days: Option<u32>,
    /// Claim state code (`received`; e.g. cannot-claim / wait / received).
    #[serde(default)]
    pub received: Option<i64>,
    /// Additional milestone reward fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested `data` object inside [`CoinsSignInListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsSignInListData {
    /// Current 1-based day index in the check-in cycle (`day`).
    #[serde(default)]
    pub day: Option<u32>,
    /// Total check-in days accumulated in the current cycle (`signin_days`).
    #[serde(default)]
    pub signin_days: Option<u32>,
    /// Daily check-in reward entries read by the Vuex store (`signin_list[]`).
    #[serde(default)]
    pub signin_list: Vec<CoinsSignInDayItem>,
    /// Daily check-in entries read by the header badge (`sign_list[]`).
    #[serde(default)]
    pub sign_list: Vec<CoinsSignInDayItem>,
    /// Cumulative milestone rewards (`reward_list[]`).
    #[serde(default)]
    pub reward_list: Vec<CoinsAccumRewardItem>,
    /// Additional check-in calendar fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`CoinsSignInList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoinsSignInListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional error message (`error`).
    #[serde(default)]
    pub error: Option<String>,
    /// Check-in list payload (`data`).
    #[serde(default)]
    pub data: Option<CoinsSignInListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CoinsSignInList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/coins/pc/signinlist";
    type Response = CoinsSignInListResponse;
}

/// Fetches recommended search query suggestions by scene (`/recommend/query/list`).
///
/// Sent as a JSON body (`nodecodeURIComponent: true` in `core.asar:renderer.js @ 6311488`,
/// module `229601`, export `W8`). Desktop callers send `{"scenes": ["normal_recommend"]}`.
///
/// Ref: `core.asar:renderer.js @ 6311488`.
///
/// # Responses
///
/// - `0`: Success - returns scene groups and suggestions under `data.query_list`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`RecommendYunyiduoPersonal`]
#[derive(Debug, Clone, Default)]
pub struct RecommendQueryList {
    /// Requested recommendation scene names (e.g. `vec!["normal_recommend".into()]`).
    pub scenes: Vec<String>,
}

/// Single search query suggestion inside [`RecommendQuerySceneGroup::recommendations`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecommendQueryItem {
    /// Suggestion identifier (`sug_id`).
    #[serde(default)]
    pub sug_id: Option<serde_json::Value>,
    /// Suggestion type code (`sug_type`).
    #[serde(default)]
    pub sug_type: Option<serde_json::Value>,
    /// Associated feature/function type (`function_type`).
    #[serde(default)]
    pub function_type: Option<serde_json::Value>,
    /// Query text executed when selected (`query`).
    #[serde(default)]
    pub query: Option<String>,
    /// Display query text shown in the search box (`show_query`).
    #[serde(default)]
    pub show_query: Option<String>,
    /// Additional suggestion metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Per-scene suggestion group inside [`RecommendQueryListData::query_list`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecommendQuerySceneGroup {
    /// Scene identifier (e.g. `"normal_recommend"`).
    #[serde(default)]
    pub scene: Option<String>,
    /// Suggested search queries for this scene (`recommendations[]`).
    #[serde(default)]
    pub recommendations: Vec<RecommendQueryItem>,
    /// Additional scene metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested `data` object inside [`RecommendQueryListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecommendQueryListData {
    /// Scene-grouped query suggestion lists (`query_list[]`).
    #[serde(default)]
    pub query_list: Vec<RecommendQuerySceneGroup>,
    /// Additional response data fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`RecommendQueryList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecommendQueryListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Query suggestion payload (`data`).
    #[serde(default)]
    pub data: Option<RecommendQueryListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RecommendQueryList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/recommend/query/list";
    type Response = RecommendQueryListResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "scenes": self.scenes,
        })))
    }
}

/// Fetches personalized Yunyiduo recommendations (`/recommend/yunyiduo/personal`).
///
/// Wrapped in `core.asar:renderer.js @ 6314291` (module `229601`, export `uK`) as a passthrough
/// `GET` accepting arbitrary query parameters; also listed in the native-engine allowlist at
/// `core.asar:main.js @ 277354`.
///
/// Ref: `core.asar:renderer.js @ 6314291`.
///
/// # Responses
///
/// - `0`: Success - returns personalized recommendation payload under `data`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`RecommendQueryList`]
#[derive(Debug, Clone, Default)]
pub struct RecommendYunyiduoPersonal {
    /// Optional caller-supplied query parameters forwarded verbatim.
    pub extra_params: BTreeMap<String, String>,
}

/// Response payload for [`RecommendYunyiduoPersonal`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecommendYunyiduoPersonalResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional error message (`errmsg`).
    #[serde(default, alias = "error_msg")]
    pub errmsg: Option<String>,
    /// Personalized recommendation payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RecommendYunyiduoPersonal {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/recommend/yunyiduo/personal";
    type Response = RecommendYunyiduoPersonalResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.extend_map(&self.extra_params);
        Ok(query.into_vec())
    }
}

/// Reward center task type IDs defined in `core.asar:renderer.js @ 6317556` (module `106715`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum RewardTaskType {
    /// File download task (`1` / `"download"`).
    #[default]
    Download = 1,
    /// File upload task (`2` / `"upload"`).
    Upload = 2,
    /// Share link task (`3` / `"share"`).
    Share = 3,
    /// Share link transfer/save task (`4` / `"transit"`).
    Transit = 4,
    /// Video playback task (`5` / `"video"`).
    Video = 5,
    /// Auto-backup task (`6` / `"backup"`).
    Backup = 6,
    /// Search task (`7` / `"search"`).
    Search = 7,
    /// Knowledge base task (`8` / `"knowledge"`).
    Knowledge = 8,
}

impl RewardTaskType {
    /// Numeric wire ID (`1..=8`).
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Symbolic task alias used by the desktop reward center module (`"download"`..`"knowledge"`).
    pub const fn as_alias(self) -> &'static str {
        match self {
            Self::Download => "download",
            Self::Upload => "upload",
            Self::Share => "share",
            Self::Transit => "transit",
            Self::Video => "video",
            Self::Backup => "backup",
            Self::Search => "search",
            Self::Knowledge => "knowledge",
        }
    }
}

impl fmt::Display for RewardTaskType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u8())
    }
}

impl From<RewardTaskType> for String {
    fn from(value: RewardTaskType) -> Self {
        value.to_string()
    }
}

/// Nested status payload inside [`RewardCenterParticipateResponse`] and
/// [`RewardCenterUnparticipateResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RewardCenterStatusData {
    /// Numeric task participation/completion status (`status`).
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Enrolls the user in a reward center task (`/reward/center/participate`).
///
/// Sent as a JSON body (`nodecodeURIComponent: true` in `core.asar:renderer.js @ 6317363`,
/// module `106715`, export `ZM`). Accepts numeric task IDs (`"1"`..`"8"`, see [`RewardTaskType`]).
///
/// Ref: `core.asar:renderer.js @ 6317363`.
///
/// # Responses
///
/// - `0`: Success - returns updated participation status in `data.status`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`RewardCenterReport`]
/// - [`RewardCenterUnparticipate`]
#[derive(Debug, Clone, Default)]
pub struct RewardCenterParticipate {
    /// Reward task identifier (`"1"`..`"8"`, matching [`RewardTaskType`]).
    pub task_id: String,
}

/// Response payload for [`RewardCenterParticipate`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RewardCenterParticipateResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Participation status payload (`data`).
    #[serde(default)]
    pub data: Option<RewardCenterStatusData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RewardCenterParticipate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/reward/center/participate";
    type Response = RewardCenterParticipateResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "task_id": self.task_id,
        })))
    }
}

/// Reports completion of a reward center task and claims storage reward (`/reward/center/report`).
///
/// Sent as a JSON body (`nodecodeURIComponent: true` in `core.asar:renderer.js @ 6317161`,
/// module `106715`, export `Z2`). Accepts numeric task IDs (`"1"`..`"8"`, see [`RewardTaskType`]).
///
/// Ref: `core.asar:renderer.js @ 6317161`.
///
/// # Responses
///
/// - `0`: Success - returns task `status` and awarded `reward_gb` under `data`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`RewardCenterParticipate`]
/// - [`RewardCenterUnparticipate`]
#[derive(Debug, Clone, Default)]
pub struct RewardCenterReport {
    /// Reward task identifier (`"1"`..`"8"`, matching [`RewardTaskType`]).
    pub task_id: String,
}

/// Nested `data` object inside [`RewardCenterReportResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RewardCenterReportData {
    /// Resulting task status code (`status`).
    #[serde(default)]
    pub status: Option<i64>,
    /// Awarded storage capacity in gigabytes (`reward_gb`, defaults to `0`).
    #[serde(default)]
    pub reward_gb: Option<f64>,
    /// Additional reward report fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`RewardCenterReport`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RewardCenterReportResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Task completion and reward payload (`data`).
    #[serde(default)]
    pub data: Option<RewardCenterReportData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RewardCenterReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/reward/center/report";
    type Response = RewardCenterReportResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "task_id": self.task_id,
        })))
    }
}

/// Unenrolls the user from a reward center task (`/reward/center/unparticipate`).
///
/// Sent as a JSON body (`nodecodeURIComponent: true` in `core.asar:renderer.js @ 6317556`,
/// module `106715`, export `En`). Accepts numeric task IDs (`"1"`..`"8"`, see [`RewardTaskType`]).
///
/// Ref: `core.asar:renderer.js @ 6317556`.
///
/// # Responses
///
/// - `0`: Success - returns updated participation status in `data.status`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`RewardCenterParticipate`]
/// - [`RewardCenterReport`]
#[derive(Debug, Clone, Default)]
pub struct RewardCenterUnparticipate {
    /// Reward task identifier (`"1"`..`"8"`, matching [`RewardTaskType`]).
    pub task_id: String,
}

/// Response payload for [`RewardCenterUnparticipate`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RewardCenterUnparticipateResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Participation status payload (`data`).
    #[serde(default)]
    pub data: Option<RewardCenterStatusData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RewardCenterUnparticipate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/reward/center/unparticipate";
    type Response = RewardCenterUnparticipateResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "task_id": self.task_id,
        })))
    }
}

/// Fetches the filtered reward center task list shown in the desktop UI (`/reward/center/filterlist`).
///
/// Desktop callers send `version=8.9.5` and read `data.{forbidden, has_unfinished, unfinished_tasks, tasks}`
/// (`core.asar:renderer.js @ 6316475`, module `106715`).
///
/// Ref: `core.asar:renderer.js @ 6316475`.
///
/// # Responses
///
/// - `0`: Success - returns filtered reward task summary in `data`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`RewardCenterList`]
/// - [`RewardCenterParticipate`]
#[derive(Debug, Clone)]
pub struct RewardCenterFilterList {
    /// Reward center protocol version string (`version`, desktop sends `"8.9.5"`).
    pub version: String,
}

impl Default for RewardCenterFilterList {
    fn default() -> Self {
        Self {
            version: "8.9.5".to_owned(),
        }
    }
}

/// Nested `data` object returned by [`RewardCenterFilterList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RewardCenterFilterListData {
    /// Non-zero when reward center tasks are hidden/disabled for the account (`forbidden`).
    #[serde(default)]
    pub forbidden: Option<i64>,
    /// Whether any reward task remains unfinished (`has_unfinished`).
    #[serde(default)]
    pub has_unfinished: Option<serde_json::Value>,
    /// Unfinished task entries or identifiers (`unfinished_tasks[]`).
    #[serde(default)]
    pub unfinished_tasks: Vec<serde_json::Value>,
    /// Reward task objects (`tasks[]`, each carrying numeric `status`).
    #[serde(default)]
    pub tasks: Vec<serde_json::Value>,
    /// Additional reward filter fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`RewardCenterFilterList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RewardCenterFilterListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Filtered reward center task summary (`data`).
    #[serde(default)]
    pub data: Option<RewardCenterFilterListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RewardCenterFilterList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/reward/center/filterlist";
    type Response = RewardCenterFilterListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("version", &self.version);
        Ok(query.into_vec())
    }
}

/// Fetches the complete list of reward center tasks (`/reward/center/list`).
///
/// Ref: `core.asar:renderer.js @ 6317071`.
///
/// # Responses
///
/// - `0`: Success - returns reward center task definitions under `data`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`RewardCenterFilterList`]
/// - [`RewardCenterReport`]
#[derive(Debug, Clone, Default)]
pub struct RewardCenterList;

/// Response payload for [`RewardCenterList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RewardCenterListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Reward center task list payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for RewardCenterList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/reward/center/list";
    type Response = RewardCenterListResponse;
}
