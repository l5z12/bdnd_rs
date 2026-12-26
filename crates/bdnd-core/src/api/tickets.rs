//! Acceleration tickets, membership queries, privilege checks, and video overspeed APIs.
//!
//! # Workflow: Acceleration Ticket Query & Consumption
//!
//! Discover available download speedup tickets (`type=16`) and redeem a `priviledge_id`.
//!
//! 1. **Query Available Tickets** ([`QuerySpeedupTickets`]): POST `method=query&type=16` with form body `vip_type` to list `priviledge_list[]`. Produces: `priviledge_id`.
//! 2. **Consume Ticket** ([`ConsumeSpeedupTicket`]): GET `method=consume&type=16&priviledge_id=<id>`; returns `speed_ret.{timestamp, duration, token}`. Produces: `speed_ret`.

use crate::crypto::compute_third_ticket_sign;
use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{
    AppId, HexMd5Lower, PrivilegeType, RemotePath, VipType, deserialize_i32_or_string_or_null,
    deserialize_i64_or_string, deserialize_opt_i64_or_string, deserialize_opt_string_or_number,
    deserialize_opt_u64_or_string, deserialize_string_or_null, deserialize_u64_or_string_or_null,
    deserialize_vec_or_null,
};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Lists available download acceleration tickets (`type=16`) and their `priviledge_id` values.
///
/// Pass a returned `priviledge_list[].priviledge_id` into [`ConsumeSpeedupTicket`] to activate
/// the boost.
///
/// Ref: `browserengine.dll @ 0x18092b3c0, 0x18092aca0, 0x18092b4f0`.
///
/// # Responses
///
/// - `0`: Success (`error_code` may be omitted on success) - returns ticket list, purchase eligibility, server timestamp, prompt metadata, and speed/size thresholds.
///
/// # Example
/// ```ignore
/// let resp = client.execute(&tickets::QuerySpeedupTickets { vip_type: VipType::Normal }).await?;
/// ```
///
/// # See also
/// - [`ConsumeSpeedupTicket`]
#[derive(Debug, Clone)]
pub struct QuerySpeedupTickets {
    /// User membership tier ([`VipType`]).
    pub vip_type: VipType,
}

/// Response returned by [`QuerySpeedupTickets`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QuerySpeedupTicketsResponse {
    /// Membership API status code (`0` = success; may be omitted on success).
    #[serde(
        default,
        alias = "errno",
        deserialize_with = "deserialize_i64_or_string"
    )]
    pub error_code: i64,
    /// Ticket-purchase eligibility flag (`can_buy`).
    #[serde(default)]
    pub can_buy: Option<serde_json::Value>,
    /// Server Unix timestamp in seconds (`timestamp`).
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub timestamp: Option<u64>,
    /// Available download speedup ticket entries containing `priviledge_id`.
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub priviledge_list: Vec<serde_json::Value>,
    /// UI prompt/button configuration for speedup offers (`speed_button_infos`).
    #[serde(default)]
    pub speed_button_infos: Option<serde_json::Value>,
    /// Baseline download speed estimate in bytes/sec (defaults to `1048576` / 1 MiB/s if absent or `< 51200`).
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub base_speed: Option<u64>,
    /// Advertised acceleration percentage (may be negative; defaults to `50` if absent or negative).
    #[serde(default, deserialize_with = "deserialize_opt_i64_or_string")]
    pub speed_percent: Option<i64>,
    /// Large-file size threshold in bytes (defaults to `52428800` / 50 MiB if absent or `< 5242880`).
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub big_file_size: Option<u64>,
}

impl Endpoint for QuerySpeedupTickets {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/priviledge";
    type Response = QuerySpeedupTicketsResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "query")
            .push("type", PrivilegeType::DownloadSpeedup);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("vip_type", self.vip_type);
        Ok(form.into_form())
    }
}

/// Redeems a `priviledge_id` from [`QuerySpeedupTickets`] and returns
/// `speed_ret.{timestamp, duration, token}`.
///
/// Ref: `browserengine.dll @ 0x18092c8f0, 0x18092ca20`.
///
/// # Responses
///
/// - `0`: Success (`error_code` may be omitted on success) - returns `speed_ret`, `sub_code` (default `10001`), and optional `pay_after_use`.
/// - `!= 0`: `error_code`: ticket redemption rejected - `error_msg` describes the failure; `speed_ret`, `sub_code`, and `pay_after_use` are omitted.
///
/// # Example
/// ```ignore
/// let used = client.execute(&tickets::ConsumeSpeedupTicket {
///     privilege_type: PrivilegeType::DownloadSpeedup,
///     priviledge_id,
/// }).await?;
/// ```
///
/// # See also
/// - [`QuerySpeedupTickets`]
#[derive(Debug, Clone)]
pub struct ConsumeSpeedupTicket {
    /// Privilege type (`16` = download acceleration).
    pub privilege_type: PrivilegeType,
    /// Download acceleration ticket ID from `priviledge_list` in [`QuerySpeedupTickets`].
    pub priviledge_id: String,
}

/// Active download acceleration window returned by [`ConsumeSpeedupTicket`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedRet {
    /// Activation start Unix timestamp in seconds.
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub timestamp: u64,
    /// Active speedup window duration in seconds.
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub duration: u64,
    /// Signed speedup session token.
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub token: String,
}

/// Response returned by [`ConsumeSpeedupTicket`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConsumeSpeedupTicketResponse {
    /// Membership API status code (`0` = speedup activated).
    #[serde(
        default,
        alias = "errno",
        deserialize_with = "deserialize_i64_or_string"
    )]
    pub error_code: i64,
    /// Error message supplied when `error_code` is non-zero.
    #[serde(default)]
    pub error_msg: Option<String>,
    /// Sub-code returned on success (`error_code == 0`), defaulting to `10001` when omitted.
    #[serde(default, deserialize_with = "deserialize_opt_i64_or_string")]
    pub sub_code: Option<i64>,
    /// Post-paid / pay-after-use metadata returned on success (`error_code == 0`) when present.
    #[serde(default)]
    pub pay_after_use: Option<serde_json::Value>,
    /// Active acceleration window parameters (`timestamp`, `duration`, `token`), returned on success.
    #[serde(default)]
    pub speed_ret: Option<SpeedRet>,
}

impl Endpoint for ConsumeSpeedupTicket {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/priviledge";
    type Response = ConsumeSpeedupTicketResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "consume")
            .push("type", self.privilege_type)
            .push("priviledge_id", &self.priviledge_id);
        Ok(query.into_vec())
    }
}

/// Lists unused and active video playback privileges (`type=28`, `status=0,1`).
///
/// Uses `/rest/2.0/membership/privilege` (distinct from the `/priviledge` spelling used by
/// download speedup tickets).
///
/// Ref: `browserengine.dll @ 0x18092dd00`.
///
/// # Responses
///
/// - `0`: Success (`errno` or `error_code`).
///
/// # Example
/// ```ignore
/// let v = client.execute(&tickets::QueryVideoPrivileges).await?;
/// ```
///
/// # See also
/// - [`QueryVideoPrivilegeByMd5`]
#[derive(Debug, Clone, Default)]
pub struct QueryVideoPrivileges;

