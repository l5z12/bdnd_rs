//! IM / Mbox messaging, friends, groups, auto-reply console, shared-transfer info,
//! transfer cards, AI knowledge notifications, and message media streaming endpoints.

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{
    AppId, BinaryStreamResponse, GenericPanResponse, OnDup, deserialize_vec_or_null,
};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

// ============================================================================
// Mbox share metadata & media streaming (existing native endpoints)
// ============================================================================

/// Queries media metadata for a personal IM / Mbox transferred file (`/mbox/msg/shareinfo`).
///
/// Direct peer-to-peer messages use `type=1` with `to_uk`; group messages use `type=2` with `gid`.
/// Uses `logid` when provided and omits `adToken`.
///
/// Ref: `browserengine.dll @ 0x1805d4fe0, 0x180a33630, 0x180a493f0`.
///
/// # Responses
/// - `0`: Success - returns the message media metadata in `info`.
/// - `!= 0`: API error.
///
/// # Example
/// ```ignore
/// let info = client.execute(&im::MboxMsgShareInfo {
///     from_uk: 123456,
///     to_uk: Some(654321),
///     gid: None,
///     fs_id: 987654,
///     msg_id: "msg_1".into(),
///     timestamp: 1_700_000_000,
///     sign: "<sign>".into(),
///     bdstoken: "<bdstoken>".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`MboxMsgStreaming`]
/// - [`EnterpriseMboxMsgShareInfo`]
#[derive(Debug, Clone)]
pub struct MboxMsgShareInfo {
    /// Sender Baidu user ID (`from_uk`).
    pub from_uk: u64,
    /// Recipient Baidu user ID (`to_uk`) for direct messages (`type=1`).
    pub to_uk: Option<u64>,
    /// Group ID (`gid`) for group messages (`type=2`).
    pub gid: Option<u64>,
    /// 64-bit file ID inside the message (`fs_id`).
    pub fs_id: u64,
    /// Message identifier (`msg_id`).
    pub msg_id: String,
    /// Request Unix timestamp in seconds (`timestamp`).
    pub timestamp: u64,
    /// Message share signature (`sign`), formatted as `%lld_%lld_%s_%lld` (`msg_id`, `from_uk`, client token, `timestamp`).
    pub sign: String,
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
}

/// Response payload for [`MboxMsgShareInfo`] and [`EnterpriseMboxMsgShareInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxShareInfoResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Returned message media metadata payload.
    #[serde(default)]
    pub info: Option<serde_json::Value>,
    /// Additional Mbox share metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxMsgShareInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/msg/shareinfo";
    type Response = MboxShareInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("from_uk", self.from_uk);
        if let Some(gid) = self.gid {
            query.push("gid", gid).push("type", 2);
        } else {
            query.push("to_uk", self.to_uk.unwrap_or(0)).push("type", 1);
        }
        query
            .push("fs_id", self.fs_id)
            .push("msg_id", &self.msg_id)
            .push("timestamp", self.timestamp)
            .push("sign", &self.sign)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }
}

/// Streams a video/audio file shared inside a personal IM / Mbox message (`/mbox/msg/streaming`).
///
/// Fixed parameters include `ehps=0`, `esl=1`, `isplayer=1`, and `check_blue=1`, plus optional
/// `adToken`. Direct messages use `type=1` with `to_uk`; group messages use `type=2` with `gid`.
///
/// Ref: `browserengine.dll @ 0x1805ecb50, 0x180a34100, 0x180a49eb0`.
///
/// # Responses
/// - `200`: HLS playlist / streaming manifest bytes (or JSON error envelope on failure).
/// - `0`: Success (when a JSON envelope is returned).
/// - `!= 0`: API error.
///
/// # Example
/// ```ignore
/// let resp = client.execute(&im::MboxMsgStreaming {
///     stream_type: "M3U8_AUTO_720".into(),
///     from_uk: 123456,
///     to_uk: Some(654321),
///     gid: None,
///     fs_id: 987654,
///     msg_id: "msg_1".into(),
///     timestamp: 1_700_000_000,
///     sign: "<sign>".into(),
///     bdstoken: "<bdstoken>".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`MboxMsgShareInfo`]
/// - [`BaseMboxBatchStreaming`]
#[derive(Debug, Clone)]
pub struct MboxMsgStreaming {
    /// Streaming profile selector (`stream_type`, e.g. `M3U8_AUTO_720`).
    pub stream_type: String,
    /// Sender Baidu user ID (`from_uk`).
    pub from_uk: u64,
    /// Recipient Baidu user ID (`to_uk`) for direct messages (`type=1`).
    pub to_uk: Option<u64>,
    /// Group ID (`gid`) for group messages (`type=2`).
    pub gid: Option<u64>,
    /// 64-bit file ID inside the message (`fs_id`).
    pub fs_id: u64,
    /// Message identifier (`msg_id`).
    pub msg_id: String,
    /// Request Unix timestamp in seconds (`timestamp`).
    pub timestamp: u64,
    /// Message streaming signature (`sign`).
    pub sign: String,
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
}

/// Response payload for Mbox message streaming endpoints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxStreamingResponse {
    /// API status code (`0` = success when a JSON envelope is returned; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional HLS playlist or streaming response payload.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional streaming metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxMsgStreaming {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/msg/streaming";
    type Response = MboxStreamingResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("stream_type", &self.stream_type)
            .push("ehps", 0)
            .push("esl", 1)
            .push("from_uk", self.from_uk);
        if let Some(gid) = self.gid {
            query.push("gid", gid).push("type", 2);
        } else {
            query.push("to_uk", self.to_uk.unwrap_or(0)).push("type", 1);
        }
        query
            .push("fs_id", self.fs_id)
            .push("msg_id", &self.msg_id)
            .push("timestamp", self.timestamp)
            .push("sign", &self.sign)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }
}

/// Enterprise variant of [`MboxMsgShareInfo`] (`/mid_enterprise_v2/mbox/msg/shareinfo`).
///
/// Direct messages use `type=1` with `to_uk`; group messages use `type=2` with `gid`.
/// Uses the same `sign` format (`%lld_%lld_%s_%lld`: `msg_id`, `from_uk`, client token, `timestamp`)
/// and includes `logid` when provided while omitting `adToken`.
///
/// Ref: `browserengine.dll @ 0x1805d4fe0, 0x180a33630`.
///
/// # Responses
/// - `0`: Success - returns the message media metadata in `info`.
/// - `!= 0`: API error.
///
/// # Example
/// ```ignore
/// let info = client.execute(&im::EnterpriseMboxMsgShareInfo {
///     from_uk: 123456,
///     to_uk: Some(654321),
///     gid: None,
///     fs_id: 987654,
///     msg_id: "msg_1".into(),
///     timestamp: 1_700_000_000,
///     sign: "<sign>".into(),
///     bdstoken: "<bdstoken>".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`MboxMsgShareInfo`]
/// - [`EnterpriseMboxMsgStreaming`]
#[derive(Debug, Clone)]
pub struct EnterpriseMboxMsgShareInfo {
    /// Sender Baidu user ID (`from_uk`).
    pub from_uk: u64,
    /// Recipient Baidu user ID (`to_uk`) for direct messages (`type=1`).
    pub to_uk: Option<u64>,
    /// Group ID (`gid`) for group messages (`type=2`).
    pub gid: Option<u64>,
    /// 64-bit file ID inside the message (`fs_id`).
    pub fs_id: u64,
    /// Message identifier (`msg_id`).
    pub msg_id: String,
    /// Request Unix timestamp in seconds (`timestamp`).
    pub timestamp: u64,
    /// Message share signature (`sign`).
    pub sign: String,
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
}

impl Endpoint for EnterpriseMboxMsgShareInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/mbox/msg/shareinfo";
    type Response = MboxShareInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("from_uk", self.from_uk);
        if let Some(gid) = self.gid {
            query.push("gid", gid).push("type", 2);
        } else {
            query.push("to_uk", self.to_uk.unwrap_or(0)).push("type", 1);
        }
        query
            .push("fs_id", self.fs_id)
            .push("msg_id", &self.msg_id)
            .push("timestamp", self.timestamp)
            .push("sign", &self.sign)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }
}

