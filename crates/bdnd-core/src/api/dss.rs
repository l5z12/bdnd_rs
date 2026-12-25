//! DSS push, device registration, remote commands, browser invoker (`/api/invoker/*`), and
//! push channel SDK (`/rest/2.0/channel*` on `channel.api.duapp.com`) endpoints.

use crate::crypto::compute_dss_collab_sign;
use crate::endpoint::{Endpoint, Params, RequestBody, WireRequest};
use crate::error::Result;
use crate::profile::{ClientConfig, TransportProfile};
use crate::session::SessionState;
use crate::types::{AppId, GenericPanResponse, percent_encode_utf8};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Registers this desktop instance with the DSS push subsystem and returns `device_id` +
/// `device_token`.
///
/// Ref: `browserengine.dll @ 0x180659780`.
///
/// # Responses
/// - `0`: Success — returns `device_id` and `device_token`.
/// - `!= 0`: Registration failed.
///
/// # Example
/// ```ignore
/// let dev = client.execute(&dss::DssDeviceRegister {
///     register_type: 1,
///     device_type: "pc".into(),
///     device_addr,
/// }).await?;
/// ```
///
/// # See also
/// - [`DssCommandFetch`]
#[derive(Debug, Clone)]
pub struct DssDeviceRegister {
    /// Device registration type (typically `0` on desktop).
    pub register_type: u32,
    /// Device platform label (`"pc"`).
    pub device_type: String,
    /// Device address (MAC/hardware ID).
    pub device_addr: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssDeviceRegisterResponse {
    /// DSS status code (`0` = device registered).
    #[serde(default)]
    pub error_code: i64,
    /// Assigned DSS push `device_id` for subsequent push/command endpoints.
    #[serde(default, alias = "deviceid")]
    pub device_id: String,
    /// Per-device secret `device_token` paired with `device_id`.
    #[serde(default, alias = "devicetoken")]
    pub device_token: String,
}

impl Endpoint for DssDeviceRegister {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/device";
    type Response = DssDeviceRegisterResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "register")
            .push("type", self.register_type);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_type", &self.device_type)
            .push("device_addr", &self.device_addr);
        Ok(form.into_form())
    }
}

/// Lists registered DSS push devices for the current account.
///
/// Ref: `browserengine.dll @ 0x18065fc90`.
///
/// # Responses
/// - `0`: Success — returns registered push device entries.
/// - `!= 0`: Non-zero server `errno`.
///
/// # Example
/// ```ignore
/// let devs = client.execute(&dss::DssDeviceList { bdstoken, start: 0, limit: 20 }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct DssDeviceList {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// 0-based offset.
    pub start: u32,
    /// Max devices per page.
    pub limit: u32,
}

/// Response returned by [`DssDeviceList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssDeviceListResponse {
    /// DSS status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Registered desktop/mobile devices (`device_id`, `device_name`, `online`, `status`).
    #[serde(default)]
    pub device_list: Vec<serde_json::Value>,
    /// Additional pagination or status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssDeviceList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/device";
    type Response = DssDeviceListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "list")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("start", self.start).push("limit", self.limit);
        Ok(form.into_form())
    }
}

/// Fetches pending remote download/control commands pushed to this desktop device.
///
/// Ref: `browserengine.dll @ 0x180674870`.
///
/// # Responses
/// - `0`: Success — returns pending command entries.
/// - `!= 0`: Non-zero server `errno` or invalid device credentials.
///
/// # Example
/// ```ignore
/// let cmds = client.execute(&dss::DssCommandFetch {
///     bdstoken,
///     device_id,
///     device_token,
///     limit: 20,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct DssCommandFetch {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// DSS `device_id`.
    pub device_id: String,
    /// DSS `device_token`.
    pub device_token: String,
    /// Max commands to pull.
    pub limit: u32,
}

/// Response returned by [`DssCommandFetch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssCommandFetchResponse {
    /// DSS status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Pending command summary object (`cmdinfo`).
    #[serde(default)]
    pub cmdinfo: Option<serde_json::Value>,
    /// Array of queued remote download/control command payloads (`command_list`).
    #[serde(default)]
    pub command_list: Vec<serde_json::Value>,
    /// Additional DSS response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssCommandFetch {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/command";
    type Response = DssCommandFetchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "fetch")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("device_token", &self.device_token)
            .push("limit", self.limit);
        Ok(form.into_form())
    }
}

/// Reports this desktop device's online/offline heartbeat status to DSS.
///
/// Ref: `browserengine.dll @ 0x18065d8f0`.
///
/// # Responses
/// - `0`: Success — heartbeat accepted.
/// - `!= 0`: Non-zero server `errno`.
///
/// # Example
/// ```ignore
/// client.execute(&dss::DssOnlineReport {
///     bdstoken,
///     device_id,
///     device_token,
///     online: true,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct DssOnlineReport {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// DSS `device_id`.
    pub device_id: String,
    /// DSS `device_token`.
    pub device_token: String,
    /// `1`=online, `0`=offline.
    pub online: bool,
}