/// Response returned by [`QueryVideoPrivileges`] and [`QueryVideoPrivilegeByMd5`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoPrivilegeQueryResponse {
    /// Membership API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Privilege container object (`data`, containing `recodes[]` and `fsid`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Privilege record entries (`recodes[]`, Baidu server spelling).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub recodes: Vec<serde_json::Value>,
    /// Associated video `fs_id` when queried by file MD5.
    #[serde(default)]
    pub fsid: Option<u64>,
    /// Additional membership privilege fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl VideoPrivilegeQueryResponse {
    /// Return privilege records from top-level `recodes` (when non-empty) or `data.recodes`.
    pub fn effective_recodes(&self) -> &[serde_json::Value] {
        if !self.recodes.is_empty() {
            &self.recodes
        } else if let Some(arr) = self
            .data
            .as_ref()
            .and_then(|d| d.get("recodes"))
            .and_then(serde_json::Value::as_array)
        {
            arr
        } else {
            &[]
        }
    }
}

impl Endpoint for QueryVideoPrivileges {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/privilege";
    type Response = VideoPrivilegeQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "query")
            .push("type", PrivilegeType::VideoPlayback)
            .push("status", "0,1");
        Ok(query.into_vec())
    }
}

/// Checks whether a video file (by `fmd5`) already has an active `type=28` privilege.
///
/// Ref: `browserengine.dll @ 0x18092ee40`.
///
/// # Responses
///
/// - `0`: Success (`errno` or `error_code`).
///
/// # Example
/// ```ignore
/// let v = client.execute(&tickets::QueryVideoPrivilegeByMd5 { fmd5 }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct QueryVideoPrivilegeByMd5 {
    /// 32-char lowercase hex MD5 of video file.
    pub fmd5: HexMd5Lower,
}

impl Endpoint for QueryVideoPrivilegeByMd5 {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/privilege";
    type Response = VideoPrivilegeQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "querybyid")
            .push("type", PrivilegeType::VideoPlayback)
            .push("fmd5", &self.fmd5);
        Ok(query.into_vec())
    }
}

/// Queries remaining frequency-controlled speed trial count and duration for `vip_type`.
///
/// Ref: `browserengine.dll @ 0x1805d6240, 0x1809274e0`.
///
/// # Responses
///
/// - `0`: Success.
///
/// # Example
/// ```ignore
/// let cap = client.execute(&tickets::FreqCtrlGet { vip_type: VipType::Normal }).await?;
/// ```
///
/// # See also
/// - [`FreqCtrlConsume`]
#[derive(Debug, Clone)]
pub struct FreqCtrlGet {
    /// User membership tier ([`VipType`]).
    pub vip_type: VipType,
}

/// Response returned by [`FreqCtrlGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FreqCtrlGetResponse {
    /// Membership API status code (`0` = success).
    #[serde(default)]
    pub error_code: i64,
    /// Eligibility flag indicating whether a speed trial can be used (`could_experience`).
    #[serde(default)]
    pub could_experience: Option<serde_json::Value>,
    /// Remaining frequency-controlled trial count (`freq_cnt`).
    #[serde(default)]
    pub freq_cnt: Option<i64>,
    /// Trial duration in seconds (`duration`).
    #[serde(default)]
    pub duration: Option<u64>,
    /// Prompt/button UI configuration for speed trials (`button_infos`).
    #[serde(default)]
    pub button_infos: Option<serde_json::Value>,
}

impl Endpoint for FreqCtrlGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/speeds/freqctrl";
    type Response = FreqCtrlGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "get").push("vip_type", self.vip_type);
        Ok(query.into_vec())
    }
}

/// Consumes one frequency-controlled speed trial and returns `timestamp` + `token`.
///
/// Ref: `browserengine.dll @ 0x180929ec0, 0x180929fe0`.
///
/// # Responses
///
/// - `0`: Success.
///
/// # Example
/// ```ignore
/// let trial = client.execute(&tickets::FreqCtrlConsume).await?;
/// ```
///
/// # See also
/// - [`FreqCtrlGet`]
#[derive(Debug, Clone, Default)]
pub struct FreqCtrlConsume;

/// Response returned by [`FreqCtrlConsume`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FreqCtrlConsumeResponse {
    /// Membership API status code (`0` = success).
    #[serde(default)]
    pub error_code: i64,
    /// Trial activation Unix timestamp in seconds.
    #[serde(default)]
    pub timestamp: Option<u64>,
    /// Signed speed-trial token.
    #[serde(default)]
    pub token: Option<String>,
}

impl Endpoint for FreqCtrlConsume {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/speeds/freqctrl";
    type Response = FreqCtrlConsumeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "consume");
        Ok(query.into_vec())
    }
}

/// Returns active VIP/SVIP `product_infos[]`, `level_info`, and server `currenttime`.
///
/// Ref: `browserengine.dll @ 0x181843fa8`.
///
/// # Responses
///
/// - `0`: Success (`error_code`).
///
/// # Example
/// ```ignore
/// let mem = client.execute(&tickets::MembershipUserQuery).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct MembershipUserQuery;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MembershipProductInfo {
    /// Subscription SKU name (e.g. `"contentvip_nd"`, `"svip2_nd"`, `"vip_nd"`).
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub product_name: String,
    /// Optional numeric/string product SKU ID (`product_id`).
    #[serde(default, deserialize_with = "deserialize_opt_string_or_number")]
    pub product_id: Option<String>,
    /// Product cluster category (e.g. `"vip"`, `"contentvip"`).
    #[serde(default)]
    pub cluster: Option<String>,
    /// Detailed product sub-cluster (e.g. `"svip"` for Super VIP).
    #[serde(default)]
    pub detail_cluster: Option<String>,
    /// Subscription start Unix timestamp in seconds (`start_time`).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub start_time: u64,
    /// Subscription expiration Unix timestamp in seconds (`end_time`).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub end_time: u64,
    /// Subscription state (`0` = active).
    #[serde(default, deserialize_with = "deserialize_i32_or_string_or_null")]
    pub status: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipUserQueryResponse {
    /// Membership API status code (`0` = success).
    #[serde(
        default,
        alias = "errno",
        deserialize_with = "deserialize_i64_or_string"
    )]
    pub error_code: i64,
    /// Optional membership error message when `error_code != 0` (`error_msg`).
    #[serde(default, alias = "errmsg")]
    pub error_msg: Option<String>,
    /// Server current Unix timestamp in seconds (`currenttime`, compared against `end_time`).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub currenttime: u64,
    /// Active and historical VIP/SVIP product entitlements (`product_infos[]`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub product_infos: Vec<MembershipProductInfo>,
    /// VIP growth level metadata (`level_info.current_level` supplies `vip_level`).
    #[serde(default)]
    pub level_info: Option<serde_json::Value>,
    /// Optional membership expiration reminder payload.
    #[serde(default)]
    pub reminder: Option<serde_json::Value>,
    /// Additional membership response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl MembershipUserQueryResponse {
    /// Return the server `error_msg` if non-empty, otherwise `"membership query failed"`.
    pub fn error_message(&self) -> &str {
        self.error_msg
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("membership query failed")
    }

    /// Compute `(vip, vip_level)` matching `core.asar @ 2217878` (`cluster == "vip"`,
    /// `product_name != "vip0"`, `start_time <= currenttime <= end_time`, `detail_cluster == "svip"`),
    /// falling back to `status == 0 && end_time >= currenttime && product_name.starts_with("svip"/"vip")`
    /// when `cluster` is absent.
    pub fn resolve_vip_tier(&self) -> (VipType, u32) {
        let now = self.currenttime;
        let mut vip = VipType::Normal;
        for info in &self.product_infos {
            if let Some(cluster) = info.cluster.as_deref() {
                let active = cluster == "vip"
                    && info.product_name != "vip0"
                    && now >= info.start_time
                    && now <= info.end_time;
                if active {
                    if info.detail_cluster.as_deref() == Some("svip") {
                        vip = VipType::Svip;
                    } else if vip != VipType::Svip {
                        vip = VipType::Vip;
                    }
                }
            } else if info.status == 0 && info.end_time >= now {
                if info.product_name.starts_with("svip") {
                    vip = VipType::Svip;
                } else if info.product_name.starts_with("vip") && vip != VipType::Svip {
                    vip = VipType::Vip;
                }
            }
        }
        let vip_level = self
            .level_info
            .as_ref()
            .and_then(|v| v.get("current_level"))
            .and_then(|v| match v {
                serde_json::Value::Number(n) => n.as_u64(),
                serde_json::Value::String(s) => s.trim().parse::<u64>().ok(),
                _ => None,
            })
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0);
        (vip, vip_level)
    }
}