/// Enterprise variant of [`MboxMsgStreaming`] (`/mid_enterprise_v2/mbox/msg/streaming`).
///
/// Fixed parameters include `ehps=0`, `esl=1`, `isplayer=1`, and `check_blue=1`, plus optional
/// `adToken`. Direct messages use `type=1` with `to_uk`; group messages use `type=2` with `gid`.
///
/// Ref: `browserengine.dll @ 0x1805ecb50, 0x180a34100`.
///
/// # Responses
/// - `200`: HLS playlist / streaming manifest bytes (or JSON error envelope on failure).
/// - `0`: Success (when a JSON envelope is returned).
/// - `!= 0`: API error.
///
/// # Example
/// ```ignore
/// let resp = client.execute(&im::EnterpriseMboxMsgStreaming {
///     stream_type: "M3U8_AUTO_720".into(),
///     from_uk: 123456,
///     to_uk: Some(654321),
///     gid: None,
///     fs_id: 987654,
///     msg_id: "msg_1".into(),
///     timestamp: 1_700_000_000,
///     sign: "<sign>".into(),
///     bdstoken: "<bdstoken>".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`MboxMsgStreaming`]
/// - [`EnterpriseMboxMsgShareInfo`]
#[derive(Debug, Clone)]
pub struct EnterpriseMboxMsgStreaming {
    /// Streaming profile selector (`stream_type`, e.g. `M3U8_AUTO_720`).
    pub stream_type: String,
    /// Sender Baidu user ID (`from_uk`).
    pub from_uk: u64,
    /// Recipient Baidu user ID (`to_uk`) for direct messages (`type=1`).
    pub to_uk: Option<u64>,
    /// Group ID (`gid`) for group messages (`type=2`).
    pub gid: Option<u64>,
    /// 64-bit file ID inside the message (`fs_id`).
    pub fs_id: u64,
    /// Message identifier (`msg_id`).
    pub msg_id: String,
    /// Request Unix timestamp in seconds (`timestamp`).
    pub timestamp: u64,
    /// Message streaming signature (`sign`).
    pub sign: String,
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
}

impl Endpoint for EnterpriseMboxMsgStreaming {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/mbox/msg/streaming";
    type Response = MboxStreamingResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("stream_type", &self.stream_type)
            .push("ehps", 0)
            .push("esl", 1)
            .push("from_uk", self.from_uk);
        if let Some(gid) = self.gid {
            query.push("gid", gid).push("type", 2);
        } else {
            query.push("to_uk", self.to_uk.unwrap_or(0)).push("type", 1);
        }
        query
            .push("fs_id", self.fs_id)
            .push("msg_id", &self.msg_id)
            .push("timestamp", self.timestamp)
            .push("sign", &self.sign)
            .push("bdstoken", &self.bdstoken);
        Ok(query.into_vec())
    }
}

/// Batch streaming endpoint for Mbox messages (`/basembox/batch/streaming`).
///
/// Uses `timestamp` with a `-28800s` (UTC+8) offset and a `sign` computed over the preimage
/// `{path}{timestamp}30c0d9cbabc05b57674034e585cd903b`. Uses the `stream_type=` query parameter
/// (unlike `type=` on `/api/batch/streaming`, `/share/batch/streaming`, and `/star/batch/streaming`),
/// with optional `check_blue=1`, `vip=2`, `esl=1`, `isplayer=1`, `trans=hdr:1`, `shortvideo_scene=1`,
/// and `sv_token=` parameters.
///
/// Ref: `kernel.dll @ 0x1804b87c0`.
///
/// # Responses
/// - `0`: Success - returns batch streaming segment/URL metadata.
/// - `!= 0`: API error.
///
/// # Example
/// ```ignore
/// let resp = client.execute(&im::BaseMboxBatchStreaming {
///     timestamp: 1_700_000_000,
///     sign: "<batch_sign>".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`crate::api::media::BatchStreaming`]
#[derive(Debug, Clone)]
pub struct BaseMboxBatchStreaming {
    /// Request Unix timestamp in seconds (`timestamp`, adjusted by `-28800s` / UTC+8 offset).
    pub timestamp: u64,
    /// Batch streaming request signature (`sign`) computed over `{path}{timestamp}30c0d9cbabc05b57674034e585cd903b`.
    pub sign: String,
}

impl Endpoint for BaseMboxBatchStreaming {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/basembox/batch/streaming";
    type Response = MboxStreamingResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("timestamp", self.timestamp)
            .push("sign", &self.sign);
        Ok(query.into_vec())
    }
}

// ============================================================================
// IMBox messaging & recent shared files
// ============================================================================

/// Fetches recent updated files inside a group IM session (`/imbox/file/recentv2`).
///
/// Caller in `@baidu/disk-im-c/api/docLib.js` merges `defaultVerifyOption` (`app_id=250528`,
/// `web=1`, etc.) with `session_id` and `id` (page number/cursor).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@1638; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@73578; core.asar:renderer.js@2069091`.
///
/// # Responses
/// - `0`: Success - returns `data.recentlist` and `data.hasmore`.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct ImboxFileRecentV2 {
    /// Group IM session identifier (`session_id`).
    pub session_id: String,
    /// Page number or pagination cursor (`id`).
    pub id: u64,
}

/// Inner `data` payload returned by [`ImboxFileRecentV2`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImboxRecentFileData {
    /// Recent updated file entries (each item may include nested `meta`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub recentlist: Vec<serde_json::Value>,
    /// Whether additional pages are available (`hasmore`).
    #[serde(default)]
    pub hasmore: bool,
    /// Additional pagination or metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`ImboxFileRecentV2`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImboxFileRecentV2Response {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Recent file list container.
    #[serde(default)]
    pub data: Option<ImboxRecentFileData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ImboxFileRecentV2 {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/imbox/file/recentv2";
    type Response = ImboxFileRecentV2Response;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("web", 1)
            .push("session_id", &self.session_id)
            .push("id", self.id);
        Ok(query.into_vec())
    }
}

/// Session entry returned by IMBox message pull endpoints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImboxSession {
    /// Unread message count for the session (`unreadcount`).
    #[serde(default)]
    pub unreadcount: i64,
    /// Message records returned for this session (`msgrecord`).
    #[serde(default)]
    pub msgrecord: Vec<serde_json::Value>,
    /// Additional session metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`ImboxMsgPull`], [`ImboxMsgPullGet`], and [`EnterpriseImboxMsgPull`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImboxMsgPullResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Returned IM sessions and unread counts/messages.
    #[serde(default)]
    pub sessions: Vec<ImboxSession>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Pulls IMBox session list and unread message counts via form-encoded `POST` (`/imbox/msg/pull`).
///
/// Matches `mod229601.r4` (`l.post(url, qs.stringify(params))`) in `core.asar`.
///
/// Ref: `core.asar:renderer.js@6313794 (mod229601.r4), @7912797; core.asar:main.js@74373 (imbox_pull_msg)`.
///
/// # Responses
/// - `0`: Success - returns `sessions` with `unreadcount` and optional `msgrecord` entries.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct ImboxMsgPull {
    /// Pull mode flag (`pulltype`, e.g. `0` for session summary / unread counts).
    pub pulltype: i64,
    /// Session ID list serialized as a JSON string (`sids`, e.g. `[]`).
    pub sids: Vec<String>,
    /// Whether to include user profile details (`needprofile`, e.g. `1`).
    pub needprofile: i64,
    /// Account identity selector (`identity`, `0` = personal).
    pub identity: i64,
    /// Optional flag to include transfer sessions (`showtransfer`, e.g. `1`).
    pub showtransfer: Option<i64>,
}

impl Endpoint for ImboxMsgPull {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/imbox/msg/pull";
    type Response = ImboxMsgPullResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("pulltype", self.pulltype)
            .push_json("sids", &self.sids)?
            .push("needprofile", self.needprofile)
            .push("identity", self.identity)
            .push_opt("showtransfer", self.showtransfer);
        Ok(form.into_form())
    }
}

