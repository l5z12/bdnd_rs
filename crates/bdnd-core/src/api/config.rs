//! Client configuration, multi-device checks, XPAN IoT/FX, P2P FGID/IPv6 signaling,
//! HTTPDNS, risk reporting, and telemetry endpoints.

use crate::crypto::compute_xpan_fx_sign;
use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{AppId, ClientType, GenericPanResponse, RemotePath};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Checks or fetches remote client feature configuration (`type=cfgcheck` or `type=cfgtext`).
///
/// Ref: `browserengine.dll @ 0x18034f0a0, 0x18034f0e0, 0x18034f2c0`.
///
/// # Responses
/// - `0`: Success - returns `cfg` (with nested `cfg.ret_data`) and `cfg_check`.
/// - `!= 0`: Non-zero server `errno` (`cfg_check` may still be present).
/// - `!= 0`: Non-zero server `error_code`.
#[derive(Debug, Clone)]
pub struct CfgInvoke {
    /// `true` sends `type=cfgcheck`; `false` sends `type=cfgtext`.
    pub check_only: bool,
    /// Optional raw POST payload.
    pub payload: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CfgInvokeResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Dynamic client configuration container (`cfg`); `ret_data` is nested under `cfg`.
    #[serde(default)]
    pub cfg: Option<serde_json::Value>,
    /// Optional top-level configuration feature flags (usually nested under `cfg.ret_data`).
    #[serde(default)]
    pub ret_data: Option<serde_json::Value>,
    /// Configuration checksum/validation metadata (`cfg_check`), returned even when `errno != 0`.
    #[serde(default)]
    pub cfg_check: Option<serde_json::Value>,
    /// Additional server configuration fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CfgInvoke {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/cfginvoke";
    type Response = CfgInvokeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push(
            "type",
            if self.check_only {
                "cfgcheck"
            } else {
                "cfgtext"
            },
        );
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        match &self.payload {
            Some(bytes) => Ok(RequestBody::RawBytes {
                content_type: "application/x-www-form-urlencoded",
                bytes: bytes.clone(),
            }),
            None => Ok(RequestBody::None),
        }
    }
}

/// Checks multi-device login/scene concurrency limits (`/api/multidevice/check`).
///
/// On success, `data.record` is an encrypted JSON blob (base64-encoded) keyed from
/// `data.timestamp`.
///
/// Ref: `browserengine.dll @ 0x1806b2360, 0x1806b3100`.
///
/// # Responses
/// - `0`: Success - returns `data.record` (encrypted JSON blob keyed from `data.timestamp`).
/// - `!= 0`: Non-zero server `errno`.
/// - `!= 0`: Non-zero server `error_code`.
#[derive(Debug, Clone)]
pub struct MultiDeviceCheck {
    /// JSON array of scene identifiers (`scene`).
    pub scene: Vec<String>,
    /// Skip reporting flag (`noreport=0|1`).
    pub noreport: bool,
    /// Optional JSON array of scenes excluded from reporting (`noreportScenes`).
    pub noreport_scenes: Option<Vec<String>>,
    /// Include `gatewaylimit=1` flag (omitted when `false`).
    pub gateway_limit: bool,
}

/// Encrypted payload wrapper returned inside `data` by [`MultiDeviceCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MultiDeviceCheckData {
    /// Base64-encoded encrypted JSON blob keyed from `timestamp` (`data.record`).
    #[serde(default)]
    pub record: Option<String>,
    /// Server Unix timestamp used to derive the decryption key for `record` (`data.timestamp`).
    #[serde(default)]
    pub timestamp: Option<i64>,
    /// Additional server data fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`MultiDeviceCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MultiDeviceCheckResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Encrypted multi-device status payload (`data.record`, `data.timestamp`).
    #[serde(default)]
    pub data: Option<MultiDeviceCheckData>,
    /// Additional multi-device check response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MultiDeviceCheck {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/multidevice/check";
    type Response = MultiDeviceCheckResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("scene", &self.scene)?
            .push_bool("noreport", self.noreport);
        if let Some(ref nr) = self.noreport_scenes {
            form.push_json("noreportScenes", nr)?;
        }
        if self.gateway_limit {
            form.push("gatewaylimit", 1);
        }
        Ok(form.into_form())
    }
}

/// Submits an abuse/violation report for a shared file (`/api/report/bad`).
///
/// Form body sends `tpl=report` and `feture=sharefile` (preserving the misspelled `feture`
/// key on the wire).
///
/// Ref: `browserengine.dll @ 0x180e41560, 0x180e422f0`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Non-zero server `errno`.
/// - `!= 0`: Non-zero server `error_code`.
#[derive(Debug, Clone)]
pub struct ReportBad {
    /// Reported share/item ID (`item_id`).
    pub item_id: String,
    /// Reported share URL (`item_url`).
    pub item_url: String,
    /// Owner's 64-bit Baidu user ID (`item_uk`).
    pub item_uk: u64,
    /// Abuse category code (`report_type`).
    pub report_type: u32,
}

impl Endpoint for ReportBad {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/report/bad";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("tpl", "report")
            .push("feture", "sharefile")
            .push("item_id", &self.item_id)
            .push("item_url", &self.item_url)
            .push("item_uk", self.item_uk)
            .push("report_type", self.report_type);
        Ok(form.into_form())
    }
}

/// Reports SEM OCPC click attribution via JSON body (`/api/ndocpc/clickreport`).
///
/// Ref: `browserengine.dll @ 0x180e79020, 0x180e797d0`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Non-zero server `error_code`.
#[derive(Debug, Clone)]
pub struct NdocpcClickReport {
    /// SEM click attribution ID (`semclickid`).
    pub semclickid: String,
    /// Action event code (`action`).
    pub action: u32,
    /// Click landing URL (`click_url`, always hardcoded empty by desktop client).
    pub click_url: String,
}

impl Endpoint for NdocpcClickReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ndocpc/clickreport";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "semclickid": self.semclickid,
            "action": self.action,
            "click_url": self.click_url,
        })))
    }
}

/// Fetches XEP client experiment/runtime configuration (`/xep/getcfg`).
///
/// Ref: `browserengine.dll @ 0x180e72290, util.dll`.
///
/// # Responses
/// - `0`: Success - returns full configuration JSON.
/// - `!= 0`: Non-zero server `errno`.
/// - `!= 0`: Non-zero server `error_code`.
#[derive(Debug, Clone)]
pub struct XepGetCfg {
    /// Operating system identifier (`os`).
    pub os: String,
}

impl Endpoint for XepGetCfg {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/xep/getcfg";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app", "netdisk")
            .push("type", 2)
            .push("os", &self.os);
        Ok(query.into_vec())
    }
}