/// Response returned by [`DssOnlineReport`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssOnlineReportResponse {
    /// DSS status code (`0` = heartbeat accepted).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssOnlineReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/online";
    type Response = DssOnlineReportResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "report")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("device_token", &self.device_token)
            .push_bool("online", self.online)
            .push("feedback", 1);
        Ok(form.into_form())
    }
}

/// Binds or unbinds a registered DSS device (`method=bind` or `method=unbind`).
///
/// Unlike `version`/`list`/`modify`, the URL builder at `browserengine.dll @ 0x1805c5d80`
/// sends only `method` and `appid` in the query string (no `bdstoken`).
///
/// Ref: `browserengine.dll @ 0x1805c5d80, 0x18065aaf0, 0x18065b130`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct DssDeviceBind {
    /// `true` sends `method=bind`; `false` sends `method=unbind`.
    pub bind: bool,
    /// DSS `device_id`.
    pub device_id: String,
    /// DSS `device_token`.
    pub device_token: String,
    /// Human-readable device description (`desc`).
    pub desc: String,
}

/// Response returned by [`DssDeviceBind`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssDeviceBindResponse {
    /// DSS status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssDeviceBind {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/device";
    type Response = DssDeviceBindResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", if self.bind { "bind" } else { "unbind" })
            .push("appid", AppId::DssPush);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("device_token", &self.device_token)
            .push("desc", &self.desc);
        Ok(form.into_form())
    }
}

/// Updates the reported client version string for a registered DSS device.
///
/// Ref: `browserengine.dll @ 0x1806612a0, 0x180661910`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct DssDeviceVersion {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// DSS `device_id`.
    pub device_id: String,
    /// DSS `device_token`.
    pub device_token: String,
    /// Desktop version string (e.g. `"8.11.2.101"`).
    pub device_version: String,
}

/// Response returned by [`DssDeviceVersion`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssDeviceVersionResponse {
    /// DSS status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssDeviceVersion {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/device";
    type Response = DssDeviceVersionResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "version")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("device_token", &self.device_token)
            .push("device_version", &self.device_version);
        Ok(form.into_form())
    }
}

/// Renames a registered DSS device (`desc`).
///
/// Ref: `browserengine.dll @ 0x180662630, 0x180662b30`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct DssDeviceModify {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// DSS `device_id`.
    pub device_id: String,
    /// New device description (`desc`).
    pub desc: String,
}

/// Response returned by [`DssDeviceModify`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssDeviceModifyResponse {
    /// DSS status code (`0` = device metadata updated).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssDeviceModify {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/device";
    type Response = DssDeviceModifyResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "modify")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("desc", &self.desc);
        Ok(form.into_form())
    }
}

/// Reports collaborative-push login/logout state, signed with [`compute_dss_collab_sign`].
///
/// Ref: `browserengine.dll @ 0x18065be70, 0x18065c8a0`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct DssCollaborativePushReport {
    /// DSS `device_id` (also sent as `push_id` and hashed into `sign`).
    pub device_id: String,
    /// DSS `device_token`.
    pub device_token: String,
    /// `true` sends `behavior=login`; `false` sends `behavior=logout`.
    pub is_login: bool,
    /// Unix timestamp in seconds (`st`), hashed into `sign`.
    pub st: u64,
    /// Push channel identifier (`channel`).
    pub channel: String,
}

/// Response returned by [`DssCollaborativePushReport`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssCollaborativePushReportResponse {
    /// DSS status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssCollaborativePushReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/collaborativepush";
    type Response = DssCollaborativePushReportResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "report").push("appid", AppId::DssPush);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let sign = compute_dss_collab_sign(&self.device_id, self.st);
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("push_id", &self.device_id)
            .push("device_token", &self.device_token)
            .push("behavior", if self.is_login { "login" } else { "logout" })
            .push("st", self.st)
            .push("sign", sign)
            .push("channel", &self.channel)
            .push("bswitch", 0);
        Ok(form.into_form())
    }
}

/// Publishes a message over the DSS public channel (`method=pushpublic`).
///
/// Ref: `browserengine.dll @ 0x180663950, 0x180663e90`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct DssChannelPushPublic {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// DSS `device_id`.
    pub device_id: String,
    /// DSS `device_token`.
    pub device_token: String,
    /// Serialized message payload (`msg`).
    pub msg: String,
}

/// Response returned by [`DssChannelPushPublic`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssChannelPushPublicResponse {
    /// DSS status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssChannelPushPublic {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/channel";
    type Response = DssChannelPushPublicResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "pushpublic")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("device_token", &self.device_token)
            .push("msg", &self.msg);
        Ok(form.into_form())
    }
}

/// Reports DSS push channel binding metadata (`channel_id`, `bind_uid`).
///
/// Ref: `browserengine.dll @ 0x18066ea30, 0x18066f1a0`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct DssChannelReport {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// DSS `device_id`.
    pub device_id: String,
    /// DSS `device_token`.
    pub device_token: String,
    /// Desktop client version string.
    pub device_version: String,
    /// Push SDK `channel_id`.
    pub channel_id: String,
    /// Bound Baidu user ID (`bind_uid`).
    pub bind_uid: String,
}