/// Pulls IMBox messages for specific sessions via `GET` (`/imbox/msg/pull`).
///
/// Matches `mod229601.TE` (`l.get(url, params)`) called in `core.asar:2842.js@3351178` for
/// link-subscription message polling.
///
/// Ref: `core.asar:renderer.js@6312845 (mod229601.TE); core.asar:2842.js@3351178`.
///
/// # Responses
/// - `0`: Success - returns `sessions[0].msgrecord` containing `file_list` and `cursor`.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct ImboxMsgPullGet {
    /// Pull mode flag (`pulltype`, e.g. `1`).
    pub pulltype: i64,
    /// Session IDs serialized as a JSON array (`sids`).
    pub sids: Vec<String>,
    /// Whether to include user profile details (`needprofile`, e.g. `1`).
    pub needprofile: i64,
    /// Account identity selector (`identity`, `0` = personal).
    pub identity: i64,
    /// Optional flag to include shared links (`showlink`, e.g. `"true"`).
    pub showlink: Option<String>,
    /// Optional new-share notification flag (`new_share_notice`, e.g. `1`).
    pub new_share_notice: Option<i64>,
    /// Optional per-session cursor object serialized as JSON (`cursors`, e.g. `{sid: {scursor, ecursor}}`).
    pub cursors: Option<serde_json::Value>,
}

impl Endpoint for ImboxMsgPullGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/imbox/msg/pull";
    type Response = ImboxMsgPullResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("pulltype", self.pulltype)
            .push_json("sids", &self.sids)?
            .push("needprofile", self.needprofile)
            .push("identity", self.identity)
            .push_opt("showlink", self.showlink.as_deref())
            .push_opt("new_share_notice", self.new_share_notice);
        if let Some(cursors) = &self.cursors {
            query.push_json("cursors", cursors)?;
        }
        Ok(query.into_vec())
    }
}

/// Enterprise variant of [`ImboxMsgPull`] (`/mid_enterprise_v2/imbox/msg/pull`).
///
/// Passes `ciduk` as a query parameter and form-encoded session pull fields in the `POST` body.
///
/// Ref: `core.asar:renderer.js@8405207 (mod926982.Y_); core.asar:6254.js`.
///
/// # Responses
/// - `0`: Success - returns `sessions` with `unreadcount` for the enterprise account.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct EnterpriseImboxMsgPull {
    /// Enterprise user identifier (`ciduk`) sent in the query string.
    pub ciduk: String,
    /// Pull mode flag (`pulltype`, e.g. `0`).
    pub pulltype: i64,
    /// Session ID list serialized as a JSON string (`sids`, e.g. `[]`).
    pub sids: Vec<String>,
    /// Whether to include profile details (`needprofile`, e.g. `1`).
    pub needprofile: i64,
    /// Account identity selector (`identity`, `2` = enterprise).
    pub identity: i64,
}

impl Endpoint for EnterpriseImboxMsgPull {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/imbox/msg/pull";
    type Response = ImboxMsgPullResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("ciduk", &self.ciduk);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("pulltype", self.pulltype)
            .push_json("sids", &self.sids)?
            .push("needprofile", self.needprofile)
            .push("identity", self.identity);
        Ok(form.into_form())
    }
}

/// JSON payload wrapped inside the `data` form parameter of [`ImboxMsgSend`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImboxMsgSendPayload {
    /// Send target mode (`send_type`, e.g. `3` observed for pallet/direct sends).
    pub send_type: i64,
    /// Message type (`msg_type`: `1` = text, `2` = file, `140` = pallet/system card).
    pub msg_type: i64,
    /// Text message body (`msg`, empty string for file-only messages).
    pub msg: String,
    /// Receiver identifiers (`receiver`: UK or GID strings).
    pub receiver: Vec<String>,
    /// Optional receiver display names (`receiver_name`, included for direct peer sends).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver_name: Option<Vec<String>>,
    /// Attached file IDs (`fs_ids`, empty array for text-only messages).
    pub fs_ids: Vec<u64>,
}

/// Sends a single text, file, or system-card IM message (`/imbox/msg/send`).
///
/// The desktop wrapper (`mod229601.sj`) submits `data=<JSON>` as an
/// `application/x-www-form-urlencoded` field.
///
/// Ref: `core.asar:renderer.js@6313942 (mod229601.sj); core.asar:6931.js@216830; core.asar:2842.js@3225534`.
///
/// # Responses
/// - `0`: Success - message sent / receiver notified.
/// - `2` / `2133`: Send failed, retry later.
/// - `2125`: Message exceeds the 500-character limit.
/// - `2135`: Blocked by recipient blacklist.
/// - `2136`: Recipient rejects messages from non-friends.
/// - `2162`: Not yet friends with recipient.
/// - `18102`: File is not saved in Netdisk and cannot be sent.
#[derive(Debug, Clone)]
pub struct ImboxMsgSend {
    /// Message payload serialized as JSON into the `data` form field.
    pub data: ImboxMsgSendPayload,
}

impl Endpoint for ImboxMsgSend {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/imbox/msg/send";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("data", &self.data)?;
        Ok(form.into_form())
    }
}

/// Clears the unread counter for an IMBox session (`/imbox/msg/setzero`).
///
/// Ref: `core.asar:renderer.js@6309825 (mod229601.YG); core.asar:6068.js@339327`.
///
/// # Responses
/// - `0`: Success - session unread count reset to zero.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct ImboxMsgSetZero {
    /// Session ID (`sid`, e.g. `03_<min_uk>_<max_uk>`).
    pub sid: String,
    /// Current Unix timestamp in seconds (`timestamp`).
    pub timestamp: u64,
    /// Last-read Unix timestamp in seconds (`lastreadtime`).
    pub lastreadtime: u64,
}

impl Endpoint for ImboxMsgSetZero {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/imbox/msg/setzero";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("sid", &self.sid)
            .push("timestamp", self.timestamp)
            .push("lastreadtime", self.lastreadtime);
        Ok(form.into_form())
    }
}

/// JSON payload wrapped inside the `data` form parameter of [`ImboxMultiMsgTask`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImboxMultiMsgTaskPayload {
    /// Target group session IDs (`receiver_gid`).
    pub receiver_gid: Vec<String>,
    /// Target friend Baidu user IDs (`receiver_uk`).
    pub receiver_uk: Vec<u64>,
    /// Accompanying text message (`msg`).
    pub msg: String,
    /// File IDs to share with every recipient (`fs_ids`).
    pub fs_ids: Vec<u64>,
}

/// Creates a multi-recipient IM file-sharing task (`/imbox/multimsg/task`).
///
/// The desktop wrapper (`mod229601.ax`) submits `data=<JSON>` as an
/// `application/x-www-form-urlencoded` field.
///
/// Ref: `core.asar:renderer.js@6309767 (mod229601.ax); core.asar:6931.js@216175`.
///
/// # Responses
/// - `0`: Success - batch message task accepted.
/// - `2134`: Too many sessions selected (maximum 200).
/// - `2138`: Too many group sessions selected (maximum 50).
/// - `2139`: Too many friend sessions selected (maximum 150).
#[derive(Debug, Clone)]
pub struct ImboxMultiMsgTask {
    /// Batch send payload serialized as JSON into the `data` form field.
    pub data: ImboxMultiMsgTaskPayload,
}

impl Endpoint for ImboxMultiMsgTask {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/imbox/multimsg/task";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("data", &self.data)?;
        Ok(form.into_form())
    }
}

// ============================================================================
// Mbox transfer, batch transfer & session file management
// ============================================================================

/// Response payload for [`MboxMsgTransfer`] and [`MboxBatchTransferCommit`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxTransferCommitResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Asynchronous transfer task ID when the transfer runs in the background (`task_id`).
    #[serde(default)]
    pub task_id: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Commits a batch transfer of up to 100 IM message shares into the caller's Netdisk
/// (`/mbox/batchtransfer/commit`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/transfer.js@1301; app.asar:node_modules/@baidu/disk-im-c/components/common/imTransfer/index.vue@16376; core.asar:renderer.js@2056600`.
///
/// # Responses
/// - `0`: Success - returns `task_id` for polling via [`MboxBatchTransferStatus`].
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct MboxBatchTransferCommit {
    /// Optional session CSRF token (`bdstoken`) sent in the query string.
    pub bdstoken: Option<String>,
    /// Message IDs to transfer, serialized as a JSON array (`msg_ids`, max 100).
    pub msg_ids: Vec<String>,
    /// Destination directory path inside Netdisk (`path`).
    pub path: String,
    /// Group ID (`gid`); when set, sends `type=2` (group), otherwise `type=1` (direct).
    pub gid: Option<u64>,
}