/// Queries the P2P file group ID (`fgid`) lookup for a remote path (`/cms/fgid?method=query`).
///
/// Ref: `browserengine.dll @ 0x180902700`.
///
/// # Responses
/// - `0`: Success (`error_code == 0`) - returns `fgid`.
/// - `!= 0`: Non-zero server `error_code`.
#[derive(Debug, Clone)]
pub struct CmsFgidQuery {
    /// Remote file path (`path`).
    pub path: RemotePath,
    /// P2SP kernel version string (`version`, e.g. `"3.0.20.234"`).
    pub version: String,
    /// Retry/create counter (`cr_cnt`).
    pub cr_cnt: u32,
    /// Desktop client platform type (`clienttype`).
    pub clienttype: ClientType,
    /// Desktop app version string (`version_app`, e.g. `"8.11.2.101"`).
    pub version_app: String,
    /// Optional P2P context string (`context`).
    pub context: Option<String>,
    /// Optional workspace file revision (`revision`).
    pub revision: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CmsFgidQueryResponse {
    /// API status code (wire field is `error_code`; `0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Assigned P2P file group identifier (`fgid`) for the queried remote path.
    #[serde(default)]
    pub fgid: Option<String>,
    /// Additional CMS FGID response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CmsFgidQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/cms/fgid";
    type Response = CmsFgidQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "query")
            .push("path", &self.path)
            .push("version", &self.version)
            .push("cr_cnt", self.cr_cnt)
            .push("clienttype", self.clienttype)
            .push("version_app", &self.version_app)
            .push_opt("context", self.context.as_deref())
            .push_opt("revision", self.revision);
        Ok(query.into_vec())
    }
}

/// Fetches trending search/feed hotlist items (`/feed/hotlist`).
///
/// Ref: `browserengine.dll @ 0x180db7180`.
///
/// # Responses
/// - `0`: Success - returns hotlist items.
/// - `!= 0`: Non-zero server `errno`.
/// - `!= 0`: Non-zero server `error_code`.
#[derive(Debug, Clone)]
pub struct FeedHotList {
    /// Number of items to fetch (`num`, desktop default `5`).
    pub num: u32,
}

impl Endpoint for FeedHotList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/feed/hotlist";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("num", self.num);
        Ok(query.into_vec())
    }
}

/// Queries USB/removable-drive IoT configuration (`/rest/2.0/xpan/device?method=iotconfigquery`).
///
/// Ref: `browserengine.dll @ 0x1809eee90, 0x1809ef120`.
///
/// # Responses
/// - `0`: Success - returns IoT device configuration.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct XpanDeviceIotConfigQuery {
    /// USB vendor ID (`vendor_id`).
    pub vendor_id: String,
    /// USB product ID (`product_id`).
    pub product_id: String,
    /// Drive capacity in bytes (`capacity`).
    pub capacity: u64,
    /// Device serial number (`serial_no`).
    pub serial_no: String,
}

impl Endpoint for XpanDeviceIotConfigQuery {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/xpan/device";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "iotconfigquery")
            .push("config_channel", "iot_upan");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "vendor_id": self.vendor_id,
            "product_id": self.product_id,
            "capacity": self.capacity,
            "serial_no": self.serial_no,
        })))
    }
}

/// Checks removable-device bind status and extended backup config (`/rest/2.0/xpan/device?method=checkbind`).
///
/// Ref: `browserengine.dll @ 0x1809effa0`.
///
/// # Responses
/// - `0`: Success - returns `ext_info`.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct XpanDeviceCheckBind {
    /// OAuth/device access token (`access_token`).
    pub access_token: String,
    /// Removable device identifier (`device_id`).
    pub device_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct XpanDeviceCheckBindResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Extended removable-device backup binding metadata (`ext_info`).
    #[serde(default)]
    pub ext_info: Option<serde_json::Value>,
    /// Additional device binding fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for XpanDeviceCheckBind {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/xpan/device";
    type Response = XpanDeviceCheckBindResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "checkbind")
            .push("access_token", &self.access_token)
            .push("device_id", &self.device_id)
            .push("need_ext_info", 1);
        Ok(query.into_vec())
    }
}

/// Updates removable-device extended backup metadata (`ext_kvs`) on `/rest/2.0/xpan/device?method=setext`.
///
/// Ref: `browserengine.dll @ 0x1809f0a80, 0x1809f0f60`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct XpanDeviceSetExt {
    /// OAuth/device access token (`access_token`).
    pub access_token: String,
    /// Removable device identifier (`device_id`).
    pub device_id: String,
    /// Auto-backup switch (`0` or `1`, serialized inside `ext_kvs`).
    pub auto_backup_switch: bool,
    /// Last connect Unix timestamp (`last_connect_time`, serialized inside `ext_kvs`).
    pub last_connect_time: u64,
}

impl Endpoint for XpanDeviceSetExt {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/xpan/device";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "setext")
            .push("access_token", &self.access_token)
            .push("device_id", &self.device_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let kvs = serde_json::json!({
            "auto_backup_switch": if self.auto_backup_switch { "1" } else { "0" },
            "last_connect_time": self.last_connect_time.to_string(),
        });
        let mut form = Params::new();
        form.push_json("ext_kvs", &kvs)?;
        Ok(form.into_form())
    }
}

/// Checks share-link distribution user eligibility (`/rest/2.0/xpan/fx/user`, `bussid=10`).
///
/// Ref: `browserengine.dll @ 0x180e44910, 0x180e44ca0`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Non-zero server `errno`.
/// - `!= 0`: Non-zero server `error_code`.
#[derive(Debug, Clone)]
pub struct XpanFxUser {
    /// FX user operation (`method`).
    pub method: String,
    /// Target distributor 64-bit Baidu user ID (`fx_uk`).
    pub fx_uk: u64,
}

impl Endpoint for XpanFxUser {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/xpan/fx/user";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", &self.method);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("bussid", 10).push("fx_uk", self.fx_uk);
        Ok(form.into_form())
    }
}

/// Fetches or claims share-link distribution products, signed with [`compute_xpan_fx_sign`].
///
/// Ref: `browserengine.dll @ 0x180e456d0, 0x180e45e00`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Non-zero server `errno`.
/// - `!= 0`: Non-zero server `error_code`.
#[derive(Debug, Clone)]
pub struct XpanFxProduct {
    /// FX product operation (`method`).
    pub method: String,
    /// Unix timestamp in seconds (hashed into `sign = MD5("10" + timestamp + XPAN_FX_SIGN_SALT)`).
    pub timestamp: u64,
    /// Target distributor 64-bit Baidu user ID (`fx_uk`).
    pub fx_uk: u64,
    /// Distribution scene identifier (`scene_id`).
    pub scene_id: String,
}