/// Response returned by [`DssChannelReport`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssChannelReportResponse {
    /// DSS status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssChannelReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/channel";
    type Response = DssChannelReportResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "report")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("device_token", &self.device_token)
            .push("device_version", &self.device_version)
            .push("channel_id", &self.channel_id)
            .push("bind_uid", &self.bind_uid);
        Ok(form.into_form())
    }
}

/// Toggles DSS push notification switches (`business_position`, `business_switch`).
///
/// Ref: `browserengine.dll @ 0x18066fec0, 0x180670ac0`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct DssChannelSetSwitch {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// DSS `device_id`.
    pub device_id: String,
    /// DSS `device_token`.
    pub device_token: String,
    /// Business switch position bitmask (`4` = task progress, `8` = device online).
    pub business_position: u32,
    /// Business switch state bitmask corresponding to `business_position` (`0` = off, `1` = on per bit).
    pub business_switch: u32,
}

/// Response returned by [`DssChannelSetSwitch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssChannelSetSwitchResponse {
    /// DSS status code (`0` = push channel switches updated).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssChannelSetSwitch {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/channel";
    type Response = DssChannelSetSwitchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "setswitch")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("device_token", &self.device_token)
            .push("type", 0)
            .push("business_position", self.business_position)
            .push("business_switch", self.business_switch);
        Ok(form.into_form())
    }
}

/// Publishes a remote command (`cmdinfo`) targeting a registered DSS device.
///
/// Ref: `browserengine.dll @ 0x18066a0c0, 0x18066a800`.
///
/// # Responses
///
/// - `0`: success (or `taskids` present when no status code is returned).
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct DssCommandPublish {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// Source identifier (`src`).
    pub src: String,
    /// Target DSS `device_id`.
    pub device_id: String,
    /// JSON-encoded command descriptor (`cmdinfo`).
    pub cmdinfo: serde_json::Value,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssCommandPublishResponse {
    /// DSS status code (`0` = command queued).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Assigned remote task IDs created by publishing this command (`taskids[]`).
    #[serde(default)]
    pub taskids: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssCommandPublish {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/command";
    type Response = DssCommandPublishResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "publish")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("src", &self.src)
            .push("device_id", &self.device_id)
            .push_json("cmdinfo", &self.cmdinfo)?;
        Ok(form.into_form())
    }
}

/// Deletes remote DSS command tasks (`task_ids`, empty array deletes all).
///
/// Ref: `browserengine.dll @ 0x1806677d0, 0x1806718f0`.
///
/// # Responses
/// - `0`: Success — specified remote DSS command tasks deleted.
/// - `!= 0`: Non-zero server `errno` or invalid `bdstoken`.
#[derive(Debug, Clone)]
pub struct DssCommandDelete {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// DSS `device_id`.
    pub device_id: String,
    /// JSON array of task IDs to delete (empty `[]` applies to all tasks).
    pub task_ids: Vec<u64>,
}

impl Endpoint for DssCommandDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/command";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "delete")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push_json("task_ids", &self.task_ids)?;
        Ok(form.into_form())
    }
}

/// Resumes suspended remote DSS command tasks (`task_ids`, empty array resumes all).
///
/// Ref: `browserengine.dll @ 0x18066b4f0, 0x18066c860`.
///
/// # Responses
/// - `0`: Success — specified suspended DSS command tasks resumed.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct DssCommandResume {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// DSS `device_id`.
    pub device_id: String,
    /// JSON array of task IDs to resume (empty `[]` resumes all).
    pub task_ids: Vec<u64>,
}

impl Endpoint for DssCommandResume {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/command";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "resume")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push_json("task_ids", &self.task_ids)?;
        Ok(form.into_form())
    }
}

/// Suspends active remote DSS command tasks (`task_ids`, empty array suspends all).
///
/// Ref: `browserengine.dll @ 0x180677480, 0x180678810`.
///
/// # Responses
/// - `0`: Success — specified active DSS command tasks suspended.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct DssCommandSuspend {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// DSS `device_id`.
    pub device_id: String,
    /// JSON array of task IDs to suspend (empty `[]` suspends all).
    pub task_ids: Vec<u64>,
}

impl Endpoint for DssCommandSuspend {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/command";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "suspend")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push_json("task_ids", &self.task_ids)?;
        Ok(form.into_form())
    }
}

/// Lists remote DSS tasks updated since Unix timestamp `mtime`.
///
/// Ref: `browserengine.dll @ 0x18067c590, 0x18067cc40`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct DssTaskListByTime {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// 0-based offset.
    pub start: u32,
    /// Max tasks per page.
    pub limit: u32,
    /// Minimum modification Unix timestamp (`mtime`).
    pub mtime: u64,
    /// Optional DSS `device_id` filter.
    pub device_id: Option<String>,
    /// Optional numeric task status filter (`7` = no filter; omit to include all statuses).
    pub status: Option<u32>,
}

/// Response returned by [`DssTaskListByTime`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssTaskListByTimeResponse {
    /// DSS status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Remote task detail records (`taskinfo`).
    #[serde(default)]
    pub taskinfo: Option<serde_json::Value>,
    /// Latest modification Unix timestamp for incremental polling (`last_mtime`).
    #[serde(default)]
    pub last_mtime: Option<u64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssTaskListByTime {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/task";
    type Response = DssTaskListByTimeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "listbytime")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("start", self.start)
            .push("limit", self.limit)
            .push("mtime", self.mtime)
            .push_opt("device_id", self.device_id.as_deref())
            .push_opt("status", self.status);
        Ok(form.into_form())
    }
}