impl Endpoint for MembershipUserQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/user";
    type Response = MembershipUserQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "query")
            .push("business_channel", "netdisk")
            .push("need_privilege", 1);
        Ok(query.into_vec())
    }
}

/// Polls for membership upgrades or newly granted download/unzip coupons.
///
/// `data.change_list[]` reports event names including:
/// - `user_vip_status` - VIP membership tier changed
/// - `privilegecard_idle_download` - idle-time download privilege card changed
/// - `user_volume` - storage quota changed
/// - `download_pri` - download speedup privilege changed
/// - `file_transtorage_coupon` - transfer/storage coupon granted
/// - `unzip_coupon` - online-unzip coupon granted
///
/// Ref: `browserengine.dll @ 0x180969680, 0x1809697a0`.
///
/// # Responses
///
/// - `0`: Success.
///
/// # Example
/// ```ignore
/// let delta = client.execute(&tickets::MembershipStatusChangeQuery { vip: VipType::Normal }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct MembershipStatusChangeQuery {
    /// Current cached VIP tier.
    pub vip: VipType,
}

/// Response returned by [`MembershipStatusChangeQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipStatusChangeResponse {
    /// Membership API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Status-change payload container (`data`) containing `change_list[]`.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Array of change-event names (`user_vip_status`, `privilegecard_idle_download`, `user_volume`, `download_pri`, `file_transtorage_coupon`, `unzip_coupon`).
    #[serde(default)]
    pub change_list: Vec<serde_json::Value>,
    /// Updated user VIP status tier (`user_vip_status`).
    #[serde(default)]
    pub user_vip_status: Option<serde_json::Value>,
    /// Updated download speedup privilege state (`download_pri`).
    #[serde(default)]
    pub download_pri: Option<serde_json::Value>,
    /// Newly granted online-unzip coupon metadata (`unzip_coupon`).
    #[serde(default)]
    pub unzip_coupon: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipStatusChangeQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/status";
    type Response = MembershipStatusChangeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "changequery").push("vip", self.vip);
        Ok(query.into_vec())
    }
}

/// Checks video playback speed-boost allowance for a file MD5.
///
/// Ref: `browserengine.dll @ 0x1805e8840`.
///
/// # Responses
///
/// - `0`: Success (`errno` or `error_code`).
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::GetVideoOverspeed { fmd5 }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct GetVideoOverspeed {
    /// Video content MD5.
    pub fmd5: HexMd5Lower,
}

/// Response returned by [`GetVideoOverspeed`] and [`ReportVideoOverspeed`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoOverspeedResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Whether video overspeed playback is permitted (`0` or `1`).
    #[serde(default)]
    pub isplay: Option<serde_json::Value>,
    /// Remaining overspeed allowance count (`overcount`).
    #[serde(default)]
    pub overcount: Option<u64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for GetVideoOverspeed {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/account/getvideooverspeed";
    type Response = VideoOverspeedResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("fmd5", &self.fmd5)
            .push("sourcetype", 0)
            .push("ehps", 0);
        Ok(query.into_vec())
    }
}

/// Reports video playback overspeed usage for a file MD5 (with optional `fsid` and `path`).
///
/// Ref: `browserengine.dll @ 0x1805e0e80`.
///
/// # Responses
///
/// - `0`: Success (`errno` or `error_code`).
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::ReportVideoOverspeed {
///     fmd5,
///     fsid: Some(id),
///     path: Some(path),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct ReportVideoOverspeed {
    /// Video content MD5.
    pub fmd5: HexMd5Lower,
    /// Optional 64-bit file ID.
    pub fsid: Option<u64>,
    /// Optional remote file path.
    pub path: Option<RemotePath>,
}

impl Endpoint for ReportVideoOverspeed {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/account/reportvideooverspeed";
    type Response = VideoOverspeedResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Personal)
            .push("fmd5", &self.fmd5)
            .push("sourcetype", 0)
            .push("ehps", 0)
            .push_opt("fsid", self.fsid)
            .push_opt("path", self.path.as_ref());
        Ok(query.into_vec())
    }
}

/// Lists enterprise ticket packages (`tkappid=10000`) for organization `cid`.
///
/// Ref: `browserengine.dll @ 0x180966b50, 0x180966d70`.
///
/// # Responses
///
/// - `0`: Success (`errno` or `error_code`).
///
/// # Example
/// ```ignore
/// let pkgs = client.execute(&tickets::EnterpriseTicketList {
///     cid: "10001".into(),
///     package_type_list: None,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EnterpriseTicketList {
    /// Enterprise organization ID.
    pub cid: String,
    /// Optional bracketed package type filter (e.g. `[1,2]`).
    pub package_type_list: Option<Vec<u32>>,
}

/// Response returned by [`EnterpriseTicketList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseTicketListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Enterprise ticket list payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Available enterprise ticket/speedup packages (`package_list`).
    #[serde(default)]
    pub package_list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseTicketList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/ticket/api/list";
    type Response = EnterpriseTicketListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("tkappid", AppId::Ticket);
        if let Some(types) = &self.package_type_list {
            let joined = types
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",");
            form.push("package_type_list", format!("[{joined}]"));
        }
        Ok(form.into_form())
    }
}

/// Creates a third-party video ticket signed with
/// `SHA1(thirdticket_secret_key + timestamp + thirdticket_ak)`.
///
/// Uses [`compute_third_ticket_sign`] to compute the query `sign` parameter. Sends a JSON body
/// with `Content-Type: application/json`.
///
/// Ref: `browserengine.dll @ 0x180f21010, 0x180f21530, 0x180f21760`.
///
/// # Responses
///
/// - `0`: Success (`errno` or `error_code`).
///
/// # Example
/// ```ignore
/// let resp = client.execute(&tickets::ThirdTicketCreate {
///     thirdticket_ak,
///     thirdticket_secret_key,
///     timestamp,
///     json_body,
/// }).await?;
/// ```
///
/// # See also
/// - [`compute_third_ticket_sign`]
#[derive(Debug, Clone)]
pub struct ThirdTicketCreate {
    pub thirdticket_ak: String,
    pub thirdticket_secret_key: String,
    /// Unix timestamp in seconds mixed into `third_ticket_sign`.
    pub timestamp: u64,
    /// JSON request body payload.
    pub json_body: serde_json::Value,
}

/// Response returned by [`ThirdTicketCreate`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ThirdTicketCreateResponse {
    /// API status code (`0` = ticket created).
    #[serde(default)]
    pub errno: i64,
    /// Alternative PCS/mirror error code field (`error_code`).
    #[serde(default)]
    pub error_code: Option<i64>,
    /// Created third-party video ticket payload (`data` / ticket details).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ThirdTicketCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/mirror/ticket/thirdcreate";
    type Response = ThirdTicketCreateResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let sign = compute_third_ticket_sign(
            &self.thirdticket_ak,
            self.timestamp,
            &self.thirdticket_secret_key,
        );
        let mut query = Params::new();
        query
            .push("scene", "pcvideo")
            .push("timestamp", self.timestamp)
            .push("sign", sign);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(self.json_body.clone()))
    }
}