impl Endpoint for XpanFxProduct {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/xpan/fx/product";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", &self.method);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let sign = compute_xpan_fx_sign(self.timestamp);
        let mut form = Params::new();
        form.push("bussid", 10)
            .push("scene_type", 0)
            .push("timestamp", self.timestamp)
            .push("fx_uk", self.fx_uk)
            .push("scene_id", &self.scene_id)
            .push("sign", sign);
        Ok(form.into_form())
    }
}

/// Fetches authoritative server Unix timestamp from `diskapi.baidu.com`.
///
/// Ref: `minosagent.dll, HelpUtility.exe`.
///
/// # Responses
/// - `0`: Success - returns server Unix timestamp (`timestamp`).
#[derive(Debug, Clone, Default)]
pub struct DiskApiTimestampGet;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskApiTimestampGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Authoritative server UTC Unix timestamp in whole seconds.
    #[serde(default)]
    pub timestamp: Option<u64>,
    /// Additional server time fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DiskApiTimestampGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/rest/2.0/netdisk/timestamp";
    type Response = DiskApiTimestampGetResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://diskapi.baidu.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "get");
        Ok(query.into_vec())
    }
}

/// Resolves a domain name via Baidu HTTPDNS v4 (`httpsdns.baidu.com`).
///
/// Ref: `minosagent.dll`.
///
/// # Responses
/// - HTTP `200`: JSON DNS resolution payload for `dn`.
/// - Non-zero error code: Invalid signature or expired timestamp.
#[derive(Debug, Clone)]
pub struct HttpDnsResolve {
    /// Domain name to resolve (`dn`).
    pub dn: String,
    /// Baidu HTTPDNS account ID (`account_id`).
    pub account_id: String,
    /// Unix expiration timestamp (`t`).
    pub t: u64,
    /// HTTPDNS request signature (`sign`).
    pub sign: String,
}

impl Endpoint for HttpDnsResolve {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/v4/resolve";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://httpsdns.baidu.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("dn", &self.dn)
            .push("account_id", &self.account_id)
            .push("t", self.t)
            .push("sign", &self.sign);
        Ok(query.into_vec())
    }
}

/// Probes client IPv6 reachability via `pop.pcsnetwork.netdisk.baidu.com`.
///
/// Ref: `kernel.dll`.
///
/// # Responses
/// - HTTP `200`: JSON IPv6 reachability probe response.
#[derive(Debug, Clone, Default)]
pub struct P2pProbeIpv6Addr;

impl Endpoint for P2pProbeIpv6Addr {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/pop/probe_v6_addr";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("http://pop.pcsnetwork.netdisk.baidu.com")
    }
}

/// Uploads desktop client trace logs (`https://diskapi.baidu.com/traces/set`).
///
/// Ref: `browserengine.dll @ 0x180989120, YunLogic.dll @ 0x18061a157`.
///
/// # Responses
/// - `200`: Trace batch accepted.
///
/// # Example
/// ```ignore
/// let res = client.execute(&config::DiskApiTracesSet {
///     payload: Vec::new(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct DiskApiTracesSet {
    /// Serialized trace log upload payload.
    pub payload: Vec<u8>,
}

impl Endpoint for DiskApiTracesSet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/traces/set";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://diskapi.baidu.com")
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Uploads structured `xlog` batches (`https://diskapi.baidu.com/rest/2.0/netdisk/log?method=set`).
///
/// Uses host `diskapi.baidu.com` rather than `pan.baidu.com`.
///
/// Ref: `minosagent.dll @ 0x1804be7a0`.
///
/// # Responses
/// - `200`: Log batch accepted.
///
/// # Example
/// ```ignore
/// let res = client.execute(&config::MinosNetdiskLogSet {
///     payload: Vec::new(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct MinosNetdiskLogSet {
    /// Serialized `xlog` batch payload from `trace_log` SQLite queue.
    pub payload: Vec<u8>,
}

impl Endpoint for MinosNetdiskLogSet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/rest/2.0/netdisk/log";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://diskapi.baidu.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "set");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Queries authoritative server timestamp for clock sync
/// (`https://diskapi.baidu.com/rest/2.0/netdisk/timestamp?method=get`).
///
/// Ref: `minosagent.dll @ 0x1804c2500, 0x1800b7080`.
///
/// # Responses
/// - `0`: Success - returns server Unix timestamp (`timestamp`).
///
/// # Example
/// ```ignore
/// let ts = client.execute(&config::MinosNetdiskTimestampGet {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct MinosNetdiskTimestampGet {}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MinosTimestampResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Server Unix timestamp in seconds (`timestamp`).
    #[serde(default)]
    pub timestamp: Option<u64>,
    /// Additional timestamp metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MinosNetdiskTimestampGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/rest/2.0/netdisk/timestamp";
    type Response = MinosTimestampResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://diskapi.baidu.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "get");
        Ok(query.into_vec())
    }
}

/// Checks the latest desktop client release version (`/api/version/getlatestversion`).
///
/// Ref: `kernel.dll @ 0x18141bc22`.
///
/// # Responses
/// - `0`: Success - returns latest client version descriptor.
///
/// # Example
/// ```ignore
/// let latest = client.execute(&config::GetLatestVersion {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct GetLatestVersion {}

impl Endpoint for GetLatestVersion {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/version/getlatestversion";
    type Response = GenericPanResponse;
}

/// Queries the P2P POP signaling server list (`http://nj.t.bcsp2p.baidu.com:8827/pop/query_pop`).
///
/// Ref: `kernel.dll @ 0x18140d253, 0x180779460, 0x180ebc810`.
///
/// # Responses
/// - `0`: Success - returns POP server endpoints.
///
/// # Example
/// ```ignore
/// let pop = client.execute(&config::P2pQueryPop {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct P2pQueryPop {}

impl Endpoint for P2pQueryPop {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/pop/query_pop";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("http://nj.t.bcsp2p.baidu.com:8827")
    }
}

/// P2SP network flow-detection endpoint (`/rest/2.0/flowdetection`).
///
/// Ref: `kernel.dll @ 0x18140e07d, 0x180774970`.
///
/// # Responses
/// - `0`: Success - returns flow detection result and probe endpoint entries.
///
/// # Example
/// ```ignore
/// let fd = client.execute(&config::FlowDetection {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct FlowDetection {}

impl Endpoint for FlowDetection {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/flowdetection";
    type Response = GenericPanResponse;
}

/// Submits kernel P2SP telemetry reports (`http://report.jomoce.baidu.com/wangpan/report`).
///
/// Signed with the shared statistics key `7FED2719FC7E4D5602FB1D9D11AFA01B`.
///
/// Ref: `kernel.dll @ 0x181406a0a, 0x180442330, 0x1805a0080`.
///
/// # Responses
/// - `200`: Report accepted.
///
/// # Example
/// ```ignore
/// let res = client.execute(&config::JomoceWangpanReport {
///     payload: Vec::new(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct JomoceWangpanReport {
    /// Serialized telemetry payload.
    pub payload: Vec<u8>,
}