/// Lists remote DSS tasks belonging to the current user.
///
/// Ref: `browserengine.dll @ 0x18067fa70, 0x1806800a0`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct DssTaskListByUser {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// 0-based offset.
    pub start: u32,
    /// Max tasks per page.
    pub limit: u32,
    /// Optional DSS `device_id` filter.
    pub device_id: Option<String>,
    /// Optional numeric task status filter (`7` = no filter; omit to include all statuses).
    pub status: Option<u32>,
}

/// Response returned by [`DssTaskListByUser`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssTaskListByUserResponse {
    /// DSS status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Nested task summary payload (`taskinfo`).
    #[serde(default)]
    pub taskinfo: Option<serde_json::Value>,
    /// Total number of remote tasks belonging to this user (`total_cnt`).
    #[serde(default)]
    pub total_cnt: Option<u64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssTaskListByUser {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/task";
    type Response = DssTaskListByUserResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "listbyuser")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("start", self.start)
            .push("limit", self.limit)
            .push_opt("device_id", self.device_id.as_deref())
            .push_opt("status", self.status);
        Ok(form.into_form())
    }
}

/// Reports local execution progress for remote DSS tasks (`taskinfo`).
///
/// Ref: `browserengine.dll @ 0x1806813c0, 0x180682630`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct DssTaskReport {
    /// Session `bdstoken`.
    pub bdstoken: String,
    /// DSS `device_id`.
    pub device_id: String,
    /// DSS `device_token`.
    pub device_token: String,
    /// JSON-encoded task progress report (`taskinfo`).
    pub taskinfo: serde_json::Value,
}

/// Response returned by [`DssTaskReport`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DssTaskReportResponse {
    /// DSS status code (`0` = progress report recorded).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DssTaskReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::DssPush;
    const PATH: &'static str = "/rest/2.0/dss/task";
    type Response = DssTaskReportResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "report")
            .push("appid", AppId::DssPush)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("device_id", &self.device_id)
            .push("device_token", &self.device_token)
            .push_json("taskinfo", &self.taskinfo)?;
        Ok(form.into_form())
    }
}

/// Registers this desktop client with the browser-to-desktop download invoker (`browserId`, `deviceId`).
///
/// Ref: `browserengine.dll @ 0x1806fd040`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct InvokerRegister {
    /// Browser instance ID (`browserId`).
    pub browser_id: String,
    /// Desktop device ID (`deviceId`).
    pub device_id: String,
}

/// Response returned by [`InvokerRegister`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InvokerRegisterResponse {
    /// API status code (`0` = desktop invoker registered).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Additional invoker metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for InvokerRegister {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/invoker/register";
    type Response = InvokerRegisterResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("browserId", &self.browser_id)
            .push("deviceId", &self.device_id);
        Ok(query.into_vec())
    }
}

/// Acknowledges and retrieves a browser-invoked desktop download command (`seq`).
///
/// Ref: `browserengine.dll @ 0x1807085b0`.
///
/// # Responses
///
/// - `0`: success.
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct InvokerAck {
    /// Browser instance ID (`browserId`).
    pub browser_id: String,
    /// Desktop device ID (`deviceId`).
    pub device_id: String,
    /// Invocation sequence number (`seq`).
    pub seq: String,
}

/// Response returned by [`InvokerAck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InvokerAckResponse {
    /// API status code (`0` = acknowledged).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Pending browser-initiated download payload (`downloadInfo`).
    #[serde(default, alias = "downloadinfo", alias = "downloadInfo")]
    pub download_info: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for InvokerAck {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/invoker/ack";
    type Response = InvokerAckResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("browserId", &self.browser_id)
            .push("deviceId", &self.device_id)
            .push("seq", &self.seq);
        Ok(query.into_vec())
    }
}

/// Allocates a browser instance identifier (`browserId`) for browser-to-desktop download invocation.
///
/// Ref: `core.asar:renderer.js @ 25985; app.asar:node_modules/@baidu/disk-im-c/lib/index.min.js @ 24536; app.asar:node_modules/@baidu/disk-im-core/lib/index.min.js @ 24424`.
///
/// # Responses
///
/// - `0`: success — returns `browserId` (cached by the web client in `localStorage["mbox_browserId"]`).
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct InvokerGet {
    /// Client Unix timestamp in milliseconds used as a cache-buster (`t`).
    pub t: u64,
}

/// Response returned by [`InvokerGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InvokerGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Server-assigned browser instance identifier (`browserId`).
    #[serde(default, rename = "browserId")]
    pub browser_id: String,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for InvokerGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/invoker/get";
    type Response = InvokerGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("t", self.t);
        Ok(query.into_vec())
    }
}