/// Queries active Enterprise Netdisk subscription combo metadata (`combo_type`).
///
/// Ref: `browserengine.dll @ 0x180965e10`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `data.combo_type`.
#[derive(Debug, Clone)]
pub struct EnterpriseTicketComboInfo {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Response returned by [`EnterpriseTicketComboInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseTicketComboInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Enterprise ticket combo package details (`data`) containing `combo_type`.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Combo classification code (`data.combo_type`).
    #[serde(default)]
    pub combo_type: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseTicketComboInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/ticket/api/getcomboinfo";
    type Response = EnterpriseTicketComboInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push("tkappid", AppId::Ticket);
        Ok(query.into_vec())
    }
}

/// Queries membership product A/B experiment configuration.
///
/// Ref: `browserengine.dll @ 0x180967e40`.
///
/// # Responses
///
/// - `0`: Success (`error_code == 0`) - returns `data`.
#[derive(Debug, Clone, Default)]
pub struct MembershipProductAbConfig {
    /// Optional enterprise organization ID.
    pub cid: Option<String>,
    /// Optional enterprise package flag (`1`).
    pub tob_pkg: Option<u8>,
    /// Optional scene/product SKU ID.
    pub sid: Option<u32>,
    /// Optional membership tier override.
    pub vip: Option<VipType>,
}

/// Response returned by [`MembershipProductAbConfig`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipProductAbConfigResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Product A/B test or guide configuration payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipProductAbConfig {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/product";
    type Response = MembershipProductAbConfigResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "abconfig")
            .push_opt("cid", self.cid.as_deref())
            .push_opt("tob_pkg", self.tob_pkg)
            .push_opt("sid", self.sid)
            .push_opt("vip", self.vip);
        Ok(query.into_vec())
    }
}

/// Fetches membership upgrade/strategy guidance configuration
/// (`/rest/2.0/membership/product?method=guideconfig`).
///
/// Supports both `method=guideconfig` and `method=strategyguideconfig` (with optional
/// `guide_mode=1` and JSON `data` context such as download speed, file size, and country code).
/// `core.asar` also invokes `method=guideconfig` via `POST` (form-urlencoded `data=<json>` with
/// query `sid`, `cid`, `version=0`, `vip=0`, `web=1` in `mod 112465`, or form `{method, sid: 54}`
/// in `3840.js` / `8461.js`).
///
/// Ref: `browserengine.dll @ 0x1805d2da0, 0x180928fc0, 0x180928f90, 0x180929390`.
///
/// # Responses
///
/// - `0`: Success - returns the guidance configuration payload.
/// - `100`: Transient server error - retry later.
/// - `43102`: Transient server error - retry later.
///
/// # Example
/// ```ignore
/// let cfg = client.execute(&tickets::MembershipProductGuideConfig {
///     sid: 1,
///     strategy: false,
///     data: None,
///     guide_mode: Some(1),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct MembershipProductGuideConfig {
    /// Guidance scene ID (`sid`).
    pub sid: u32,
    /// `true` sends `method=strategyguideconfig`; `false` sends `method=guideconfig`.
    pub strategy: bool,
    /// Optional JSON-serialized guidance context (`data`).
    pub data: Option<String>,
    /// Optional guide presentation mode (`guide_mode=1`).
    pub guide_mode: Option<u8>,
}

/// Response returned by [`MembershipProductGuideConfig`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipProductGuideConfigResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Returned guidance configuration payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional guidance config metadata (such as `config.priviledge_info.priviledge_list.{not_consume_priviledge_list, consume_priviledge_list}`, `config.button_list`, and `config.tray_sub_tip`).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipProductGuideConfig {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/product";
    type Response = MembershipProductGuideConfigResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push(
                "method",
                if self.strategy {
                    "strategyguideconfig"
                } else {
                    "guideconfig"
                },
            )
            .push("sid", self.sid)
            .push_opt("data", self.data.as_deref())
            .push_opt("guide_mode", self.guide_mode);
        Ok(query.into_vec())
    }
}

/// Queries detailed membership user info (`/rest/2.0/membership/user/info?method=query`).
///
/// Ref: `browserengine.dll @ 0x180adfdf0`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `user_info` (including `isAutoRenew`), `vip_type`, and `level_info`.
///
/// # Example
/// ```ignore
/// let info = client.execute(&tickets::MembershipUserInfoQuery {}).await?;
/// ```
///
/// # See also
/// - [`MembershipUserQuery`]
#[derive(Debug, Clone, Default)]
pub struct MembershipUserInfoQuery {}

/// Response returned by [`MembershipUserInfoQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipUserInfoQueryResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Nested membership user profile (`user_info`).
    #[serde(default)]
    pub user_info: Option<serde_json::Value>,
    /// Numeric membership tier (`vip_type`).
    #[serde(default)]
    pub vip_type: Option<i64>,
    /// VIP growth level object (`level_info`).
    #[serde(default)]
    pub level_info: Option<serde_json::Value>,
    /// Additional membership info fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipUserInfoQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/user/info";
    type Response = MembershipUserInfoQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "query")
            .push("business_channel", "netdisk")
            .push("need_privilege", 1);
        Ok(query.into_vec())
    }
}

/// Queries account-level privilege counts and expiration metadata (`/api/account/getprivilege`).
///
/// Observed callers pass `sourcetype=2` (`core.asar:renderer.js` `mod 685027.BzS`) and
/// `sourcetype=19` (`core.asar:renderer.js` `mod 922257.H9`, save-ticket dialog in `1468.js`).
///
/// Ref: `core.asar:renderer.js (mod 685027.BzS, mod 922257.H9), 1468.js; video_player.asar`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `data.overcount` and `data.privilege_data.object_endtime`.
///
/// # Example
/// ```ignore
/// let priv_info = client.execute(&tickets::AccountGetPrivilege { sourcetype: 19 }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct AccountGetPrivilege {
    /// Privilege source type identifier (e.g. `2` or `19`).
    pub sourcetype: u32,
}

/// Response returned by [`AccountGetPrivilege`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountGetPrivilegeResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Privilege payload containing `overcount` and `privilege_data` (including `object_endtime`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for AccountGetPrivilege {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/account/getprivilege";
    type Response = AccountGetPrivilegeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("sourcetype", self.sourcetype);
        Ok(query.into_vec())
    }
}

/// Checks whether download speed throttling applies to an enterprise organization.
///
/// Ref: `core.asar:renderer.js (mod 606940.XH, mod 827167.D0), 8461.js`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `data.verifyDownloadSpeed` (`0` = unlimited, `1` = limited).
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::EnterpriseVerifyDownloadSpeed {
///     cid: "10001".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EnterpriseVerifyDownloadSpeed {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Response returned by [`EnterpriseVerifyDownloadSpeed`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseVerifyDownloadSpeedResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Verification payload containing `verifyDownloadSpeed` (`0` = not limited, `1` = show speed guide).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseVerifyDownloadSpeed {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/enterprise/organization/verifydownloadspeed";
    type Response = EnterpriseVerifyDownloadSpeedResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Queries enterprise-proxied membership state (`/mid_enterprise_v2/rest/2.0/membership/user`).
///
/// Observed callers pass `method="query"` (`core.asar:9899.js` `getMemberInfo`).
///
/// Ref: `core.asar:renderer.js (mod 926982.vO, mod 364042.YM), 9899.js`.
///
/// # Responses
///
/// - `0`: Success (`error_code == 0` / `errno == 0`) - returns `currenttime` and `reminder.{svip, vip, normal}`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::EnterpriseMembershipUserQuery {
///     method: "query".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`EnterpriseMembershipUserInfoQuery`]
#[derive(Debug, Clone)]
pub struct EnterpriseMembershipUserQuery {
    /// Membership user action name (e.g. `"query"`).
    pub method: String,
}

/// Response returned by [`EnterpriseMembershipUserQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseMembershipUserQueryResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Server current Unix timestamp in seconds (`currenttime`).
    #[serde(default)]
    pub currenttime: Option<u64>,
    /// Membership reminder metadata containing `svip`, `vip`, and `normal` entries.
    #[serde(default)]
    pub reminder: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseMembershipUserQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/rest/2.0/membership/user";
    type Response = EnterpriseMembershipUserQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", &self.method);
        Ok(query.into_vec())
    }
}