impl Endpoint for JomoceWangpanReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/wangpan/report";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("http://report.jomoce.baidu.com")
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Reports Windows Passport SDK device info (`https://passport.baidu.com/v3/api/device/windowsreport`).
///
/// Accepts a JSON body (`Content-Type: application/json`) with keys such as `tpl`, `errF`,
/// `crypttype`, `login_type`, `remember`, `relogin`, `clientid`, optional `saveErr`, and
/// `sdk_version`.
///
/// Ref: `logonbd.dll @ 0x180369c20`.
///
/// # Responses
/// - `0`: Success - device report recorded.
///
/// # Example
/// ```ignore
/// let res = client.execute(&config::PassportWindowsDeviceReport {
///     payload: serde_json::json!({ "sdk_version": "1.7.3.6" }),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct PassportWindowsDeviceReport {
    /// JSON device report payload.
    pub payload: serde_json::Value,
}

impl Endpoint for PassportWindowsDeviceReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v3/api/device/windowsreport";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(self.payload.clone()))
    }
}

/// Checks whether a target URL is flagged as risky before opening or navigating
/// (`/api/checkurlrisk`).
///
/// The desktop client sets the client-side `$fetch` directive `nodecodeURIComponent: true`
/// when posting `{ url }` and enforces a 3-second timeout.
///
/// Ref: `core.asar/2731.js`.
///
/// # Responses
/// - `error_no == 0`, `auth_code == 0`: Allowed (not blocked).
/// - `error_no == 0`, `auth_code == 1`: Blocked as risky URL.
/// - `error_no != 0`: Backend error.
#[derive(Debug, Clone)]
pub struct ConfigCheckUrlRisk {
    /// Target URL to inspect for security risk (`url`).
    pub url: String,
}

/// Response returned by [`ConfigCheckUrlRisk`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigCheckUrlRiskResponse {
    /// Backend status code (`error_no`; `0` = success).
    #[serde(default, alias = "errno")]
    pub error_no: i64,
    /// Risk verdict (`0` = allowed, `1` = blocked).
    #[serde(default)]
    pub auth_code: Option<i64>,
    /// Additional risk-check response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ConfigCheckUrlRisk {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/checkurlrisk";
    type Response = ConfigCheckUrlRiskResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "url": self.url,
        })))
    }
}

/// Lists logged-in client devices for enforcing multi-device limits (`/api/device/list`).
///
/// The desktop client calls this endpoint with `type=1` and counts entries whose
/// `data.clienttype` is `7`, `21`, or `35` against `clientMaxNum`.
///
/// Ref: `core.asar/renderer.js (mod 926982 VA), core.asar/9899.js`.
///
/// # Responses
/// - `0`: Success - returns total `count` and `list` of active device entries.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct ConfigDeviceList {
    /// Device listing type (`type`, desktop client defaults to `1`).
    pub device_type: u32,
}

/// Response returned by [`ConfigDeviceList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigDeviceListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Total number of logged-in devices (`count`).
    #[serde(default)]
    pub count: Option<u64>,
    /// Active device records (`list`, each entry exposes `data.clienttype`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional device-list fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ConfigDeviceList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/device/list";
    type Response = ConfigDeviceListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("type", self.device_type);
        Ok(query.into_vec())
    }
}

/// Fetches timeline/gallery filter dimensions for a scene (`/api/filterconfig`).
///
/// Ref: `core.asar/renderer.js (mod 685027 z9_ / nc), core.asar/1441.js`.
///
/// # Responses
/// - `0`: Success - returns `filter_dimensions`.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct ConfigFilterConfig {
    /// Filter configuration scene identifier (`scene`, e.g. `"image"`).
    pub scene: String,
}

/// Response returned by [`ConfigFilterConfig`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigFilterConfigResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Filter dimension groups (`filter_dimensions`, each with `tags` or `config.field`).
    #[serde(default)]
    pub filter_dimensions: Vec<serde_json::Value>,
    /// Additional filter configuration fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ConfigFilterConfig {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/filterconfig";
    type Response = ConfigFilterConfigResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("scene", &self.scene);
        Ok(query.into_vec())
    }
}

/// Category selector entry encoded inside the `cfg_category_keys` query array for
/// [`ConfigGetSysCfg`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigSysCfgCategoryKey {
    /// Configuration category key (`cfg_category_key`, e.g. `"amis_share_module_config"`).
    pub cfg_category_key: String,
    /// Cached configuration version (`cfg_version`, desktop client sends `0`).
    pub cfg_version: u64,
}

/// Fetches Tianhe/Galaxy remote system configuration categories (`/api/getsyscfg`).
///
/// Ref: `core.asar/renderer.js (mod 685027 LoH, mod 958501), video_player.asar/main.js`.
///
/// # Responses
/// - `0`: Success - response contains dynamic top-level entries keyed by each requested
///   `cfg_category_key`, each holding a `cfg_list` array.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct ConfigGetSysCfg {
    /// Requested category selectors serialized as JSON in `cfg_category_keys`.
    pub cfg_category_keys: Vec<ConfigSysCfgCategoryKey>,
    /// Optional config schema version (`version`, e.g. `"1.0.0"`).
    pub version: Option<String>,
}

/// Response returned by [`ConfigGetSysCfg`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigGetSysCfgResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Dynamic category objects keyed by `cfg_category_key` (each containing `cfg_list`).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ConfigGetSysCfg {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/getsyscfg";
    type Response = ConfigGetSysCfgResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push_json("cfg_category_keys", &self.cfg_category_keys)?
            .push_opt("version", self.version.as_deref());
        Ok(query.into_vec())
    }
}

/// Frontend monitor/error reporting DSN endpoint (`/api/log/report/contentFe`).
///
/// Configured as the monitor client `dsn` in `core.asar/renderer.js` alongside `appInfo`,
/// `moduleName: "pc-netdisk"`, `namespace`, `channel: "chunlei"`, `clientType: 3`, and
/// `userInfo: { uk }`.
///
/// Ref: `core.asar/renderer.js @ 7668517`.
///
/// # Responses
/// - `200`: Telemetry event batch accepted.
#[derive(Debug, Clone)]
pub struct ConfigContentFeLogReport {
    /// Serialized frontend monitor JSON event payload.
    pub payload: serde_json::Value,
}

impl Endpoint for ConfigContentFeLogReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/log/report/contentFe";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(self.payload.clone()))
    }
}