/// Checks whether a desktop client paired with `browserId` is currently online.
///
/// Ref: `core.asar:renderer.js @ 30813; app.asar:node_modules/@baidu/disk-im-c/lib/index.min.js @ 29366; app.asar:node_modules/@baidu/disk-im-core/lib/index.min.js @ 29258`.
///
/// # Responses
///
/// - `0`: success — returns `online` status and desktop `version` when available (`online == 2` indicates offline/not ready in the caller).
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct InvokerOnline {
    /// Browser instance ID (`browserId`).
    pub browser_id: String,
}

/// Response returned by [`InvokerOnline`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InvokerOnlineResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Online status flag (`2` is treated as not ready/offline by the web caller).
    #[serde(default)]
    pub online: Option<i64>,
    /// Reported desktop client version string when online (`version`).
    #[serde(default)]
    pub version: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for InvokerOnline {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/invoker/online";
    type Response = InvokerOnlineResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("browserId", &self.browser_id);
        Ok(query.into_vec())
    }
}

/// Dispatches a browser-initiated download command (`downloadInfo`) to the desktop client.
///
/// `downloadInfo` is JSON-stringified as a form field (the web caller sends an object such as
/// `{"method":"DownloadShareItems","uk":"...","checkuser":true,"filelist":[...]}`).
///
/// Ref: `core.asar:renderer.js @ 26796; app.asar:node_modules/@baidu/disk-im-c/lib/index.min.js @ 25347; app.asar:node_modules/@baidu/disk-im-core/lib/index.min.js @ 25235`.
///
/// # Responses
///
/// - `0`: success — returns invocation `seq` and dispatch `status` (`0` = done, `1` = poll [`InvokerCheck`], `2`/`3` = launch `baiduyunguanjia://evoked-download/` then poll).
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct InvokerSend {
    /// Browser instance ID (`browserId`).
    pub browser_id: String,
    /// Download command payload serialized as a JSON string in `downloadInfo`.
    pub download_info: serde_json::Value,
}

/// Response returned by [`InvokerSend`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InvokerSendResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Invocation sequence identifier passed to [`InvokerCheck`] and [`InvokerAck`] (`seq`).
    #[serde(default)]
    pub seq: Option<serde_json::Value>,
    /// Dispatch status (`0` = immediate completion, `1` = poll status, `2`/`3` = trigger URI scheme then poll).
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for InvokerSend {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/invoker/send";
    type Response = InvokerSendResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("browserId", &self.browser_id)
            .push_json("downloadInfo", &self.download_info)?;
        Ok(form.into_form())
    }
}

/// Polls the acknowledgment status of a browser-to-desktop invocation created by [`InvokerSend`].
///
/// Ref: `core.asar:renderer.js @ 29153; app.asar:node_modules/@baidu/disk-im-c/lib/index.min.js @ 27704; app.asar:node_modules/@baidu/disk-im-core/lib/index.min.js @ 27592`.
///
/// # Responses
///
/// - `0`: success — `status == 1` indicates the desktop client acknowledged the command; any other value keeps polling.
/// - `9`: caller timeout sentinel (with last observed `status == 2` mapped to local check fallback).
/// - `!= 0`: failure.
#[derive(Debug, Clone)]
pub struct InvokerCheck {
    /// Browser instance ID (`browserId`).
    pub browser_id: String,
    /// Invocation sequence identifier returned by [`InvokerSend`] (`seq`).
    pub seq: String,
}

/// Response returned by [`InvokerCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InvokerCheckResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Invocation status (`1` = acknowledged/success, `2` = pending desktop handoff fallback).
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for InvokerCheck {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/invoker/check";
    type Response = InvokerCheckResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("browserId", &self.browser_id)
            .push("seq", &self.seq);
        Ok(query.into_vec())
    }
}

/// Default TTL added to `timestamp` to compute `expires` (`channelpcsdk.dll @ 0x180019fc0`).
const CHANNEL_EXPIRES_TTL_SECS: u64 = 36_000;

/// Default `info` form field returned by `sub_180019A00` (`channelpcsdk.dll @ 0x180019a00`).
const CHANNEL_DEFAULT_INFO: &str = "123";

/// Hardcoded `appid` query value on `method=create_group` (`channelpcsdk.dll @ 0x180019fc0`).
const CHANNEL_CREATE_GROUP_APPID: &str = "277867";

/// Hardcoded `name` query value on `method=create_group` (`channelpcsdk.dll @ 0x180019fc0`).
const CHANNEL_CREATE_GROUP_NAME: &str = "lsm";

/// Authentication credential passed in the query string of `channel.api.duapp.com` requests.
///
/// `channelpcsdk.dll @ 0x180019fc0` switches between `bduss=` and `access_token=` depending on
/// the SDK auth mode flag at `*(sub_180023740() + 16)`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ChannelAuth {
    /// Authenticate with `bduss=<value>` (default desktop cookie mode).
    Bduss(String),
    /// Authenticate with `access_token=<value>` (OAuth token mode).
    AccessToken(String),
}

impl Default for ChannelAuth {
    fn default() -> Self {
        Self::Bduss(String::new())
    }
}