impl Endpoint for MboxBatchTransferCommit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/batchtransfer/commit";
    type Response = MboxTransferCommitResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("web", 1)
            .push_opt("bdstoken", self.bdstoken.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("msg_ids", &self.msg_ids)?
            .push("path", &self.path);
        if let Some(gid) = self.gid {
            form.push("type", 2).push("gid", gid);
        } else {
            form.push("type", 1);
        }
        Ok(form.into_form())
    }
}

/// Polls progress for a batch IM transfer task (`/mbox/batchtransfer/status`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/transfer.js@1560; app.asar:node_modules/@baidu/disk-im-c/components/common/imTransfer/index.vue@17389; core.asar:renderer.js@2056744`.
///
/// # Responses
/// - `0`: Success - returns `total`, `process` (remaining), and `success` counts.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct MboxBatchTransferStatus {
    /// Task ID returned by [`MboxBatchTransferCommit`] (`task_id`).
    pub task_id: String,
    /// Task type flag (`type`, caller passes `1`).
    pub task_type: i64,
}

/// Response payload for [`MboxBatchTransferStatus`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxBatchTransferStatusResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Total number of messages in the batch task (`total`).
    #[serde(default)]
    pub total: u64,
    /// Number of messages still pending processing (`process`; `0` when complete).
    #[serde(default)]
    pub process: u64,
    /// Number of messages transferred successfully (`success`).
    #[serde(default)]
    pub success: u64,
    /// Additional status fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxBatchTransferStatus {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/batchtransfer/status";
    type Response = MboxBatchTransferStatusResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("web", 1)
            .push("task_id", &self.task_id)
            .push("type", self.task_type);
        Ok(query.into_vec())
    }
}

/// Transfers files shared in a personal or group IM message to Netdisk (`/mbox/msg/transfer`).
///
/// Direct messages use `type=1` with `to_uk` (or `to_ciduk` in B2B contexts); group messages use
/// `type=2` with `gid`.
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/transfer.js@757; app.asar:node_modules/@baidu/disk-im-c/components/common/imTransfer/index.vue@12672; core.asar:renderer.js@6314416 (mod229601.vE)`.
///
/// # Responses
/// - `0`: Success - completed synchronously if `task_id` is absent, otherwise poll `task_id`.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct MboxMsgTransfer {
    /// Optional session CSRF token (`bdstoken`) sent in the query string.
    pub bdstoken: Option<String>,
    /// Target directory path inside Netdisk (`path`).
    pub path: String,
    /// Sender personal user ID (`from_uk`).
    pub from_uk: Option<u64>,
    /// Sender enterprise user ID (`from_ciduk`, replaces `from_uk` in `handle2BParam`).
    pub from_ciduk: Option<String>,
    /// Recipient personal user ID (`to_uk`) for direct messages (`type=1`).
    pub to_uk: Option<u64>,
    /// Recipient enterprise user ID (`to_ciduk`, replaces `to_uk` in `handle2BParam`).
    pub to_ciduk: Option<String>,
    /// Message ID containing the shared file(s) (`msg_id`).
    pub msg_id: Option<String>,
    /// Group ID (`gid`) for group messages (`type=2`).
    pub gid: Option<u64>,
    /// File IDs to transfer, serialized as a JSON array (`fs_ids`).
    pub fs_ids: Vec<u64>,
    /// Conflict resolution strategy (`ondup`, defaults to `newcopy`).
    pub ondup: OnDup,
    /// Execution mode (`async`: `1` in `core.asar:mod229601.vE`, `4` in `disk-im-c/imTransfer`).
    pub async_mode: u8,
}

impl Endpoint for MboxMsgTransfer {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/msg/transfer";
    type Response = MboxTransferCommitResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("web", 1)
            .push_opt("bdstoken", self.bdstoken.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("app_id", AppId::Personal)
            .push("path", &self.path)
            .push_opt("from_uk", self.from_uk)
            .push_opt("from_ciduk", self.from_ciduk.as_deref())
            .push_opt("to_uk", self.to_uk)
            .push_opt("to_ciduk", self.to_ciduk.as_deref())
            .push_opt("msg_id", self.msg_id.as_deref())
            .push("ondup", self.ondup)
            .push("async", self.async_mode)
            .push_json("fs_ids", &self.fs_ids)?;
        if let Some(gid) = self.gid {
            form.push("gid", gid).push("type", 2);
        } else {
            form.push("type", 1);
        }
        Ok(form.into_form())
    }
}

/// Deletes shared file messages from a group IM library (`/mbox/group/deletemsg`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@975; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@71168; core.asar:renderer.js@2068756`.
///
/// # Responses
/// - `0`: Success - specified group messages deleted.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct MboxGroupDeleteMsg {
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
    /// Group ID (`gid`).
    pub gid: u64,
    /// Message IDs to delete, serialized as a JSON array (`msgid_list`).
    pub msgid_list: Vec<String>,
    /// Deletion type flag (`type`, caller passes `0`).
    pub delete_type: i64,
    /// Sender user ID (`from_uk`, required when caller is not the group owner).
    pub from_uk: Option<u64>,
}

impl Endpoint for MboxGroupDeleteMsg {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/group/deletemsg";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("bdstoken", &self.bdstoken)
            .push("gid", self.gid)
            .push_json("msgid_list", &self.msgid_list)?
            .push("type", self.delete_type)
            .push_opt("from_uk", self.from_uk);
        Ok(query.into_vec())
    }
}

/// Cancels (deletes) shared file messages in a direct peer-to-peer chat (`/mbox/msg/cancelshare`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@1391; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@71087; core.asar:renderer.js@2068962`.
///
/// # Responses
/// - `0`: Success - selected (or all) shared messages canceled.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct MboxMsgCancelShare {
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
    /// Recipient personal user ID (`to_uk`).
    pub to_uk: Option<u64>,
    /// Recipient enterprise user ID (`to_ciduk`, replaces `to_uk` in `handle2BParam`).
    pub to_ciduk: Option<String>,
    /// Message IDs to cancel, serialized as a JSON array (`msg_ids`).
    pub msg_ids: Vec<String>,
    /// Operation type (`op_type`: `0` = cancel listed `msg_ids`, `1` = cancel all).
    pub op_type: u8,
}

impl Endpoint for MboxMsgCancelShare {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/msg/cancelshare";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("web", 1)
            .push("bdstoken", &self.bdstoken)
            .push_opt("to_uk", self.to_uk)
            .push_opt("to_ciduk", self.to_ciduk.as_deref())
            .push_json("msg_ids", &self.msg_ids)?
            .push("op_type", self.op_type);
        Ok(query.into_vec())
    }
}

/// Fetches recent IM chat session history (`/mbox/msg/historysession`).
///
/// Ref: `core.asar:renderer.js@6309478 (mod229601.Gg); core.asar:6931.js@211146; core.asar:main.js@72727 (get_recent_list)`.
///
/// # Responses
/// - `0`: Success - returns recent sessions in `records`.
/// - `!= 0`: API error.
#[derive(Debug, Clone, Default)]
pub struct MboxMsgHistorySession;

/// Response payload for [`MboxMsgHistorySession`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxHistorySessionResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Recent conversation session records (`records`).
    #[serde(default)]
    pub records: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxMsgHistorySession {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/msg/historysession";
    type Response = MboxHistorySessionResponse;
}

/// Queries shared files within a direct peer-to-peer chat session (`/mbox/msg/sessioninfo`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@453; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@38778; core.asar:renderer.js@2068523`.
///
/// # Responses
/// - `0`: Success - returns `records.list`, `records.cursor`, and `records.has_more`.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct MboxMsgSessionInfo {
    /// Record type selector (`type`, caller passes `2` to fetch shared files only).
    pub record_type: i64,
    /// Peer personal user ID (`to_uk`).
    pub to_uk: Option<u64>,
    /// Peer enterprise user ID (`to_ciduk`, replaces `to_uk` in `handle2BParam`).
    pub to_ciduk: Option<String>,
    /// Pagination cursor returned by the previous response (`cursor`).
    pub cursor: Option<String>,
}