/// Queries enterprise-proxied detailed membership user info
/// (`/mid_enterprise_v2/rest/2.0/membership/user/info?method=query`).
///
/// Ref: `core.asar:renderer.js (mod 926982.am, mod 364042.M0), 9899.js`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `user_info` (including `isAutoRenew`).
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::EnterpriseMembershipUserInfoQuery).await?;
/// ```
///
/// # See also
/// - [`EnterpriseMembershipUserQuery`]
#[derive(Debug, Clone, Default)]
pub struct EnterpriseMembershipUserInfoQuery;

/// Response returned by [`EnterpriseMembershipUserInfoQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseMembershipUserInfoQueryResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Nested membership user profile (`user_info`, including `isAutoRenew`).
    #[serde(default)]
    pub user_info: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseMembershipUserInfoQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/rest/2.0/membership/user/info";
    type Response = EnterpriseMembershipUserInfoQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "query")
            .push("business_channel", "netdisk")
            .push("need_privilege", 1);
        Ok(query.into_vec())
    }
}

/// Queries third-party enterprise trial combo eligibility
/// (`/mid_enterprise_v2/ticket/api/gettrythirdcomboinfo`).
///
/// Ref: `core.asar:renderer.js (mod 917491.re, mod 910177)`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `data`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::EnterpriseTryThirdComboInfo { try_type: 1 }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct EnterpriseTryThirdComboInfo {
    /// Third-party trial combo category (`tryType`, e.g. `1` = `DIGITALHUMAN`).
    pub try_type: u32,
}

/// Response returned by [`EnterpriseTryThirdComboInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseTryThirdComboInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Trial combo eligibility payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseTryThirdComboInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/ticket/api/gettrythirdcomboinfo";
    type Response = EnterpriseTryThirdComboInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("tkappid", AppId::Ticket)
            .push("tryType", self.try_type);
        Ok(query.into_vec())
    }
}

/// Activates an enterprise trial combo package (`/mid_enterprise_v2/ticket/api/trycombo`).
///
/// Two callers exist in `core.asar`:
/// - `mod 364042.Jc` sends form body `{ tkappid: 10000, bdstoken }`.
/// - `mod 111835.bR` sends form body `{ app_id: 24029990, tkappid: 10000, cid }`.
///
/// Ref: `core.asar:renderer.js (mod 926982.Ko, mod 926982.as, mod 364042.Jc), 2739.js/3393.js/6134.js (mod 111835.bR), 9899.js`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - trial combo granted.
/// - `!= 0`: Failure - `show_msg` describes the error when present.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::EnterpriseTicketTryCombo {
///     app_id: Some(AppId::Enterprise),
///     cid: Some("10001".into()),
///     bdstoken: None,
/// }).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct EnterpriseTicketTryCombo {
    /// Optional enterprise application ID (`app_id`, typically [`AppId::Enterprise`]).
    pub app_id: Option<AppId>,
    /// Optional enterprise organization ID (`cid`).
    pub cid: Option<String>,
    /// Optional anti-CSRF token (`bdstoken`).
    pub bdstoken: Option<String>,
}

/// Response returned by [`EnterpriseTicketTryCombo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseTicketTryComboResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// User-facing status or error message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Optional trial activation payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseTicketTryCombo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/ticket/api/trycombo";
    type Response = EnterpriseTicketTryComboResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("tkappid", AppId::Ticket)
            .push_opt("app_id", self.app_id)
            .push_opt("cid", self.cid.as_deref())
            .push_opt("bdstoken", self.bdstoken.as_deref());
        Ok(form.into_form())
    }
}

/// Lists shared-space (MUCW) ticket packages for a `sharedSpaceId`
/// (`/mid_mucw/ticket/api/mucwlist`).
///
/// Ref: `core.asar:renderer.js (mod 471054.AM), 1468.js/1653.js/1746.js/316.js/5412.js/7345.js (mod 574429.G4)`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `data`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MucwTicketList {
///     shared_space_id: 12345,
///     package_type_list: vec![57],
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct MucwTicketList {
    /// Shared-space identifier (`sharedSpaceId`).
    pub shared_space_id: u64,
    /// Package type IDs serialized as a JSON array query parameter (`package_type_list`).
    pub package_type_list: Vec<u32>,
}

/// Response returned by [`MucwTicketList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MucwTicketListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Shared-space ticket list payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MucwTicketList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/ticket/api/mucwlist";
    type Response = MucwTicketListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let joined = self
            .package_type_list
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let mut query = Params::new();
        query
            .push("tkappid", AppId::Ticket)
            .push("sharedSpaceId", self.shared_space_id)
            .push("package_type_list", format!("[{joined}]"));
        Ok(query.into_vec())
    }
}

/// Polls Du Xiaoman QR payment status (`/rest/2.0/membership/dxmqr/epic/query/pay`).
///
/// The caller forwards the opaque `purchase.dxmQuery` query-parameter map returned when
/// initiating a membership purchase (including `orderId`).
///
/// Ref: `core.asar:renderer.js (payment/request queryQrcodeOrder)`.
///
/// # Responses
///
/// - `PayStatus == 1`: QR code scanned by user, awaiting confirmation.
/// - `PayStatus == 2`: Payment succeeded; follow up with [`MembershipOrderQuery`].
///
/// # Example
/// ```ignore
/// let mut params = BTreeMap::new();
/// params.insert("orderId".into(), "order123".into());
/// let res = client.execute(&tickets::MembershipDxmqrQueryPay { params }).await?;
/// ```
///
/// # See also
/// - [`MembershipOrderQuery`]
/// - [`MembershipDxmqrGet`]
#[derive(Debug, Clone, Default)]
pub struct MembershipDxmqrQueryPay {
    /// Opaque `purchase.dxmQuery` query parameters (e.g. `orderId`).
    pub params: BTreeMap<String, String>,
}

/// Response returned by [`MembershipDxmqrQueryPay`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipDxmqrQueryPayResponse {
    /// API status code when present (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Du Xiaoman payment status (`PayStatus`: `1` = user scanning, `2` = paid).
    #[serde(rename = "PayStatus", default)]
    pub pay_status: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipDxmqrQueryPay {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/dxmqr/epic/query/pay";
    type Response = MembershipDxmqrQueryPayResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.extend_map(&self.params);
        Ok(query.into_vec())
    }
}

/// Fetches membership upgrade guide rules (`/rest/2.0/membership/guide`).
///
/// Sends form-urlencoded body parameters observed in `core.asar:renderer.js` (`Fr`:
/// `method="getsignupgrade"`, `business_channel="netdisk"`, `rule_type="1"`, `source="hover"`).
/// Note: `core.asar:renderer.js` (`mod 644430`) also exposes a `GET` helper appending
/// `country_code` when `method == "get"`.
///
/// Ref: `core.asar:renderer.js (mod 685027.l46, mod 581243, mod 644430); video_player.asar`.
///
/// # Responses
///
/// - `0`: Success (`error_code == 0` / `errno == 0`).
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MembershipGuide {
///     method: "getsignupgrade".into(),
///     business_channel: Some("netdisk".into()),
///     rule_type: Some("1".into()),
///     source: Some("hover".into()),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct MembershipGuide {
    /// Guide method name (e.g. `"getsignupgrade"`).
    pub method: String,
    /// Optional business channel (e.g. `"netdisk"`).
    pub business_channel: Option<String>,
    /// Optional rule type flag (e.g. `"1"`).
    pub rule_type: Option<String>,
    /// Optional UI trigger source (e.g. `"hover"`).
    pub source: Option<String>,
}