/// `response_params` object returned by [`ChannelToken`] (`channelpcsdk.dll @ 0x180019510`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChannelTokenParams {
    /// Assigned push channel identifier (`channel_id`).
    #[serde(default)]
    pub channel_id: String,
    /// Per-channel push socket authentication token (`channel_token`).
    #[serde(default)]
    pub channel_token: String,
    /// Push user identifier (`user_id`).
    #[serde(default)]
    pub user_id: String,
    /// Additional response parameter fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`ChannelToken`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChannelTokenResponse {
    /// Channel API error code (`0` = success).
    #[serde(default)]
    pub error_code: i64,
    /// Nested channel credentials returned on success (`response_params`).
    #[serde(default)]
    pub response_params: Option<ChannelTokenParams>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by `channel.api.duapp.com` management endpoints (`unbind`, `gbind`, `gunbind`,
/// `ginfo`, `glist`, `create_group`).
///
/// Matches the parser in `channelpcsdk.dll @ 0x1800197b0`, which checks `error_code` and treats
/// its absence as `0`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChannelGenericResponse {
    /// Channel API error code (`0` or absent = success).
    #[serde(default)]
    pub error_code: i64,
    /// Optional nested response payload (`response_params`).
    #[serde(default)]
    pub response_params: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

fn build_channel_query(
    method: &'static str,
    timestamp: u64,
    auth: &ChannelAuth,
    include_device_type: bool,
) -> Params {
    let mut query = Params::new();
    query
        .push("method", method)
        .push("timestamp", timestamp)
        .push(
            "expires",
            timestamp.saturating_add(CHANNEL_EXPIRES_TTL_SECS),
        )
        .push("v", 1);
    match auth {
        ChannelAuth::Bduss(bduss) => {
            query.push("bduss", bduss);
        }
        ChannelAuth::AccessToken(token) => {
            query.push("access_token", token);
        }
    }
    if include_device_type {
        query.push("device_type", 2);
    }
    query
}

fn build_channel_device_body(
    appid: &str,
    device_id: &str,
    device_name: &str,
    info: Option<&str>,
) -> RequestBody {
    let mut form = Params::new();
    form.push("device_type", 2)
        .push("appid", appid)
        .push("device_id", device_id)
        .push("device_name", device_name)
        .push("info", info.unwrap_or(CHANNEL_DEFAULT_INFO));
    form.into_form()
}

fn build_channel_id_wire_request<E: Endpoint>(
    endpoint: &E,
    channel_id: &str,
    cfg: &ClientConfig,
    _session: Option<&SessionState>,
) -> Result<WireRequest> {
    let base = endpoint
        .host_override()
        .unwrap_or_else(|| E::PROFILE.host().base_url())
        .trim_end_matches('/');
    let encoded_channel_id = percent_encode_utf8(channel_id);
    let path = format!("/rest/2.0/channel/{encoded_channel_id}");
    let query = endpoint.query_params()?;
    let url = if query.is_empty() {
        format!("{base}{path}")
    } else {
        let qs = query
            .iter()
            .map(|(k, v)| format!("{}={}", percent_encode_utf8(k), percent_encode_utf8(v)))
            .collect::<Vec<_>>()
            .join("&");
        format!("{base}{path}?{qs}")
    };

    let mut headers = vec![
        ("User-Agent".to_owned(), E::PROFILE.user_agent(cfg)),
        ("Accept".to_owned(), "*/*".to_owned()),
        ("Accept-Language".to_owned(), "zh-CN".to_owned()),
    ];
    let body = endpoint.body()?;
    match &body {
        RequestBody::None => {}
        RequestBody::Form(_) => {
            headers.push((
                "Content-Type".to_owned(),
                "application/x-www-form-urlencoded".to_owned(),
            ));
        }
        RequestBody::Json(_) => {
            headers.push(("Content-Type".to_owned(), "application/json".to_owned()));
        }
        RequestBody::RawBytes { content_type, .. } => {
            headers.push(("Content-Type".to_owned(), (*content_type).to_owned()));
        }
        RequestBody::MultipartFile { .. } => {
            headers.push((
                "Content-Type".to_owned(),
                crate::endpoint::MULTIPART_CONTENT_TYPE.to_owned(),
            ));
        }
    }
    headers.extend(endpoint.extra_headers());

    Ok(WireRequest {
        method: E::METHOD,
        url,
        headers,
        body,
    })
}

/// Requests a push channel ID, channel token, and push user ID from `channel.api.duapp.com`.
///
/// The paired long-lived socket endpoint configured by `channelpcsdk.dll @ 0x18001c930` is
/// `agentchannel.api.duapp.com:5287` (binary nshead TCP, not HTTP).
///
/// Ref: `channelpcsdk.dll @ 0x180018ba0, 0x180019a40, 0x180019fc0, 0x180019510, 0x18001c930`.
///
/// # Responses
///
/// - `0`: success — returns `response_params.{channel_id, channel_token, user_id}`.
/// - `!= 0`: failure (`error_code`).
#[derive(Debug, Clone)]
pub struct ChannelToken {
    /// Request Unix timestamp in seconds (`expires` is sent as `timestamp + 36000`).
    pub timestamp: u64,
    /// Query authentication credential (`bduss` or `access_token`).
    pub auth: ChannelAuth,
    /// Push application ID (`appid`).
    pub appid: String,
    /// Client device identifier (`device_id`).
    pub device_id: String,
    /// Human-readable client device name (`device_name`).
    pub device_name: String,
    /// Optional `info` form field (defaults to `"123"`, matching `channelpcsdk.dll @ 0x180019a00`).
    pub info: Option<String>,
}

impl Endpoint for ChannelToken {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/rest/2.0/channel/channel";
    type Response = ChannelTokenResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://channel.api.duapp.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        Ok(build_channel_query("token", self.timestamp, &self.auth, true).into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(build_channel_device_body(
            &self.appid,
            &self.device_id,
            &self.device_name,
            self.info.as_deref(),
        ))
    }
}