/// Inner `records` container returned by [`MboxMsgSessionInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxSessionInfoRecords {
    /// Pagination cursor for fetching the next batch (`cursor`).
    #[serde(default)]
    pub cursor: Option<serde_json::Value>,
    /// Whether more shared files are available (`has_more`).
    #[serde(default)]
    pub has_more: serde_json::Value,
    /// Shared file message entries (`list`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional session record metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`MboxMsgSessionInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxSessionInfoResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Session file records container (`records`).
    #[serde(default)]
    pub records: Option<MboxSessionInfoRecords>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxMsgSessionInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/msg/sessioninfo";
    type Response = MboxSessionInfoResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("type", self.record_type)
            .push_opt("to_uk", self.to_uk)
            .push_opt("to_ciduk", self.to_ciduk.as_deref())
            .push_opt("cursor", self.cursor.as_deref());
        Ok(form.into_form())
    }
}

// ============================================================================
// Groups, friends, search & verification
// ============================================================================

/// Fetches the caller's friend-addition QR code image (`/api/getaddfriendqrcode`).
///
/// The desktop client uses `/api/getaddfriendqrcode?web=1&clienttype=0` as `DEFAULT_QRCODE_SRC`.
/// Returns raw image bytes on HTTP `200`, or a JSON error envelope on failure.
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/service.js@744; core.asar:renderer.js@2927318, @8252618`.
///
/// # Responses
/// - `200`: QR code image stream bytes.
/// - `!= 0`: JSON error envelope.
#[derive(Debug, Clone, Default)]
pub struct GetAddFriendQrCode;

impl Endpoint for GetAddFriendQrCode {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanBootstrap;
    const PATH: &'static str = "/api/getaddfriendqrcode";
    type Response = BinaryStreamResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("web", 1).push("clienttype", 0);
        Ok(query.into_vec())
    }
}

/// Lists groups the caller belongs to (`/mbox/group/list`).
///
/// Ref: `core.asar:renderer.js@6309428 (mod229601.oq); core.asar:6931.js@210828; core.asar:main.js@72682 (get_group_list)`.
///
/// # Responses
/// - `0`: Success - returns `count` and `records`.
/// - `!= 0`: API error.
#[derive(Debug, Clone, Default)]
pub struct MboxGroupList {
    /// Pagination offset (`start`, begins at `0`).
    pub start: u64,
}

/// Response payload for [`MboxGroupList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxGroupListResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Total number of groups (`count`).
    #[serde(default)]
    pub count: u64,
    /// Group records returned for the requested page (`records`).
    #[serde(default)]
    pub records: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxGroupList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/group/list";
    type Response = MboxGroupListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("start", self.start);
        Ok(query.into_vec())
    }
}

/// Lists shared files in a group IM chat (`/mbox/group/listshare`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@634; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@35665; core.asar:renderer.js@2068605`.
///
/// # Responses
/// - `0`: Success - returns `has_more`, `last_msg_time`, and `records.msg_list`.
/// - `2103`: User is not a member of the group.
/// - `2112`: Failed to fetch group shares.
#[derive(Debug, Clone)]
pub struct MboxGroupListShare {
    /// Share query type (`type`, caller passes `2`).
    pub share_type: i64,
    /// Group ID (`gid`).
    pub gid: u64,
    /// Maximum number of messages per page (`limit`, caller passes `50`).
    pub limit: u64,
    /// Descending sort flag (`desc`, caller passes `1`).
    pub desc: u8,
    /// Cursor timestamp from previous page (`last_msg_time`).
    pub last_msg_time: Option<u64>,
}

/// Inner `records` container returned by [`MboxGroupListShare`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxGroupListShareRecords {
    /// Group shared file message entries (`msg_list`).
    #[serde(default)]
    pub msg_list: Vec<serde_json::Value>,
    /// Additional record fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`MboxGroupListShare`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxGroupListShareResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Whether additional pages exist (`has_more`).
    #[serde(default)]
    pub has_more: serde_json::Value,
    /// Pagination timestamp cursor for the next page (`last_msg_time`).
    #[serde(default)]
    pub last_msg_time: Option<serde_json::Value>,
    /// Container holding `msg_list`.
    #[serde(default)]
    pub records: Option<MboxGroupListShareRecords>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxGroupListShare {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/group/listshare";
    type Response = MboxGroupListShareResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("type", self.share_type)
            .push("gid", self.gid)
            .push("limit", self.limit)
            .push("desc", self.desc)
            .push_opt("last_msg_time", self.last_msg_time);
        Ok(query.into_vec())
    }
}

/// Pre-joins (inspects) or joins a Baidu Netdisk IM group (`/mbox/group/join`).
///
/// Matches `buildJoinGroupParams` in `@baidu/disk-im-c/components/addFriendDialog/service.js`.
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/service.js@7616; app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/controller.js@3467; core.asar:main.js@279741`.
///
/// # Responses
/// - `0`: Success - joined (or pre-join info returned in `records`).
/// - `112`: Invite link expired.
/// - `113`: Signature error.
/// - `2100`: User is already a member of the group.
/// - `2102`: Group does not exist.
/// - `2103`: User is not in the group.
/// - `2107`: Permission denied.
/// - `2119`: Group is full.
/// - `8011`: Risk/safety verification required on mobile.
#[derive(Debug, Clone)]
pub struct MboxGroupJoin {
    /// Target group ID (`gid`).
    pub gid: String,
    /// Inviter Baidu user ID (`invite_uk`).
    pub invite_uk: String,
    /// Invite timestamp (`invite_time`).
    pub invite_time: String,
    /// Invite signature (`sign`).
    pub sign: String,
    /// `true` for pre-join group inspection (`pre_join=1`); `false` to join (`pre_join=0`).
    pub pre_join: bool,
    /// `true` when joining from a QR code (`source=1`); `false` for other entry points (`source=2`).
    pub from_qrcode: bool,
    /// Optional additional risk/anti-bot parameters merged by `AntiRequest.getAntiParams`.
    pub extra: BTreeMap<String, String>,
}

/// Inner `records` object returned during pre-join (`pre_join=1`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxGroupJoinRecords {
    /// Possibly replaced group ID (e.g. for auto-created overflow groups).
    #[serde(default)]
    pub gid: Option<serde_json::Value>,
    /// Possibly refreshed join signature.
    #[serde(default)]
    pub sign: Option<String>,
    /// Additional group join record fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`MboxGroupJoin`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxGroupJoinResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional server error message (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Optional pre-join records object (`records`).
    #[serde(default)]
    pub records: Option<MboxGroupJoinRecords>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxGroupJoin {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/group/join";
    type Response = MboxGroupJoinResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("gid", &self.gid)
            .push("invite_uk", &self.invite_uk)
            .push("invite_time", &self.invite_time)
            .push("sign", &self.sign)
            .push_bool("pre_join", self.pre_join)
            .push("source", if self.from_qrcode { 1 } else { 2 })
            .push("aid", 14839)
            .push("hjs", 1)
            .push("ev", "add_group")
            .push("app", "universe")
            .extend_map(&self.extra);
        Ok(query.into_vec())
    }
}

/// Risk-registered special group creation endpoint (`/mbox/group/specialcreate`).
///
/// Only registered in the `AntiRequest` risk SDK `urlMap` (`create_group`) inside
/// `@baidu/disk-im-c/components/addFriendDialog/risk.js`; no direct call site or parameter
/// schema exists in the desktop client bundle. Callers pass parameters explicitly via `params`.
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/risk.js@1124; core.asar:renderer.js@2943900`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: API error.
#[derive(Debug, Clone, Default)]
pub struct MboxGroupSpecialCreate {
    /// Caller-supplied request parameters (no schema recovered from the desktop bundle).
    pub params: BTreeMap<String, String>,
}

impl Endpoint for MboxGroupSpecialCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/group/specialcreate";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.extend_map(&self.params);
        Ok(form.into_form())
    }
}