/// Response returned by [`MembershipGuide`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipGuideResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Guide rule payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipGuide {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/guide";
    type Response = MembershipGuideResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("method", &self.method)
            .push_opt("business_channel", self.business_channel.as_deref())
            .push_opt("rule_type", self.rule_type.as_deref())
            .push_opt("source", self.source.as_deref());
        Ok(form.into_form())
    }
}

/// Fetches VIP growth-level benefit configuration (`/rest/2.0/membership/level?method=config`).
///
/// Ref: `core.asar:renderer.js (mod 685027.NPE, mod 248535.y8), 3219.js; video_player.asar`.
///
/// # Responses
///
/// - `0`: Success (`error_code == 0`) - returns `data.level_infos`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MembershipLevelConfig { config_type: 1 }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct MembershipLevelConfig {
    /// Level configuration variant (`config_type`, e.g. `1`).
    pub config_type: u32,
}

/// Response returned by [`MembershipLevelConfig`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipLevelConfigResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Level configuration payload containing `level_infos`.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipLevelConfig {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/level";
    type Response = MembershipLevelConfigResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "config")
            .push("config_type", self.config_type);
        Ok(query.into_vec())
    }
}

/// Checks whether the user has an overdue pay-after-use membership balance
/// (`/rest/2.0/membership/notify?method=overduecheck`).
///
/// Ref: `core.asar:renderer.js (mod 685027.FTq), 7522.js; video_player.asar`.
///
/// # Responses
///
/// - `0`: Success (`error_code == 0`) - non-empty `notify` object indicates an overdue notice.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MembershipNotifyOverdueCheck).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct MembershipNotifyOverdueCheck;

/// Response returned by [`MembershipNotifyOverdueCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipNotifyOverdueCheckResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Overdue notification payload (`notify`; non-empty when overdue).
    #[serde(default)]
    pub notify: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipNotifyOverdueCheck {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/notify";
    type Response = MembershipNotifyOverdueCheckResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "overduecheck");
        Ok(query.into_vec())
    }
}

/// Polls membership order status by `business_no` (`/rest/2.0/membership/order?method=query`).
///
/// Ref: `core.asar:renderer.js (mod 685027.k2F, payment/request queryPanOrder); video_player.asar`.
///
/// # Responses
///
/// - `pay_status == 1`: Order paid and completed.
/// - `pay_status` in `{4, 8, 32}`: Payment error.
/// - `pay_status == 16`: Payment timed out.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MembershipOrderQuery {
///     business_no: "1234567890".into(),
///     country_code: None,
///     only_value: None,
/// }).await?;
/// ```
///
/// # See also
/// - [`MembershipDxmqrQueryPay`]
#[derive(Debug, Clone)]
pub struct MembershipOrderQuery {
    /// Client-generated order identifier (`business_no`).
    pub business_no: String,
    /// Optional country code (`country_code`).
    pub country_code: Option<String>,
    /// Optional flag returning only the scalar value (`only_value=1`).
    pub only_value: Option<u8>,
}

/// Response returned by [`MembershipOrderQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipOrderQueryResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Order payment status (`1` = success, `4`/`8`/`32` = error, `16` = timeout).
    #[serde(default)]
    pub pay_status: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipOrderQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/order";
    type Response = MembershipOrderQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "query")
            .push("business_no", &self.business_no)
            .push_opt("country_code", self.country_code.as_deref())
            .push_opt("only_value", self.only_value);
        Ok(query.into_vec())
    }
}

/// Queries available membership or enterprise SKU products
/// (`/rest/2.0/membership/product?method=get`).
///
/// Observed `GET` callers:
/// - `core.asar:renderer.js` (`qr`): `method=get&cid=<cid>&tob_pkg=1` (checks `product_infos[].{cluster, can_upgrade}`).
/// - `app.asar:node_modules/@baidu/netdisk-ai-draft/dist/aidraft.js`: `method=get&source_from=netdisk_cash&auto_get_reward=1&product_id=...`.
/// - `core.asar:renderer.js` (`s7`) also sends `POST` with `cluster="tob_certification"` and `cid`.
///
/// Ref: `core.asar:renderer.js (qr, s7), 9899.js; app.asar:node_modules/@baidu/netdisk-ai-draft/dist/aidraft.js`.
///
/// # Responses
///
/// - `0`: Success (`error_code == 0`) - returns `product_infos[]` and optional `data`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MembershipProductGet {
///     cid: Some("10001".into()),
///     tob_pkg: Some(1),
///     ..Default::default()
/// }).await?;
/// ```
///
/// # See also
/// - [`MembershipProductGuideConfig`]
/// - [`MembershipProductAbConfig`]
#[derive(Debug, Clone, Default)]
pub struct MembershipProductGet {
    /// Optional enterprise organization ID (`cid`).
    pub cid: Option<String>,
    /// Optional enterprise package flag (`tob_pkg=1`).
    pub tob_pkg: Option<u8>,
    /// Optional source context identifier (`source_from`, e.g. `"netdisk_cash"`).
    pub source_from: Option<String>,
    /// Optional reward auto-claim flag (`auto_get_reward=1`).
    pub auto_get_reward: Option<u8>,
    /// Optional comma-separated product SKU IDs (`product_id`).
    pub product_id: Option<String>,
    /// Optional scene identifier (`sid`).
    pub sid: Option<u32>,
}

/// Response returned by [`MembershipProductGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipProductGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Available product SKU entries (may include `cluster` and `can_upgrade`).
    #[serde(default)]
    pub product_infos: Vec<serde_json::Value>,
    /// Optional product payload container (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipProductGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/product";
    type Response = MembershipProductGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "get")
            .push_opt("cid", self.cid.as_deref())
            .push_opt("tob_pkg", self.tob_pkg)
            .push_opt("source_from", self.source_from.as_deref())
            .push_opt("auto_get_reward", self.auto_get_reward)
            .push_opt("product_id", self.product_id.as_deref())
            .push_opt("sid", self.sid);
        Ok(query.into_vec())
    }
}

/// Fetches proxied membership guidance content (`/rest/2.0/membership/proxy/guide`).
///
/// Observed `GET` callers pass `method="purchaseguide"&scene="offline_download"`
/// (`core.asar:2484.js`), `method="get"&scene="video_voucher"` (`core.asar:renderer.js`), and
/// `country_code` (`core.asar:renderer.js` `mod 685027.Ejv`). `core.asar:renderer.js` (`Rr`) also
/// sends a `POST` form body with `method="get"`, `business="netdisk"`, `service="guide"`,
/// `scene="expire_notice"`, `only_value=1`, `flow_guidev3=1`.
///
/// Ref: `core.asar:2484.js, renderer.js (mod 685027.qc4, mod 685027.Ejv); video_player.asar`.
///
/// # Responses
///
/// - `0`: Success (`error_code == 0`) - returns `data`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MembershipProxyGuide {
///     method: "get".into(),
///     scene: Some("video_voucher".into()),
///     ..Default::default()
/// }).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct MembershipProxyGuide {
    /// Proxy guide method name (e.g. `"get"`, `"purchaseguide"`).
    pub method: String,
    /// Optional guidance scene key (e.g. `"offline_download"`, `"video_voucher"`, `"expire_notice"`).
    pub scene: Option<String>,
    /// Optional business identifier (e.g. `"netdisk"`).
    pub business: Option<String>,
    /// Optional service identifier (e.g. `"guide"`).
    pub service: Option<String>,
    /// Optional scalar-only response flag (`only_value=1`).
    pub only_value: Option<u8>,
    /// Optional v3 flow-guide flag (`flow_guidev3=1`).
    pub flow_guidev3: Option<u8>,
    /// Optional country code (`country_code`).
    pub country_code: Option<String>,
}