/// Unbinds the current desktop push channel (`method=unbind` on `/rest/2.0/channel/{channel_id}`).
///
/// Ref: `channelpcsdk.dll @ 0x180018da0, 0x180019a40, 0x180019fc0, 0x1800197b0`.
///
/// # Responses
///
/// - `0` (or omitted): success.
/// - `!= 0`: failure (`error_code`).
#[derive(Debug, Clone)]
pub struct ChannelUnbind {
    /// Target push channel identifier appended to `/rest/2.0/channel/`.
    pub channel_id: String,
    /// Request Unix timestamp in seconds (`expires` is sent as `timestamp + 36000`).
    pub timestamp: u64,
    /// Query authentication credential (`bduss` or `access_token`).
    pub auth: ChannelAuth,
    /// Push application ID (`appid`).
    pub appid: String,
    /// Client device identifier (`device_id`).
    pub device_id: String,
    /// Human-readable client device name (`device_name`).
    pub device_name: String,
    /// Optional `info` form field (defaults to `"123"`, matching `channelpcsdk.dll @ 0x180019a00`).
    pub info: Option<String>,
}

impl Endpoint for ChannelUnbind {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/rest/2.0/channel/{channel_id}";
    type Response = ChannelGenericResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://channel.api.duapp.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        Ok(build_channel_query("unbind", self.timestamp, &self.auth, true).into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(build_channel_device_body(
            &self.appid,
            &self.device_id,
            &self.device_name,
            self.info.as_deref(),
        ))
    }

    fn build_wire_request(
        &self,
        cfg: &ClientConfig,
        session: Option<&SessionState>,
        _unix_secs: u64,
        _rand_u32: u32,
    ) -> Result<WireRequest> {
        build_channel_id_wire_request(self, &self.channel_id, cfg, session)
    }
}

/// Binds a push channel to a push group (`method=gbind` on `/rest/2.0/channel/{channel_id}`).
///
/// Ref: `channelpcsdk.dll @ 0x180018f30, 0x180018050, 0x180019fc0, 0x1800197b0`.
///
/// # Responses
///
/// - `0` (or omitted): success.
/// - `!= 0`: failure (`error_code`).
#[derive(Debug, Clone)]
pub struct ChannelGroupBind {
    /// Target push channel identifier appended to `/rest/2.0/channel/`.
    pub channel_id: String,
    /// Request Unix timestamp in seconds (`expires` is sent as `timestamp + 36000`).
    pub timestamp: u64,
    /// Query authentication credential (`bduss` or `access_token`).
    pub auth: ChannelAuth,
    /// Push group identifier (`gid`).
    pub gid: String,
}

impl Endpoint for ChannelGroupBind {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/rest/2.0/channel/{channel_id}";
    type Response = ChannelGenericResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://channel.api.duapp.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        Ok(build_channel_query("gbind", self.timestamp, &self.auth, true).into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("gid", &self.gid);
        Ok(form.into_form())
    }

    fn build_wire_request(
        &self,
        cfg: &ClientConfig,
        session: Option<&SessionState>,
        _unix_secs: u64,
        _rand_u32: u32,
    ) -> Result<WireRequest> {
        build_channel_id_wire_request(self, &self.channel_id, cfg, session)
    }
}

/// Unbinds a push channel from a push group (`method=gunbind` on `/rest/2.0/channel/{channel_id}`).
///
/// Ref: `channelpcsdk.dll @ 0x1800190a0, 0x180018050, 0x180019fc0, 0x1800197b0`.
///
/// # Responses
///
/// - `0` (or omitted): success.
/// - `!= 0`: failure (`error_code`).
#[derive(Debug, Clone)]
pub struct ChannelGroupUnbind {
    /// Target push channel identifier appended to `/rest/2.0/channel/`.
    pub channel_id: String,
    /// Request Unix timestamp in seconds (`expires` is sent as `timestamp + 36000`).
    pub timestamp: u64,
    /// Query authentication credential (`bduss` or `access_token`).
    pub auth: ChannelAuth,
    /// Push group identifier (`gid`).
    pub gid: String,
}

impl Endpoint for ChannelGroupUnbind {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/rest/2.0/channel/{channel_id}";
    type Response = ChannelGenericResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://channel.api.duapp.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        Ok(build_channel_query("gunbind", self.timestamp, &self.auth, true).into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("gid", &self.gid);
        Ok(form.into_form())
    }

    fn build_wire_request(
        &self,
        cfg: &ClientConfig,
        session: Option<&SessionState>,
        _unix_secs: u64,
        _rand_u32: u32,
    ) -> Result<WireRequest> {
        build_channel_id_wire_request(self, &self.channel_id, cfg, session)
    }
}