/// Reports multi-space creation/usage for multi-device accounting
/// (`/api/multidevice/multispacereport`).
///
/// Ref: `core.asar/renderer.js (mod 471054 U), core.asar/3271.js`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct MultiDeviceMultiSpaceReport {
    /// Shared space identifier (`share_space_id`).
    pub share_space_id: Option<String>,
    /// Optional business line identifier (`biz_id`).
    pub biz_id: Option<u32>,
}

impl Endpoint for MultiDeviceMultiSpaceReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/multidevice/multispacereport";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut map = serde_json::Map::new();
        if let Some(ref id) = self.share_space_id {
            map.insert(
                "share_space_id".to_owned(),
                serde_json::Value::String(id.clone()),
            );
        }
        if let Some(biz_id) = self.biz_id {
            map.insert("biz_id".to_owned(), serde_json::json!(biz_id));
        }
        Ok(RequestBody::Json(serde_json::Value::Object(map)))
    }
}

/// Queries OSTP e-commerce merchant onboarding application status
/// (`/api/ostpecommerce/queryapplyinfo`).
///
/// Ref: `core.asar/6931.js`.
///
/// # Responses
/// - `0`: Success - returns `data.apply_info.applyment_state` (e.g. `"FINISH"`).
/// - `300103`: Merchant account has not been opened yet.
#[derive(Debug, Clone, Default)]
pub struct OstpEcommerceQueryApplyInfo {}

/// Nested merchant application details inside [`OstpEcommerceApplyInfoData`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpEcommerceApplyInfo {
    /// Merchant onboarding state string (`applyment_state`, e.g. `"FINISH"`).
    #[serde(default)]
    pub applyment_state: Option<String>,
    /// Additional apply-info fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Container returned under `data` by [`OstpEcommerceQueryApplyInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpEcommerceApplyInfoData {
    /// Merchant application info wrapper (`apply_info`).
    #[serde(default)]
    pub apply_info: Option<OstpEcommerceApplyInfo>,
    /// Additional data fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`OstpEcommerceQueryApplyInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OstpEcommerceQueryApplyInfoResponse {
    /// API status code (`0` = success, `300103` = account not opened).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Application status payload (`data`).
    #[serde(default)]
    pub data: Option<OstpEcommerceApplyInfoData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OstpEcommerceQueryApplyInfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/ostpecommerce/queryapplyinfo";
    type Response = OstpEcommerceQueryApplyInfoResponse;
}

/// Reports native desktop device attributes (`/api/report/device`).
///
/// Shares the `util.dll` reporter path with `/api/report/user` (`sub_18004C0D0` mode `1`).
/// `sub_18004BA70` builds `sign = HMAC-SHA1(REPORT_DEVICE_HMAC_KEY, "{clienttype}{channel}{device_id}{timestamp}")`
/// and posts form fields `sign` and `timestamp`.
///
/// Ref: `util.dll @ 0x18004c0d0, 0x18004c240, 0x18004ba70, 0x18007d720`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct ConfigReportDevice {
    /// Desktop client platform type (`clienttype`, e.g. `ClientType::Windows = 8`).
    pub clienttype: ClientType,
    /// Client channel string from `LoginInfoManager::get_channel` (`channel`).
    pub channel: String,
    /// Persisted device identifier from `LoginInfoManager::get_device_id` (`device_id`).
    pub device_id: String,
    /// Unix timestamp in seconds (`timestamp`).
    pub timestamp: u64,
}

impl Endpoint for ConfigReportDevice {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/report/device";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let sign = crate::crypto::compute_report_device_sign(
            self.clienttype.as_u8(),
            &self.channel,
            &self.device_id,
            self.timestamp,
        );
        let mut form = Params::new();
        form.push("sign", sign).push("timestamp", self.timestamp);
        Ok(form.into_form())
    }
}

/// Runs AI/knowledge attachment text risk-control checks (`/api/riskcheck`).
///
/// Caller computes `sign = MD5("{uk}_{time}_{clienttype}_1")`.
///
/// Ref: `core.asar/renderer.js (mod 948879 IQ, @ 7679950), video_player.asar/main.js`.
///
/// # Responses
/// - `0`: Success - returns `check_result.text_list`.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct ConfigRiskCheck {
    /// Application ID (`appid`, desktop client uses `250528`).
    pub appid: AppId,
    /// Desktop client platform type (`clienttype`).
    pub clienttype: ClientType,
    /// Unix timestamp in seconds (`time`).
    pub time: u64,
    /// Lowercase hex MD5 signature `MD5("{uk}_{time}_{clienttype}_1")` (`sign`).
    pub sign: String,
    /// Risk-control event type (`event_type`, e.g. `"yunyiduo_knowledge"`).
    pub event_type: String,
    /// Check mode flag (`check_type`, desktop client passes `1`).
    pub check_type: u32,
    /// Texts (e.g. attachment filenames) to inspect (`text_list`).
    pub text_list: Vec<String>,
}

/// Nested result container inside [`ConfigRiskCheckResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigRiskCheckResult {
    /// Per-text risk evaluation results (`text_list`).
    #[serde(default)]
    pub text_list: Vec<serde_json::Value>,
    /// Additional check-result fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`ConfigRiskCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigRiskCheckResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Risk-control check output (`check_result`).
    #[serde(default)]
    pub check_result: Option<ConfigRiskCheckResult>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ConfigRiskCheck {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/riskcheck";
    type Response = ConfigRiskCheckResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("appid", self.appid)
            .push("clienttype", self.clienttype)
            .push("time", self.time)
            .push("sign", &self.sign)
            .push("event_type", &self.event_type)
            .push("check_type", self.check_type);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "text_list": self.text_list,
        })))
    }
}

/// Fetches manual CMS configuration values such as IM download size limits (`/disk/cmsdata`).
///
/// Ref: `core.asar/renderer.js @ 33758, app.asar/@baidu/disk-im-core/lib/index.min.js`.
///
/// # Responses
/// - `0`: Success - returns `content` array (e.g. `content[0].download_limit`).
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct ConfigDiskCmsData {
    /// CMS fetch mode (`do`, e.g. `"manual"`).
    pub action: String,
    /// CMS channel key (`ch`, e.g. `"download_limit"`).
    pub ch: String,
}

/// Response returned by [`ConfigDiskCmsData`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigDiskCmsDataResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// CMS configuration entries (`content`).
    #[serde(default)]
    pub content: Vec<serde_json::Value>,
    /// Additional CMS response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ConfigDiskCmsData {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/disk/cmsdata";
    type Response = ConfigDiskCmsDataResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("do", &self.action).push("ch", &self.ch);
        Ok(query.into_vec())
    }
}