/// Sends a friend request (`/mbox/relation/addfriend`).
///
/// Matches `buildAddFriendParams` and `submitVerification` in `@baidu/disk-im-c/components/addFriendDialog/`.
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/service.js@463; app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/controller.js@22289; core.asar:renderer.js@2955407`.
///
/// # Responses
/// - `0`: Success - check `status` (`2` = verification request sent, otherwise friend added).
/// - `-19`: Captcha challenge required.
/// - `2115`: Cannot add yourself.
/// - `2117`: Recipient's friend list is full.
/// - `2118`: Already friends.
/// - `2163`: Verification required - inspect `permission` (`type`: `0` = message, `2` = Q&A).
/// - `2164`: Wrong verification answer.
/// - `2165`: Recipient does not allow anyone to add them.
#[derive(Debug, Clone)]
pub struct MboxRelationAddFriend {
    /// Target Baidu user ID (`uk`).
    pub uk: u64,
    /// Relationship type (`type`, caller hardcodes `"normal"`).
    pub rel_type: String,
    /// Entry scene code (`scene`, caller hardcodes `0`).
    pub scene: i64,
    /// Session CSRF token (`bdstoken`).
    pub bdstoken: String,
    /// Verification message text (`text`, used when `permission.type == 0`).
    pub text: Option<String>,
    /// Verification question answer (`answer`, used when `permission.type == 2`).
    pub answer: Option<String>,
    /// Captcha type returned after solving an `-19` challenge (`captchatype`).
    pub captchatype: Option<String>,
    /// Captcha token returned after solving an `-19` challenge (`captchaidentity`).
    pub captchaidentity: Option<String>,
}

/// Response payload for [`MboxRelationAddFriend`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxAddFriendResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional server error message (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Result status (`2` = verification request sent).
    #[serde(default)]
    pub status: Option<i64>,
    /// Verification challenge descriptor returned when `errno == 2163`.
    #[serde(default)]
    pub permission: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxRelationAddFriend {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/relation/addfriend";
    type Response = MboxAddFriendResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("uk", self.uk)
            .push("type", &self.rel_type)
            .push("scene", self.scene)
            .push("bdstoken", &self.bdstoken)
            .push_opt("text", self.text.as_deref())
            .push_opt("answer", self.answer.as_deref())
            .push_opt("captchatype", self.captchatype.as_deref())
            .push_opt("captchaidentity", self.captchaidentity.as_deref());
        Ok(query.into_vec())
    }
}

/// Lists the caller's IM friends / followed users (`/mbox/relation/getfollowlist`).
///
/// Ref: `core.asar:renderer.js@6309428 (mod229601.H8); core.asar:6931.js@210485; core.asar:main.js@72625 (get_friend_list)`.
///
/// # Responses
/// - `0`: Success - returns `records` and `has_more` (`1` = more pages available).
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct MboxRelationGetFollowList {
    /// Pagination offset (`start`, begins at `0`).
    pub start: u64,
    /// Page size (`limit`, wrapper defaults to `20`).
    pub limit: u64,
}

/// Response payload for [`MboxRelationGetFollowList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxFollowListResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Whether additional pages exist (`has_more`, `1` = more pages).
    #[serde(default)]
    pub has_more: i64,
    /// Friend / follow entries (`records`).
    #[serde(default)]
    pub records: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxRelationGetFollowList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/relation/getfollowlist";
    type Response = MboxFollowListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("start", self.start).push("limit", self.limit);
        Ok(query.into_vec())
    }
}

/// Queries a user's friend-verification privacy setting (`/mbox/relation/newfriendverification/get`).
///
/// Ref: `core.asar:renderer.js@6310475 (mod229601.l8); core.asar:3334.js@731838; core.asar:main.js@73103 (privacy_get)`.
///
/// # Responses
/// - `0`: Success - returns `data.type`, and when `type == 2`, `data.question` and `data.setting`.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct MboxNewFriendVerificationGet {
    /// Baidu user ID (`uk`).
    pub uk: u64,
}

/// Inner `data` payload returned by [`MboxNewFriendVerificationGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxNewFriendVerificationData {
    /// Verification mode (`type`: `2` = question & answer).
    #[serde(default, rename = "type")]
    pub verification_type: i64,
    /// Verification question prompt (`question`).
    #[serde(default)]
    pub question: Option<String>,
    /// Configured verification answer (`setting`).
    #[serde(default)]
    pub setting: Option<String>,
    /// Additional setting fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`MboxNewFriendVerificationGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxNewFriendVerificationGetResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Friend verification setting payload (`data`).
    #[serde(default)]
    pub data: Option<MboxNewFriendVerificationData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxNewFriendVerificationGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/relation/newfriendverification/get";
    type Response = MboxNewFriendVerificationGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("uk", self.uk);
        Ok(query.into_vec())
    }
}

/// Updates the caller's friend-verification privacy setting (`/mbox/relation/newfriendverification/set`).
///
/// Ref: `core.asar:renderer.js@6310444 (mod229601.EF); core.asar:3334.js@603284, @604331; core.asar:main.js@73172 (privacy_set)`.
///
/// # Responses
/// - `0`: Success - privacy setting updated.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct MboxNewFriendVerificationSet {
    /// Verification mode (`type`; `2` requires `question` and `setting`).
    pub verification_type: i64,
    /// Verification question prompt (`question`).
    pub question: Option<String>,
    /// Expected verification answer (`setting`).
    pub setting: Option<String>,
}

impl Endpoint for MboxNewFriendVerificationSet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/relation/newfriendverification/set";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("type", self.verification_type);
        if let (Some(question), Some(setting)) = (&self.question, &self.setting) {
            query.push("question", question).push("setting", setting);
        }
        Ok(query.into_vec())
    }
}

/// Searches Baidu Netdisk users or groups by account, phone number, or group number
/// (`/mbox/usergroup/search`).
///
/// Verified as HTTP `GET` in `@baidu/disk-im-c/components/addFriendDialog/service.js` and
/// `core.asar:renderer.js@2954380`. For phone searches (`encrypt=true`), `user_list` holds
/// `base64(RC4(JSON.stringify([phone]), "7FED2719FC7E4D5602FB1D9D11AFA01B"))` and the server
/// responds with text encrypted with the same RC4 key.
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/components/addFriendDialog/service.js@7616; core.asar:renderer.js@2930542, @2954380; core.asar:main.js@279699`.
///
/// # Responses
/// - `0`: Success - `list[1]` holds the matched entry (`type=100` friend, `type=101` group).
/// - `8011`: Risk/safety verification required on mobile.
/// - `80332`: Risk control rejection message in `errmsg`.
#[derive(Debug, Clone)]
pub struct MboxUserGroupSearch {
    /// Search mode (`searchtype`, caller uses `3`).
    pub searchtype: i64,
    /// Raw query string sent as `user_list` (JSON array string, or base64 RC4 ciphertext when `encrypt` is `true`).
    pub user_list: String,
    /// Set to `true` for encrypted phone-number search (`encrypt=1`).
    pub encrypt: bool,
    /// Include standard desktop risk metadata (`aid=14839`, `hjs=1`, `ev=search_group`, `app=universe`).
    pub include_risk_fields: bool,
    /// Optional extra anti-bot parameters returned by `AntiRequest.getAntiParams`.
    pub extra: BTreeMap<String, String>,
}

/// Response payload for [`MboxUserGroupSearch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MboxUserGroupSearchResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional server error message (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Search results (`list[1]` holds `{type: 100|101, data: ...}` when matched).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MboxUserGroupSearch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mbox/usergroup/search";
    type Response = MboxUserGroupSearchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("searchtype", self.searchtype)
            .push("user_list", &self.user_list);
        if self.encrypt {
            query.push("encrypt", 1);
        }
        if self.include_risk_fields {
            query
                .push("aid", 14839)
                .push("hjs", 1)
                .push("ev", "search_group")
                .push("app", "universe");
        }
        query.extend_map(&self.extra);
        Ok(query.into_vec())
    }
}

// ============================================================================
// Transfer cards & AI knowledge notifications
// ============================================================================