/// Response returned by [`MembershipProxyGuide`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipProxyGuideResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Guidance payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipProxyGuide {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/proxy/guide";
    type Response = MembershipProxyGuideResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", &self.method)
            .push_opt("scene", self.scene.as_deref())
            .push_opt("business", self.business.as_deref())
            .push_opt("service", self.service.as_deref())
            .push_opt("only_value", self.only_value)
            .push_opt("flow_guidev3", self.flow_guidev3)
            .push_opt("country_code", self.country_code.as_deref());
        Ok(query.into_vec())
    }
}

/// Lists pay-after-use membership proxy privileges
/// (`/rest/2.0/membership/proxy/privilege?method=list`).
///
/// Ref: `core.asar:renderer.js (mod 685027.oFu), 7522.js; video_player.asar`.
///
/// # Responses
///
/// - `0`: Success (`error_code == 0`) - returns `data.{svip_tag, paylater_title, paylater_subtitle}`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MembershipProxyPrivilegeList).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct MembershipProxyPrivilegeList;

/// Response returned by [`MembershipProxyPrivilegeList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipProxyPrivilegeListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Pay-after-use privilege details (`svip_tag`, `paylater_title`, `paylater_subtitle`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipProxyPrivilegeList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/proxy/privilege";
    type Response = MembershipProxyPrivilegeListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "list");
        Ok(query.into_vec())
    }
}

/// Queries remaining free/trial counts for one or more membership privilege IDs
/// (`/rest/2.0/membership/user?method=privilegequery`).
///
/// Verified in `BaiduNetdiskImageViewer.exe` (`HttpRequest::get` with `privilege_id`,
/// `need_trial_info=1`) and `core.asar` (`offline_download` in `2484.js`,
/// `aiPointPrivilegeSum` in `renderer.js`).
///
/// Ref: `BaiduNetdiskImageViewer.exe @ 0x1401305a0, 0x14012f9f0, 0x1401e7770, 0x1401e70f0; core.asar:2484.js, renderer.js`.
///
/// # Responses
///
/// - `0`: Success (`error_code == 0`) - returns `privilege_list[]` with `privilege_id` and `free_count`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MembershipPrivilegeQuery {
///     privilege_id: "offline_download".into(),
///     business_channel: Some("netdisk".into()),
///     need_trial_info: Some(1),
/// }).await?;
/// ```
///
/// # See also
/// - [`MembershipPrivilegeUse`]
#[derive(Debug, Clone)]
pub struct MembershipPrivilegeQuery {
    /// Comma-separated privilege IDs (e.g. `"offline_download"`, `"aiPointPrivilegeSum"`).
    pub privilege_id: String,
    /// Optional business channel (e.g. `"netdisk"`).
    pub business_channel: Option<String>,
    /// Optional flag requesting trial allowance metadata (`need_trial_info=1`).
    pub need_trial_info: Option<u8>,
}

/// Response returned by [`MembershipPrivilegeQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipPrivilegeQueryResponse {
    /// Membership API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Privilege allowance entries containing `privilege_id` and `free_count`.
    #[serde(default)]
    pub privilege_list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipPrivilegeQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/user";
    type Response = MembershipPrivilegeQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "privilegequery")
            .push("privilege_id", &self.privilege_id)
            .push_opt("business_channel", self.business_channel.as_deref())
            .push_opt("need_trial_info", self.need_trial_info);
        Ok(query.into_vec())
    }
}

/// Consumes a membership privilege quota (`/rest/2.0/membership/user?method=privilegeuse`).
///
/// Verified in `BaiduNetdiskImageViewer.exe` (`HttpRequest::post` with form-urlencoded fields
/// `privilege_id`, `business_channel="netdisk"`, and `op_id`).
///
/// Ref: `BaiduNetdiskImageViewer.exe @ 0x14012fed0, 0x1401e7a20`.
///
/// # Responses
///
/// - `0`: Success (`error_code == 0`) - returns updated `free_count` when present.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MembershipPrivilegeUse {
///     privilege_id: "img_edit".into(),
///     business_channel: "netdisk".into(),
///     op_id: Some("op1".into()),
/// }).await?;
/// ```
///
/// # See also
/// - [`MembershipPrivilegeQuery`]
#[derive(Debug, Clone)]
pub struct MembershipPrivilegeUse {
    /// Comma-separated privilege IDs to consume (`privilege_id`).
    pub privilege_id: String,
    /// Business channel identifier (`business_channel`, typically `"netdisk"`).
    pub business_channel: String,
    /// Optional comma-separated operation IDs (`op_id`).
    pub op_id: Option<String>,
}

/// Response returned by [`MembershipPrivilegeUse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipPrivilegeUseResponse {
    /// Membership API status code (`0` = success).
    #[serde(default, alias = "errno")]
    pub error_code: i64,
    /// Remaining free privilege uses after consumption (`free_count`).
    #[serde(default)]
    pub free_count: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipPrivilegeUse {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/user";
    type Response = MembershipPrivilegeUseResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "privilegeuse");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("privilege_id", &self.privilege_id)
            .push("business_channel", &self.business_channel)
            .push_opt("op_id", self.op_id.as_deref());
        Ok(form.into_form())
    }
}

/// Generates or fetches a Du Xiaoman payment QR code (`/rest/2.0/membership/util/dxmqr`).
///
/// Called by `core.asar:renderer.js` (`Pr`) with `method="get"`, `size="125"`, and
/// `urladdress=<shortUrl>`.
///
/// Ref: `core.asar:main.js, renderer.js (Pr); video_player.asar`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns QR response payload or image stream.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MembershipDxmqrGet {
///     size: "125".into(),
///     urladdress: "https://example.com/pay".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`MembershipDxmqrQueryPay`]
#[derive(Debug, Clone)]
pub struct MembershipDxmqrGet {
    /// Requested QR code pixel size (`size`, e.g. `"125"`).
    pub size: String,
    /// Payment short URL encoded into the QR code (`urladdress`).
    pub urladdress: String,
}

/// Response returned by [`MembershipDxmqrGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipDxmqrGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional QR payload data (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MembershipDxmqrGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/membership/util/dxmqr";
    type Response = MembershipDxmqrGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "get")
            .push("size", &self.size)
            .push("urladdress", &self.urladdress);
        Ok(query.into_vec())
    }
}

/// Checks whether a shared space is eligible for an experimental MUCW trial
/// (`/ticket/api/cantryexperimucw`).
///
/// Ref: `core.asar:renderer.js (mod 471054.rJ, mod 568695.ag)`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns trial eligibility in `data`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MucwCanTryExperiment { shared_space_id: 0 }).await?;
/// ```
///
/// # See also
/// - [`MucwCanTryCombo`]
#[derive(Debug, Clone)]
pub struct MucwCanTryExperiment {
    /// Shared-space identifier (`sharedSpaceId`).
    pub shared_space_id: u64,
}