/// Initializes an Open Platform (`xpan`) chunked upload session
/// (`/rest/2.0/xpan/file?method=precreate`).
///
/// Ref: `app.asar/@baidu/wp-upload/src/xhr/index.js, app.asar/@baidu/awesome-jsbridge/dist/awesome-jsbridge.min.js`.
///
/// # Responses
/// - `0`: Session created or rapid-upload hit.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct XpanFilePrecreate {
    /// Optional OAuth access token (`access_token`).
    pub access_token: Option<String>,
    /// Optional application ID (`app_id`).
    pub app_id: Option<AppId>,
    /// Optional client correlation log ID (`dp-logid`).
    pub dp_logid: Option<String>,
    /// Target remote file path (`path`).
    pub path: RemotePath,
    /// Destination directory/target path (`target_path`).
    pub target_path: String,
    /// Per-chunk lowercase hex MD5 list serialized as JSON (`block_list`).
    pub block_list: Vec<String>,
    /// Optional existing upload ID to resume (`uploadid`).
    pub uploadid: Option<String>,
    /// Optional upload signature (`uploadsign`).
    pub uploadsign: Option<String>,
    /// Optional local creation Unix timestamp in seconds (`local_ctime`).
    pub local_ctime: Option<u64>,
    /// Optional local modification Unix timestamp in seconds (`local_mtime`).
    pub local_mtime: Option<u64>,
}

impl Endpoint for XpanFilePrecreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/xpan/file";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "precreate")
            .push_opt("access_token", self.access_token.as_deref())
            .push_opt("app_id", self.app_id)
            .push_opt("dp-logid", self.dp_logid.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("autoinit", 1)
            .push("target_path", &self.target_path)
            .push_json("block_list", &self.block_list)?
            .push_opt("uploadid", self.uploadid.as_deref())
            .push_opt("uploadsign", self.uploadsign.as_deref())
            .push_opt("local_ctime", self.local_ctime)
            .push_opt("local_mtime", self.local_mtime);
        Ok(form.into_form())
    }
}

/// Finalizes an Open Platform (`xpan`) chunked upload
/// (`/rest/2.0/xpan/file?method=create`).
///
/// Ref: `app.asar/@baidu/wp-upload/src/xhr/index.js, app.asar/@baidu/awesome-jsbridge/dist/awesome-jsbridge.min.js`.
///
/// # Responses
/// - `0`: File created successfully.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone)]
pub struct XpanFileCreate {
    /// Whether the created entry is a directory (`isdir=0|1`).
    pub isdir: bool,
    /// Optional OAuth access token (`access_token`).
    pub access_token: Option<String>,
    /// Optional application ID (`app_id`).
    pub app_id: Option<AppId>,
    /// Optional client correlation log ID (`dp-logid`).
    pub dp_logid: Option<String>,
    /// Target remote file path (`path`).
    pub path: RemotePath,
    /// Total file size in bytes (`size`).
    pub size: u64,
    /// Upload session ID from [`XpanFilePrecreate`] (`uploadid`).
    pub uploadid: String,
    /// Destination directory/target path (`target_path`).
    pub target_path: String,
    /// Per-chunk lowercase hex MD5 list serialized as JSON (`block_list`).
    pub block_list: Vec<String>,
    /// Optional upload signature (`uploadsign`).
    pub uploadsign: Option<String>,
    /// Optional local creation Unix timestamp in seconds (`local_ctime`).
    pub local_ctime: Option<u64>,
    /// Optional local modification Unix timestamp in seconds (`local_mtime`).
    pub local_mtime: Option<u64>,
}

impl Endpoint for XpanFileCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/rest/2.0/xpan/file";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "create")
            .push_bool("isdir", self.isdir)
            .push_opt("access_token", self.access_token.as_deref())
            .push_opt("app_id", self.app_id)
            .push_opt("dp-logid", self.dp_logid.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push("size", self.size)
            .push("uploadid", &self.uploadid)
            .push("target_path", &self.target_path)
            .push_json("block_list", &self.block_list)?
            .push_opt("uploadsign", self.uploadsign.as_deref())
            .push_opt("local_ctime", self.local_ctime)
            .push_opt("local_mtime", self.local_mtime);
        Ok(form.into_form())
    }
}

/// Checks whether the risk-detection entry point should be displayed (`/riskdetect/check`).
///
/// Ref: `core.asar/2842.js @ 2965295, core.asar/main.js`.
///
/// # Responses
/// - `0`: Success - returns `data.res` boolean visibility flag.
/// - `!= 0`: Non-zero server `errno`.
#[derive(Debug, Clone, Default)]
pub struct ConfigRiskDetectCheck {}

/// Nested visibility result inside [`ConfigRiskDetectCheckResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigRiskDetectCheckData {
    /// Whether the risk-detection entry is visible (`res`).
    #[serde(default)]
    pub res: Option<bool>,
    /// Additional data fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`ConfigRiskDetectCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigRiskDetectCheckResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Risk-detection visibility wrapper (`data`).
    #[serde(default)]
    pub data: Option<ConfigRiskDetectCheckData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for ConfigRiskDetectCheck {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/riskdetect/check";
    type Response = ConfigRiskDetectCheckResponse;
}

/// Queries P2SP CMS server configuration (`/cms/config?method=query`).
///
/// Also supports sandbox host `http://sandbox-pan.baidu-int.com/cms/config?method=query`
/// when sandbox mode is enabled.
///
/// Ref: `kernel.dll @ 0x1805a05a0, 0x180b86fa0`.
///
/// # Responses
/// - `0`: Success - returns CMS configuration JSON.
/// - `!= 0`: Non-zero server `error_code` / `errno`.
#[derive(Debug, Clone, Default)]
pub struct CmsConfigQuery {}

impl Endpoint for CmsConfigQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/cms/config";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "query");
        Ok(query.into_vec())
    }
}

/// Queries P2SP CMS hash info metadata (`/cms/hashinfo?method=query`).
///
/// Ref: `kernel.dll @ 0x1807ff980`.
///
/// # Responses
/// - `0`: Success - returns hash info metadata.
/// - `!= 0`: Non-zero server `error_code` / `errno`.
#[derive(Debug, Clone, Default)]
pub struct CmsHashInfoQuery {}

impl Endpoint for CmsHashInfoQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/cms/hashinfo";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "query");
        Ok(query.into_vec())
    }
}

/// Queries P2SP CMS network monitor configuration (`/cms/netmonitor?method=query`).
///
/// Ref: `kernel.dll @ 0x18074ab50`.
///
/// # Responses
/// - `0`: Success - returns network monitor configuration.
/// - `!= 0`: Non-zero server `error_code` / `errno`.
#[derive(Debug, Clone, Default)]
pub struct CmsNetMonitorQuery {}

impl Endpoint for CmsNetMonitorQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/cms/netmonitor";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "query");
        Ok(query.into_vec())
    }
}