/// Fetches recent transfer card entries (`/transfer/card`).
///
/// Ref: `core.asar:renderer.js@6309528 (mod229601.Yh); core.asar:2842.js@2963622; core.asar:main.js@72780 (get_transfer_card)`.
///
/// # Responses
/// - `0`: Success - returns `data.transfer_list`.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct TransferCard {
    /// Maximum number of transfer cards to return (`limit`, caller passes `15`).
    pub limit: u64,
}

/// Inner `data` payload returned by [`TransferCard`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TransferCardData {
    /// Transfer record list (`transfer_list`).
    #[serde(default)]
    pub transfer_list: Vec<serde_json::Value>,
    /// Additional transfer card metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`TransferCard`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TransferCardResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Transfer card container (`data`).
    #[serde(default)]
    pub data: Option<TransferCardData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for TransferCard {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/transfer/card";
    type Response = TransferCardResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("limit", self.limit);
        Ok(query.into_vec())
    }
}

/// Marks an AI knowledge-library notification message as read (`/aiknowledgeapi/msg/msgread`).
///
/// Full path verified in `core.asar:main.js@77338` and `core.asar:renderer.js@6288705` (the
/// catalog entry `/msg/msgread` is a truncated duplicate of this path).
///
/// Ref: `core.asar:renderer.js@6288705 (mod948879.Oz); core.asar:2842.js@3352617; core.asar:main.js@77338`.
///
/// # Responses
/// - `0`: Success - message marked read.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct AiKnowledgeMsgRead {
    /// Notification message ID (`msg_id`).
    pub msg_id: String,
}

impl Endpoint for AiKnowledgeMsgRead {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aiknowledgeapi/msg/msgread";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("msg_id", &self.msg_id);
        Ok(form.into_form())
    }
}

/// Lists unread AI knowledge-library notification messages (`/aiknowledgeapi/msg/unreadmsglist`).
///
/// Full path verified in `core.asar:main.js@77276` and `core.asar:renderer.js@6288642` (the
/// catalog entry `/msg/unreadmsglist` is a truncated duplicate of this path).
///
/// Ref: `core.asar:renderer.js@6288642 (mod948879.rp); core.asar:2842.js@3352454; core.asar:main.js@77276`.
///
/// # Responses
/// - `0`: Success - returns unread message items in `data`.
/// - `!= 0`: API error.
#[derive(Debug, Clone, Default)]
pub struct AiKnowledgeUnreadMsgList;

/// Unread notification item returned by [`AiKnowledgeUnreadMsgList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiKnowledgeUnreadMsgItem {
    /// Notification message ID (`msg_id`) passed to [`AiKnowledgeMsgRead`].
    #[serde(default)]
    pub msg_id: String,
    /// Additional task/notification fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`AiKnowledgeUnreadMsgList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiKnowledgeUnreadMsgListResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Unread notification messages (`data`).
    #[serde(default)]
    pub data: Vec<AiKnowledgeUnreadMsgItem>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for AiKnowledgeUnreadMsgList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/aiknowledgeapi/msg/unreadmsglist";
    type Response = AiKnowledgeUnreadMsgListResponse;
}

// ============================================================================
// BaseMbox auto-reply console (`/basembox/console/*`)
// ============================================================================

/// File reference object embedded inside `file_list` for auto-reply rules.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseMboxRuleFileRef {
    /// Netdisk 64-bit file ID (`fsid`).
    pub fsid: u64,
}

/// Generic mutation response envelope for `/basembox/console/*` endpoints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseMboxConsoleResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional user-facing error message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Creates an auto-reply rule (`/basembox/console/ruleadd`).
///
/// Caller in `@baidu/disk-im-c/api/autoReply.js` appends all parameters to the `POST` URL via
/// `toQuery(params)`, serializing array parameters as JSON strings.
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@499; core.asar:renderer.js@2908455`.
///
/// # Responses
/// - `0`: Success - rule created.
/// - `!= 0`: API error (display `show_msg`).
#[derive(Debug, Clone)]
pub struct BaseMboxConsoleRuleAdd {
    /// Entity type (`entity_type`, caller passes `1`).
    pub entity_type: i64,
    /// Rule category (`entity_id`: `1` = keyword reply, `2` = friend/follow welcome reply).
    pub entity_id: i64,
    /// Optional rule name (`rule_name`, used for keyword rules).
    pub rule_name: Option<String>,
    /// Trigger keywords (`key_words`, empty array for welcome replies).
    pub key_words: Vec<String>,
    /// Reply text content (`content`).
    pub content: String,
    /// Attached Netdisk files (`file_list`, up to 100 items).
    pub file_list: Vec<BaseMboxRuleFileRef>,
}

impl Endpoint for BaseMboxConsoleRuleAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/basembox/console/ruleadd";
    type Response = BaseMboxConsoleResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("entity_type", self.entity_type)
            .push("entity_id", self.entity_id)
            .push_opt("rule_name", self.rule_name.as_deref())
            .push_json("key_words", &self.key_words)?
            .push("content", &self.content)
            .push_json("file_list", &self.file_list)?;
        Ok(query.into_vec())
    }
}

/// Deletes an auto-reply rule (`/basembox/console/ruledelete`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@817; core.asar:renderer.js@2908587`.
///
/// # Responses
/// - `0`: Success - rule deleted.
/// - `!= 0`: API error (display `show_msg`).
#[derive(Debug, Clone)]
pub struct BaseMboxConsoleRuleDelete {
    /// Target rule identifier (`rule_id`).
    pub rule_id: String,
    /// Entity type (`entity_type`, caller passes `1`).
    pub entity_type: i64,
    /// Rule category (`entity_id`, caller passes `1`).
    pub entity_id: i64,
}

impl Endpoint for BaseMboxConsoleRuleDelete {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/basembox/console/ruledelete";
    type Response = BaseMboxConsoleResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("rule_id", &self.rule_id)
            .push("entity_type", self.entity_type)
            .push("entity_id", self.entity_id);
        Ok(query.into_vec())
    }
}

/// Lists auto-reply rules (`/basembox/console/rulelist`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@341; core.asar:renderer.js@2908390`.
///
/// # Responses
/// - `0`: Success - returns `data.rule_list` and optional `data.entity_status`.
/// - `!= 0`: API error (display `show_msg`).
#[derive(Debug, Clone)]
pub struct BaseMboxConsoleRuleList {
    /// Entity type (`entity_type`, caller passes `1`).
    pub entity_type: i64,
    /// Rule category (`entity_id`: `1` = keyword reply list, `2` = friend/follow welcome reply).
    pub entity_id: i64,
}

/// Auto-reply rule entry returned by [`BaseMboxConsoleRuleList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseMboxAutoReplyRule {
    /// Rule identifier (`rule_id`).
    #[serde(default)]
    pub rule_id: Option<serde_json::Value>,
    /// Rule display name (`rule_name`).
    #[serde(default)]
    pub rule_name: Option<String>,
    /// Configured trigger keywords (`keywords`).
    #[serde(default)]
    pub keywords: Vec<String>,
    /// Reply text content (`content`).
    #[serde(default)]
    pub content: Option<String>,
    /// Raw switch status flag (`switch_status`, inverted by UI when rendering).
    #[serde(default)]
    pub switch_status: Option<serde_json::Value>,
    /// Attached file entries (`rule_file_list`).
    #[serde(default)]
    pub rule_file_list: Vec<serde_json::Value>,
    /// Additional rule fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Inner `data` payload returned by [`BaseMboxConsoleRuleList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseMboxConsoleRuleListData {
    /// Global enable status for the entity (`entity_status`).
    #[serde(default)]
    pub entity_status: Option<serde_json::Value>,
    /// List of auto-reply rules (`rule_list`).
    #[serde(default)]
    pub rule_list: Vec<BaseMboxAutoReplyRule>,
    /// Additional container fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`BaseMboxConsoleRuleList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseMboxConsoleRuleListResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional user-facing error message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Auto-reply rule list container (`data`).
    #[serde(default)]
    pub data: Option<BaseMboxConsoleRuleListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for BaseMboxConsoleRuleList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/basembox/console/rulelist";
    type Response = BaseMboxConsoleRuleListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("entity_type", self.entity_type)
            .push("entity_id", self.entity_id);
        Ok(query.into_vec())
    }
}