/// Queries push group metadata (`method=ginfo` on `/rest/2.0/channel/{channel_id}`).
///
/// Ref: `channelpcsdk.dll @ 0x180019210, 0x180018050, 0x180019fc0, 0x1800197b0`.
///
/// # Responses
///
/// - `0` (or omitted): success.
/// - `!= 0`: failure (`error_code`).
#[derive(Debug, Clone)]
pub struct ChannelGroupInfo {
    /// Target push channel identifier appended to `/rest/2.0/channel/`.
    pub channel_id: String,
    /// Request Unix timestamp in seconds (`expires` is sent as `timestamp + 36000`).
    pub timestamp: u64,
    /// Query authentication credential (`bduss` or `access_token`).
    pub auth: ChannelAuth,
    /// Push group identifier (`gid`).
    pub gid: String,
}

impl Endpoint for ChannelGroupInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/rest/2.0/channel/{channel_id}";
    type Response = ChannelGenericResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://channel.api.duapp.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        Ok(build_channel_query("ginfo", self.timestamp, &self.auth, true).into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("gid", &self.gid);
        Ok(form.into_form())
    }

    fn build_wire_request(
        &self,
        cfg: &ClientConfig,
        session: Option<&SessionState>,
        _unix_secs: u64,
        _rand_u32: u32,
    ) -> Result<WireRequest> {
        build_channel_id_wire_request(self, &self.channel_id, cfg, session)
    }
}

/// Lists push groups bound to a push channel (`method=glist` on `/rest/2.0/channel/{channel_id}`).
///
/// Ref: `channelpcsdk.dll @ 0x180019380, 0x180019a40, 0x180019fc0, 0x1800197b0`.
///
/// # Responses
///
/// - `0` (or omitted): success.
/// - `!= 0`: failure (`error_code`).
#[derive(Debug, Clone)]
pub struct ChannelGroupList {
    /// Target push channel identifier appended to `/rest/2.0/channel/`.
    pub channel_id: String,
    /// Request Unix timestamp in seconds (`expires` is sent as `timestamp + 36000`).
    pub timestamp: u64,
    /// Query authentication credential (`bduss` or `access_token`).
    pub auth: ChannelAuth,
    /// Push application ID (`appid`).
    pub appid: String,
    /// Client device identifier (`device_id`).
    pub device_id: String,
    /// Human-readable client device name (`device_name`).
    pub device_name: String,
    /// Optional `info` form field (defaults to `"123"`, matching `channelpcsdk.dll @ 0x180019a00`).
    pub info: Option<String>,
}

impl Endpoint for ChannelGroupList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/rest/2.0/channel/{channel_id}";
    type Response = ChannelGenericResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://channel.api.duapp.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        Ok(build_channel_query("glist", self.timestamp, &self.auth, true).into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(build_channel_device_body(
            &self.appid,
            &self.device_id,
            &self.device_name,
            self.info.as_deref(),
        ))
    }

    fn build_wire_request(
        &self,
        cfg: &ClientConfig,
        session: Option<&SessionState>,
        _unix_secs: u64,
        _rand_u32: u32,
    ) -> Result<WireRequest> {
        build_channel_id_wire_request(self, &self.channel_id, cfg, session)
    }
}

/// Creates a push group on `/rest/2.0/channel` (`method=create_group`).
///
/// The URL builder branch in `channelpcsdk.dll @ 0x180019fc0` does not append `/channel` or
/// `/{channel_id}`, omits `device_type=2` from the query string, and hardcodes
/// `appid=277867&name=lsm`. No direct caller exists in `channelpcsdk.dll`; in the dispatcher
/// (`0x180018050`), non-`gbind`/`gunbind`/`ginfo` methods send the standard device body from
/// `0x180019a40`.
///
/// Ref: `channelpcsdk.dll @ 0x180019fc0, 0x180018050, 0x180019a40`.
///
/// # Responses
///
/// - `0` (or omitted): success.
/// - `!= 0`: failure (`error_code`).
#[derive(Debug, Clone)]
pub struct ChannelCreateGroup {
    /// Request Unix timestamp in seconds (`expires` is sent as `timestamp + 36000`).
    pub timestamp: u64,
    /// Query authentication credential (`bduss` or `access_token`).
    pub auth: ChannelAuth,
    /// Push application ID sent in the form body (`appid`).
    pub appid: String,
    /// Client device identifier (`device_id`).
    pub device_id: String,
    /// Human-readable client device name (`device_name`).
    pub device_name: String,
    /// Optional `info` form field (defaults to `"123"`, matching `channelpcsdk.dll @ 0x180019a00`).
    pub info: Option<String>,
}

impl Endpoint for ChannelCreateGroup {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/rest/2.0/channel";
    type Response = ChannelGenericResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://channel.api.duapp.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = build_channel_query("create_group", self.timestamp, &self.auth, false);
        query
            .push("appid", CHANNEL_CREATE_GROUP_APPID)
            .push("name", CHANNEL_CREATE_GROUP_NAME);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(build_channel_device_body(
            &self.appid,
            &self.device_id,
            &self.device_name,
            self.info.as_deref(),
        ))
    }
}