/// Sends upstream P2SP CMS push data (`/cms/push?method=up`).
///
/// Ref: `kernel.dll @ 0x1805b68b0`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Non-zero server `error_code` / `errno`.
#[derive(Debug, Clone)]
pub struct CmsPushUp {
    /// Raw upstream push payload bytes.
    pub payload: Vec<u8>,
}

impl Endpoint for CmsPushUp {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/cms/push";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "up");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Queries P2SP CMS resource records (`/cms/resource?method=query`).
///
/// Ref: `kernel.dll @ 0x1805dfd80`.
///
/// # Responses
/// - `0`: Success - returns CMS resource records.
/// - `!= 0`: Non-zero server `error_code` / `errno`.
#[derive(Debug, Clone, Default)]
pub struct CmsResourceQuery {}

impl Endpoint for CmsResourceQuery {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/cms/resource";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "query");
        Ok(query.into_vec())
    }
}

/// Reports P2SP CMS resource status (`/cms/resource?method=report`).
///
/// Ref: `kernel.dll @ 0x1805dfd80`.
///
/// # Responses
/// - `0`: Success.
/// - `!= 0`: Non-zero server `error_code` / `errno`.
#[derive(Debug, Clone)]
pub struct CmsResourceReport {
    /// Raw resource report payload bytes.
    pub payload: Vec<u8>,
}

impl Endpoint for CmsResourceReport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/cms/resource";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("method", "report");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Reports a corrupted P2P block to a POP signaling node
/// (`http://{host}:{port}/pop/blockerror`).
///
/// Ref: `kernel.dll @ 0x1801ef890`.
///
/// # Responses
/// - `200`: Block error report accepted.
#[derive(Debug, Clone)]
pub struct PopBlockError {
    /// Dynamic POP node origin (e.g. `"http://1.2.3.4:8827"`).
    pub origin: String,
    /// P2P file group identifier (`fgid`).
    pub fgid: String,
    /// Corrupted block identifier (`blockid`).
    pub blockid: String,
    /// 64-bit Baidu user ID (`uk`).
    pub uk: u64,
}

impl Endpoint for PopBlockError {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/pop/blockerror";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some(&self.origin)
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("fgid", &self.fgid)
            .push("blockid", &self.blockid)
            .push("uk", self.uk);
        Ok(query.into_vec())
    }
}

/// Probes POP node download speed (`{scheme}://{host}:{port}/pop/checkspeed`).
///
/// Ref: `kernel.dll @ 0x180fcf010, 0x180774970`.
///
/// # Responses
/// - `200`: Speed-check probe response returned.
#[derive(Debug, Clone)]
pub struct PopCheckSpeed {
    /// Dynamic POP node origin (e.g. `"http://1.2.3.4:8827"`).
    pub origin: String,
    /// Optional P2SP kernel version string (`version`).
    pub version: Option<String>,
}

impl Endpoint for PopCheckSpeed {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/pop/checkspeed";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some(&self.origin)
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_opt("version", self.version.as_deref());
        Ok(query.into_vec())
    }
}

/// Checks P2P upload capability against a POP node (`{scheme}://{host}:{port}/pop/checkupload`).
///
/// Ref: `kernel.dll @ 0x180e086c0, 0x180fcf010, 0x180774970`.
///
/// # Responses
/// - `200`: Upload-check result returned.
#[derive(Debug, Clone)]
pub struct PopCheckUpload {
    /// Dynamic POP node origin (e.g. `"http://1.2.3.4:8827"`).
    pub origin: String,
    /// Optional raw upload-check payload bytes.
    pub payload: Option<Vec<u8>>,
}

impl Endpoint for PopCheckUpload {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/pop/checkupload";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some(&self.origin)
    }

    fn body(&self) -> Result<RequestBody> {
        match &self.payload {
            Some(bytes) => Ok(RequestBody::RawBytes {
                content_type: "application/octet-stream",
                bytes: bytes.clone(),
            }),
            None => Ok(RequestBody::None),
        }
    }
}

/// Submits POP download-peer (`dpdata`) signaling data (`{scheme}://{host}:{port}/pop/dpdata`).
///
/// Ref: `kernel.dll @ 0x180fcf010, 0x180774970`.
///
/// # Responses
/// - `200`: Signaling payload accepted.
#[derive(Debug, Clone)]
pub struct PopDpData {
    /// Dynamic POP node origin (e.g. `"http://1.2.3.4:8827"`).
    pub origin: String,
    /// Raw `dpdata` signaling payload bytes.
    pub payload: Vec<u8>,
}

impl Endpoint for PopDpData {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/pop/dpdata";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some(&self.origin)
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Submits POP tracker-peer (`tpdata`) signaling data over IPv4 or IPv6
/// (`http://{host}:{port}/pop/tpdata` or `http://[{ipv6}]:{port}/pop/tpdata`).
///
/// Ref: `kernel.dll @ 0x1810da3b0`.
///
/// # Responses
/// - `200`: Signaling payload accepted.
#[derive(Debug, Clone)]
pub struct PopTpData {
    /// Dynamic POP node origin (IPv4 or bracketed IPv6, e.g. `"http://[::1]:8827"`).
    pub origin: String,
    /// Raw `tpdata` signaling payload bytes.
    pub payload: Vec<u8>,
}

impl Endpoint for PopTpData {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/pop/tpdata";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some(&self.origin)
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Queries POP signaling servers via HTTPS (`https://alltbcsp2p.baidu.com/pop/query_pop`).
///
/// Ref: `kernel.dll @ 0x180e0ba21`.
///
/// # Responses
/// - `0`: Success - returns POP server endpoints.
#[derive(Debug, Clone, Default)]
pub struct P2pAlltQueryPop {}

impl Endpoint for P2pAlltQueryPop {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/pop/query_pop";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://alltbcsp2p.baidu.com")
    }
}

/// Fetches P2P seed metadata via HTTPS (`https://alltbcsp2p.baidu.com/seed`).
///
/// Ref: `kernel.dll @ 0x180fede56`.
///
/// # Responses
/// - `200`: Seed metadata returned.
#[derive(Debug, Clone, Default)]
pub struct P2pAlltSeed {}

impl Endpoint for P2pAlltSeed {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/seed";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://alltbcsp2p.baidu.com")
    }
}

/// Queries the P2P DHT router bootstrap endpoint (`http://nj.t.bcsp2p.baidu.com/router`).
///
/// Ref: `kernel.dll @ 0x18140ae7f`.
///
/// # Responses
/// - `200`: Router endpoint response returned.
#[derive(Debug, Clone, Default)]
pub struct P2pRouter {}

impl Endpoint for P2pRouter {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/router";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("http://nj.t.bcsp2p.baidu.com")
    }
}

/// Checks for desktop client/kernel auto-update packages
/// (`http://update.pan.baidu.com/autoupdate`).
///
/// Ref: `kernel.dll @ 0x1807e1460, KernelUpdate.exe @ 0x1400fc7b0`.
///
/// # Responses
/// - `200`: Auto-update manifest returned.
#[derive(Debug, Clone, Default)]
pub struct UpdateAutoUpdate {}