/// Response returned by [`MucwCanTryExperiment`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MucwCanTryExperimentResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Eligibility payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MucwCanTryExperiment {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ticket/api/cantryexperimucw";
    type Response = MucwCanTryExperimentResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("tkappid", AppId::Ticket)
            .push("sharedSpaceId", self.shared_space_id);
        Ok(query.into_vec())
    }
}

/// Checks whether a shared space is eligible for a MUCW combo trial
/// (`/ticket/api/cantrymucwcombo`).
///
/// Ref: `core.asar:renderer.js (mod 471054.Cd, mod 568695.yD), 574.js`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `data.canTryCombo`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::MucwCanTryCombo { shared_space_id: 0 }).await?;
/// ```
///
/// # See also
/// - [`MucwCanTryExperiment`]
#[derive(Debug, Clone)]
pub struct MucwCanTryCombo {
    /// Shared-space identifier (`sharedSpaceId`, `0` when none).
    pub shared_space_id: u64,
}

/// Response returned by [`MucwCanTryCombo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MucwCanTryComboResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Trial eligibility payload containing `canTryCombo`.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MucwCanTryCombo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ticket/api/cantrymucwcombo";
    type Response = MucwCanTryComboResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("tkappid", AppId::Ticket)
            .push("sharedSpaceId", self.shared_space_id);
        Ok(query.into_vec())
    }
}

/// Lists all valid enterprise ticket combos (`/mid_enterprise_v2/ticket/api/getallvalidcombos`).
///
/// Note: `core.asar` `mod 606940` prefixes `/ticket/api/getallvalidcombos` with
/// `/mid_enterprise_v2`.
///
/// Ref: `core.asar:renderer.js (mod 606940.Bb, mod 827167.EM)`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `data` array of valid combo entries.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::EnterpriseTicketGetAllValidCombos).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct EnterpriseTicketGetAllValidCombos;

/// Response returned by [`EnterpriseTicketGetAllValidCombos`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseTicketGetAllValidCombosResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Valid combo entries payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseTicketGetAllValidCombos {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/ticket/api/getallvalidcombos";
    type Response = EnterpriseTicketGetAllValidCombosResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("tkappid", AppId::Ticket);
        Ok(form.into_form())
    }
}

/// Queries ticket binding information for a share/activity link (`/ticket/api/getbindinfo`).
///
/// Verified in `core.asar:7611.js` (`mod 382922.Il`): query `bdstoken`, form body
/// `{ activity_uk, activity_id, tkappid: 10000 }`.
///
/// Ref: `core.asar:renderer.js (mod 917491.c), 3601.js (mod 382922.Il), 7611.js`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `data.package_type`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::TicketGetBindInfo {
///     bdstoken: Some("token".into()),
///     activity_uk: Some("12345".into()),
///     activity_id: Some("67890".into()),
/// }).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct TicketGetBindInfo {
    /// Optional anti-CSRF token passed in query (`bdstoken`).
    pub bdstoken: Option<String>,
    /// Optional activity/share owner UK (`activity_uk`).
    pub activity_uk: Option<String>,
    /// Optional activity/share ID (`activity_id`).
    pub activity_id: Option<String>,
}

/// Response returned by [`TicketGetBindInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TicketGetBindInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Ticket binding metadata containing `package_type`.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for TicketGetBindInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ticket/api/getbindinfo";
    type Response = TicketGetBindInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_opt("bdstoken", self.bdstoken.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("tkappid", AppId::Ticket)
            .push_opt("activity_uk", self.activity_uk.as_deref())
            .push_opt("activity_id", self.activity_id.as_deref());
        Ok(form.into_form())
    }
}

/// Queries trial eligibility for an enterprise ticket package type
/// (`/mid_enterprise_v2/ticket/api/gettrypackinfo`).
///
/// Note: `core.asar` `mod 606940` prefixes `/ticket/api/gettrypackinfo` with
/// `/mid_enterprise_v2`.
///
/// Ref: `core.asar:renderer.js (mod 606940.Un, mod 306037.Ob, mod 819023)`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `data.canTryPackage` (`1` = eligible).
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::EnterpriseTicketGetTryPackInfo {
///     package_type: "17".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`EnterpriseTicketTryPackage`]
#[derive(Debug, Clone)]
pub struct EnterpriseTicketGetTryPackInfo {
    /// Ticket package type code (`package_type`, e.g. `"17"` for batch upload).
    pub package_type: String,
}

/// Response returned by [`EnterpriseTicketGetTryPackInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseTicketGetTryPackInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Trial eligibility payload containing `canTryPackage`.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseTicketGetTryPackInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/ticket/api/gettrypackinfo";
    type Response = EnterpriseTicketGetTryPackInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("tkappid", AppId::Ticket)
            .push("package_type", &self.package_type);
        Ok(query.into_vec())
    }
}

/// Lists personal ticket packages (`/ticket/api/list`).
///
/// Non-enterprise counterpart to [`EnterpriseTicketList`] (`/mid_enterprise_v2/ticket/api/list`).
///
/// Ref: `core.asar:renderer.js (mod 685027.$9L, mod 606940.$9, mod 306037.J3), 9899.js; video_player.asar`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - returns `package_list[]` (or `data.package_list[]`).
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::TicketList {
///     package_type_list: Some(vec![17]),
/// }).await?;
/// ```
///
/// # See also
/// - [`EnterpriseTicketList`]
#[derive(Debug, Clone, Default)]
pub struct TicketList {
    /// Optional bracketed package type filter (e.g. `[17]`).
    pub package_type_list: Option<Vec<u32>>,
}

/// Response returned by [`TicketList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TicketListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Ticket list payload container (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Available ticket/package entries (containing `package_type`, `value`, `expired_time`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub package_list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl TicketListResponse {
    /// Return ticket packages from top-level `package_list` (when non-empty) or
    /// `data.package_list` (treating `null` as empty).
    pub fn effective_package_list(&self) -> &[serde_json::Value] {
        if !self.package_list.is_empty() {
            &self.package_list
        } else if let Some(arr) = self
            .data
            .as_ref()
            .and_then(|d| d.get("package_list"))
            .and_then(serde_json::Value::as_array)
        {
            arr
        } else {
            &[]
        }
    }
}

impl Endpoint for TicketList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/ticket/api/list";
    type Response = TicketListResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("tkappid", AppId::Ticket);
        if let Some(types) = &self.package_type_list {
            let joined = types
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",");
            form.push("package_type_list", format!("[{joined}]"));
        }
        Ok(form.into_form())
    }
}

/// Activates a trial for an enterprise ticket package type
/// (`/mid_enterprise_v2/ticket/api/trypackage`).
///
/// Note: `core.asar` `mod 606940` prefixes `/ticket/api/trypackage` with `/mid_enterprise_v2`.
///
/// Ref: `core.asar:renderer.js (mod 606940.zP, mod 306037.FE), 1868.js`.
///
/// # Responses
///
/// - `0`: Success (`errno == 0`) - package trial activated.
///
/// # Example
/// ```ignore
/// let res = client.execute(&tickets::EnterpriseTicketTryPackage {
///     package_type: "17".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`EnterpriseTicketGetTryPackInfo`]
#[derive(Debug, Clone)]
pub struct EnterpriseTicketTryPackage {
    /// Package type code to trial (`package_type`, e.g. `"17"` batchUpload, `"14"` bigFileUpload).
    pub package_type: String,
}

/// Response returned by [`EnterpriseTicketTryPackage`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseTicketTryPackageResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional trial activation payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseTicketTryPackage {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/ticket/api/trypackage";
    type Response = EnterpriseTicketTryPackageResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("tkappid", AppId::Ticket)
            .push("package_type", &self.package_type);
        Ok(form.into_form())
    }
}