/// Modifies an existing auto-reply rule (`/basembox/console/rulemodify`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@657; core.asar:renderer.js@2908520`.
///
/// # Responses
/// - `0`: Success - rule updated.
/// - `!= 0`: API error (display `show_msg`).
#[derive(Debug, Clone)]
pub struct BaseMboxConsoleRuleModify {
    /// Target rule identifier (`rule_id`).
    pub rule_id: String,
    /// Entity type (`entity_type`, caller passes `1`).
    pub entity_type: i64,
    /// Rule category (`entity_id`: `1` = keyword reply, `2` = friend/follow welcome reply).
    pub entity_id: i64,
    /// Optional rule name (`rule_name`, used for keyword rules).
    pub rule_name: Option<String>,
    /// Trigger keywords (`key_words`).
    pub key_words: Vec<String>,
    /// Reply text content (`content`).
    pub content: String,
    /// Attached Netdisk files (`file_list`, up to 100 items).
    pub file_list: Vec<BaseMboxRuleFileRef>,
    /// Optional switch status preserved during keyword rule edits (`switch_status`).
    pub switch_status: Option<i64>,
}

impl Endpoint for BaseMboxConsoleRuleModify {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/basembox/console/rulemodify";
    type Response = BaseMboxConsoleResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("rule_id", &self.rule_id)
            .push("entity_type", self.entity_type)
            .push("entity_id", self.entity_id)
            .push_opt("rule_name", self.rule_name.as_deref())
            .push_json("key_words", &self.key_words)?
            .push("content", &self.content)
            .push_json("file_list", &self.file_list)?
            .push_opt("switch_status", self.switch_status);
        Ok(query.into_vec())
    }
}

/// Entry in `rule_list` for [`BaseMboxConsoleRuleSwitchModify`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseMboxRuleSwitchItem {
    /// Entity type (`entity_type`, caller passes `1`).
    pub entity_type: i64,
    /// Rule category (`entity_id`, caller passes `1`).
    pub entity_id: i64,
    /// Rule identifier (`rule_id`).
    pub rule_id: serde_json::Value,
    /// Target switch status (`switch_status`: `0` = enabled, `1` = disabled per UI toggle).
    pub switch_status: i64,
}

/// Toggles enable/disable status for one or more keyword auto-reply rules
/// (`/basembox/console/ruleswitchmodify`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@989; core.asar:renderer.js@2908660`.
///
/// # Responses
/// - `0`: Success - rule switch states updated.
/// - `!= 0`: API error (display `show_msg`).
#[derive(Debug, Clone)]
pub struct BaseMboxConsoleRuleSwitchModify {
    /// Rules and their target switch statuses (`rule_list`).
    pub rule_list: Vec<BaseMboxRuleSwitchItem>,
}

impl Endpoint for BaseMboxConsoleRuleSwitchModify {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/basembox/console/ruleswitchmodify";
    type Response = BaseMboxConsoleResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_json("rule_list", &self.rule_list)?;
        Ok(query.into_vec())
    }
}

/// Toggles enable/disable status for friend/follow welcome auto-reply
/// (`/basembox/console/switchmodify`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/autoReply.js@1165; core.asar:renderer.js@2908738`.
///
/// # Responses
/// - `0`: Success - entity switch status updated.
/// - `!= 0`: API error (display `show_msg`).
#[derive(Debug, Clone)]
pub struct BaseMboxConsoleSwitchModify {
    /// Entity type (`entity_type`, caller passes `1`).
    pub entity_type: i64,
    /// Rule category (`entity_id`, caller passes `2`).
    pub entity_id: i64,
    /// Target switch status (`status`: `0` or `1`).
    pub status: i64,
}

impl Endpoint for BaseMboxConsoleSwitchModify {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/basembox/console/switchmodify";
    type Response = BaseMboxConsoleResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("entity_type", self.entity_type)
            .push("entity_id", self.entity_id)
            .push("status", self.status);
        Ok(query.into_vec())
    }
}

// ============================================================================
// BaseMbox enterprise follow & group file search
// ============================================================================

/// Queries follow status for an enterprise organization (`/basembox/follow/getinfo`).
///
/// Ref: `core.asar:renderer.js@2913635 (imcEnterpriseInvite.getInfoByFollow)`.
///
/// # Responses
/// - `0`: Success - returns `is_follow` and organization follow metadata.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct BaseMboxFollowGetInfo {
    /// Enterprise organization ID (`cid`).
    pub cid: u64,
}

/// Response payload for [`BaseMboxFollowGetInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseMboxFollowGetInfoResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Whether the caller currently follows the organization (`is_follow`).
    #[serde(default)]
    pub is_follow: Option<serde_json::Value>,
    /// Additional organization/follow metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for BaseMboxFollowGetInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/basembox/follow/getinfo";
    type Response = BaseMboxFollowGetInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", self.cid);
        Ok(query.into_vec())
    }
}

/// Follows an enterprise organization (`/basembox/follow/set`).
///
/// Ref: `core.asar:renderer.js@2913528 (imcEnterpriseInvite.pullApi)`.
///
/// # Responses
/// - `0`: Success - follow state updated.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct BaseMboxFollowSet {
    /// Action method (`method`, caller passes `"follow"`).
    pub method: String,
    /// Entry source code (`source`, caller passes `0`).
    pub source: i64,
    /// Enterprise organization ID (`cid`).
    pub cid: u64,
}

impl Endpoint for BaseMboxFollowSet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/basembox/follow/set";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", &self.method)
            .push("source", self.source)
            .push("cid", self.cid);
        Ok(query.into_vec())
    }
}

/// JSON search payload wrapped inside the `data` field of [`BaseMboxGroupSearch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseMboxGroupSearchPayload {
    /// Target group ID(s) (`gid`).
    pub gid: Vec<u64>,
    /// Search keyword (`key_word`).
    pub key_word: String,
    /// Host-computed search signature (`sign`).
    pub sign: String,
}

/// Search match item returned by [`BaseMboxGroupSearch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseMboxGroupSearchItem {
    /// File ID (`fsid`).
    #[serde(default)]
    pub fsid: Option<serde_json::Value>,
    /// Message ID (`msgId`).
    #[serde(default, rename = "msgId")]
    pub msg_id: Option<serde_json::Value>,
    /// Group ID (`groupId`).
    #[serde(default, rename = "groupId")]
    pub group_id: Option<serde_json::Value>,
    /// Creation timestamp (`cTime`).
    #[serde(default, rename = "cTime")]
    pub c_time: Option<serde_json::Value>,
    /// Directory flag (`is_dir`).
    #[serde(default)]
    pub is_dir: Option<serde_json::Value>,
    /// Thumbnail URL map (`thumbnailUrl`).
    #[serde(default, rename = "thumbnailUrl")]
    pub thumbnail_url: Option<serde_json::Value>,
    /// Additional file fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`BaseMboxGroupSearch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseMboxGroupSearchResponse {
    /// API status code (`0` = success; non-zero indicates an error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Matched group file items (`result`).
    #[serde(default)]
    pub result: Vec<BaseMboxGroupSearchItem>,
    /// Tokenized keyword highlight list (`tokenList`).
    #[serde(default, rename = "tokenList")]
    pub token_list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Searches files inside one or more group IM libraries (`/basembox/group/search`).
///
/// Ref: `app.asar:node_modules/@baidu/disk-im-c/api/docLib.js@811; app.asar:node_modules/@baidu/disk-im-c/components/docLib/index.vue@82426; core.asar:renderer.js@2068682`.
///
/// # Responses
/// - `0`: Success - returns `result` and `tokenList`.
/// - `!= 0`: API error.
#[derive(Debug, Clone)]
pub struct BaseMboxGroupSearch {
    /// Search request payload serialized as JSON into the `data` form parameter.
    pub data: BaseMboxGroupSearchPayload,
}

impl Endpoint for BaseMboxGroupSearch {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/basembox/group/search";
    type Response = BaseMboxGroupSearchResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("data", &self.data)?;
        Ok(form.into_form())
    }
}