impl Endpoint for UpdateAutoUpdate {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/autoupdate";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("http://update.pan.baidu.com")
    }
}

/// Submits kernel/updater statistics telemetry (`http://update.pan.baidu.com/statistics`).
///
/// Signed alongside [`JomoceWangpanReport`] using the shared statistics key
/// `7FED2719FC7E4D5602FB1D9D11AFA01B`.
///
/// Ref: `kernel.dll @ 0x180442330, 0x1805a0080`.
///
/// # Responses
/// - `200`: Statistics report accepted.
#[derive(Debug, Clone)]
pub struct UpdateStatistics {
    /// Serialized statistics telemetry payload bytes.
    pub payload: Vec<u8>,
}

impl Endpoint for UpdateStatistics {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/statistics";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("http://update.pan.baidu.com")
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Registers an offline Speech SDK ToB engine instance
/// (`https://upl.baidu.com/offline/tob/registe`).
///
/// Preserves the server-side path spelling `registe` (without trailing `r`).
///
/// Ref: `SpeechSDK.dll @ 0x18070f900`.
///
/// # Responses
/// - `200`: Registration payload processed.
#[derive(Debug, Clone)]
pub struct SpeechOfflineTobRegister {
    /// Raw registration payload bytes.
    pub payload: Vec<u8>,
}

impl Endpoint for SpeechOfflineTobRegister {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/offline/tob/registe";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://upl.baidu.com")
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Speech SDK connectivity echo probe against `vse.baidu.com`
/// (`https://vse.baidu.com/echo.fcgi`).
///
/// Ref: `SpeechSDK.dll @ 0x180641090, 0x1806410f0, 0x1806411b0, 0x180643af0`.
///
/// # Responses
/// - `200`: Echo response returned.
#[derive(Debug, Clone, Default)]
pub struct SpeechVseEcho {}

impl Endpoint for SpeechVseEcho {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/echo.fcgi";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://vse.baidu.com")
    }
}

/// Speech SDK connectivity echo probe against `mse.baidu.com`
/// (`https://mse.baidu.com/echo.fcgi`).
///
/// Ref: `SpeechSDK.dll @ 0x180c9a270`.
///
/// # Responses
/// - `200`: Echo response returned.
#[derive(Debug, Clone, Default)]
pub struct SpeechMseEcho {}

impl Endpoint for SpeechMseEcho {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/echo.fcgi";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://mse.baidu.com")
    }
}

/// Speech SDK connectivity echo probe against `vop.baidu.com`
/// (`https://vop.baidu.com/echo.fcgi`).
///
/// Ref: `SpeechSDK.dll @ 0x180c9a290`.
///
/// # Responses
/// - `200`: Echo response returned.
#[derive(Debug, Clone, Default)]
pub struct SpeechVopEcho {}

impl Endpoint for SpeechVopEcho {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/echo.fcgi";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://vop.baidu.com")
    }
}

/// Speech SDK v2 recognition endpoint (`https://vse.baidu.com/v2`).
///
/// Initialized in `SpeechSDK.dll` with product identifiers `597` / `1527` and app name
/// `com.baidu.pan`.
///
/// Ref: `SpeechSDK.dll @ 0x1806a1d90`.
///
/// # Responses
/// - `200`: Recognition stream/response returned.
#[derive(Debug, Clone)]
pub struct SpeechVseV2 {
    /// Raw Speech SDK v2 request payload bytes.
    pub payload: Vec<u8>,
}

impl Endpoint for SpeechVseV2 {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/v2";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://vse.baidu.com")
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Resolves a domain name via Baidu HTTPDNS v3 (`http://180.76.76.200/v3/resolve`).
///
/// Ref: `SpeechSDK.dll @ 0x1806f6e00`.
///
/// # Responses
/// - `200`: Returns DNS resolution JSON for `dn`.
#[derive(Debug, Clone)]
pub struct SpeechHttpDnsResolve {
    /// Baidu HTTPDNS account ID (`account_id`).
    pub account_id: String,
    /// Domain name to resolve (`dn`).
    pub dn: String,
    /// Unix expiration timestamp (`t`).
    pub t: u64,
    /// HTTPDNS request signature (`sign`).
    pub sign: String,
}

impl Endpoint for SpeechHttpDnsResolve {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/v3/resolve";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("http://180.76.76.200")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("account_id", &self.account_id)
            .push("dn", &self.dn)
            .push("t", self.t)
            .push("sign", &self.sign);
        Ok(query.into_vec())
    }
}

/// Uploads desktop client crash minidumps to Sentry
/// (`https://netdiskstry.baidu.com/api/2/minidump/`).
///
/// Ref: `browserengine.dll @ 0x180298ef0`.
///
/// # Responses
/// - `200`: Minidump accepted.
#[derive(Debug, Clone)]
pub struct SentryClientMinidump {
    /// Sentry project ingest key (`sentry_key`).
    pub sentry_key: String,
    /// Raw minidump upload payload bytes.
    pub payload: Vec<u8>,
}

impl Endpoint for SentryClientMinidump {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/api/2/minidump/";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://netdiskstry.baidu.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("sentry_key", &self.sentry_key);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Uploads plugin crash minidumps to Sentry
/// (`https://netdiskstry.baidu.com/api/4/minidump/`).
///
/// Configured via `plugin_crash_report_url` in `browserengine.dll`.
///
/// Ref: `browserengine.dll @ 0x180299390`.
///
/// # Responses
/// - `200`: Minidump accepted.
#[derive(Debug, Clone)]
pub struct SentryPluginMinidump {
    /// Sentry project ingest key (`sentry_key`).
    pub sentry_key: String,
    /// Raw minidump upload payload bytes.
    pub payload: Vec<u8>,
}

impl Endpoint for SentryPluginMinidump {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/api/4/minidump/";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://netdiskstry.baidu.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("sentry_key", &self.sentry_key);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/octet-stream",
            bytes: self.payload.clone(),
        })
    }
}

/// Sends a Baidu nsclick analytics tracking beacon (`https://nsclick.baidu.com/v.gif`).
///
/// Ref: `logonbd.dll @ 0x1803852d0`.
///
/// # Responses
/// - `200`: Tracking pixel accepted.
#[derive(Debug, Clone, Default)]
pub struct NsclickBeacon {
    /// Query-string analytics parameters appended to `v.gif`.
    pub params: BTreeMap<String, String>,
}

impl Endpoint for NsclickBeacon {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/v.gif";
    type Response = GenericPanResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://nsclick.baidu.com")
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.extend_map(&self.params);
        Ok(query.into_vec())
    }
}
