//! Account settings, sidebar sliders, service agreements, device feature switches, SafeBox
//! (`/sbox/*`), traffic flow quota, enterprise quota, certification/onboarding (`/api/certuser/*`),
//! AI collection (`/api/jiancang/*`), friend/group pan-codes (`/api/mg/pcode/*`), and user profile
//! endpoints.

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{AppId, GenericPanResponse};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Queries a segmented device or account feature switch (`seg`, `switch`).
///
/// Ref: `browserengine.dll @ 0x180aea7e0`.
///
/// # Responses
/// - `0`: Success - returns matching switch entries in `list`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct GetDeviceSwitch {
    /// Switch segment ID (`seg`).
    pub seg: u32,
    /// Switch bitmask or ID (`switch`).
    pub switch: u32,
}

/// Response payload for [`GetDeviceSwitch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetDeviceSwitchResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Device feature switch entries.
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for GetDeviceSwitch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/account/getdeviceswitch";
    type Response = GetDeviceSwitchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("seg", self.seg).push("switch", self.switch);
        Ok(query.into_vec())
    }
}

/// Enables or disables a segmented device or account feature switch.
///
/// Ref: `browserengine.dll @ 0x180ae9a80`.
///
/// # Responses
/// - `0`: Success - switch state updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct SetDeviceSwitch {
    /// Switch segment ID (`seg`).
    pub seg: u32,
    /// Target switch ID (`switch_on` when `enable == true`, `switch_off` when `false`).
    pub switch_id: u32,
    /// `true` sends `switch_on=<switch_id>`; `false` sends `switch_off=<switch_id>`.
    pub enable: bool,
}

/// Response payload for [`SetDeviceSwitch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SetDeviceSwitchResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for SetDeviceSwitch {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/account/setdeviceswitch";
    type Response = SetDeviceSwitchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("seg", self.seg);
        if self.enable {
            query.push("switch_on", self.switch_id);
        } else {
            query.push("switch_off", self.switch_id);
        }
        Ok(query.into_vec())
    }
}

/// Queries Enterprise Netdisk storage quota including SafeBox space (`safe_box=1`).
///
/// Ref: `browserengine.dll @ 0x180964d80, 0x180964eb0`.
///
/// # Responses
/// - `0`: Success - returns enterprise and SafeBox quota totals and usage in bytes.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct EnterpriseQuota {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Response payload for [`EnterpriseQuota`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnterpriseQuotaResponse {
    /// API status code (`0` = success).
    #[serde(default)]
    pub errno: i64,
    /// Total enterprise storage quota in bytes.
    #[serde(default)]
    pub total: Option<u64>,
    /// Used enterprise storage in bytes.
    #[serde(default)]
    pub used: Option<u64>,
    /// Total enterprise SafeBox quota in bytes.
    #[serde(default)]
    pub sbox_total: Option<u64>,
    /// Used enterprise SafeBox storage in bytes.
    #[serde(default)]
    pub sbox_used: Option<u64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for EnterpriseQuota {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/quota";
    type Response = EnterpriseQuotaResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("safe_box", 1);
        Ok(form.into_form())
    }
}

/// Queries user transfer traffic and flow quota.
///
/// Ref: `browserengine.dll @ 0x180937950`.
///
/// # Responses
/// - `0`: Success - returns traffic quota details in `data`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct FlowInfo;

/// Nested traffic quota metrics returned in [`FlowInfoResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FlowInfoData {
    /// Total allocated transfer traffic in bytes.
    #[serde(default)]
    pub total: Option<u64>,
    /// Consumed transfer traffic in bytes.
    #[serde(default)]
    pub used: Option<u64>,
    /// Remaining available transfer traffic in bytes.
    #[serde(default)]
    pub available: Option<u64>,
    /// Maximum allowable overage threshold in bytes.
    #[serde(default)]
    pub maxexceed: Option<u64>,
    /// Additional flow-quota fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`FlowInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FlowInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Traffic quota details.
    #[serde(default)]
    pub data: Option<FlowInfoData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for FlowInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/flow/info";
    type Response = FlowInfoResponse;
}

/// Queries SafeBox activation status, bound recovery contacts, and root path.
///
/// Ref: `browserengine.dll @ 0x180b54da0, 0x180b54fb0`.
///
/// # Responses
/// - `0`: Success - returns SafeBox status fields. A non-zero `init` indicates the SafeBox is activated; non-empty `mail` or `mobi` indicates a recovery contact is bound.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct SafeboxQuery;

/// Response payload for [`SafeboxQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SafeboxQueryResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// SafeBox initialization flag; non-zero means the SafeBox is activated.
    #[serde(default)]
    pub init: Option<i64>,
    /// Masked recovery email address bound to the SafeBox; non-empty means bound.
    #[serde(default)]
    pub mail: Option<String>,
    /// Masked recovery mobile phone number bound to the SafeBox; non-empty means bound.
    #[serde(default)]
    pub mobi: Option<String>,
    /// SafeBox root directory path.
    #[serde(default)]
    pub dir: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for SafeboxQuery {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/sbox/user/query";
    type Response = SafeboxQueryResponse;
}

/// Initializes a new SafeBox with an initial password (`passwd`).
///
/// Ref: `browserengine.dll @ 0x180b53610, 0x180b53a70`.
///
/// # Responses
/// - `0`: Success - SafeBox initialized.
/// - `!= 0`: Initialization failed.
#[derive(Debug, Clone)]
pub struct SafeboxInit {
    /// SafeBox password (`passwd`).
    pub passwd: String,
}

impl Endpoint for SafeboxInit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/sbox/user/init";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("passwd", &self.passwd);
        Ok(form.into_form())
    }
}

/// Locks the currently unlocked SafeBox session.
///
/// Ref: `browserengine.dll @ 0x180b54510`.
///
/// # Responses
/// - `0`: Success - SafeBox locked.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct SafeboxLock;

impl Endpoint for SafeboxLock {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/sbox/auth/lockbox";
    type Response = GenericPanResponse;
}

/// Unlocks the SafeBox using `passwd` and optional CAPTCHA or biometric verification tokens.
///
/// Ref: `browserengine.dll @ 0x180b55e90, 0x180b56930`.
///
/// # Responses
/// - `0`: Unlocked.
/// - `26`: Wrong password - check `retry` for remaining attempts.
/// - `-20`: Additional verification required.
/// - `!= 0`: Other `errno` / `error_code`: request failed.
#[derive(Debug, Clone)]
pub struct SafeboxUnlock {
    /// SafeBox password (`passwd`).
    pub passwd: String,
    /// Optional CAPTCHA text input when required.
    pub vcode_input: Option<String>,
    /// Optional CAPTCHA challenge identifier from [`crate::api::auth::GetCaptcha`].
    pub vcode_str: Option<String>,
    /// Biometric unlock flag (`bioc=1`, omitted when `false`).
    pub bioc: bool,
    /// Optional service verification token (`svcp_stk`).
    pub svcp_stk: Option<String>,
}

/// Response payload for [`SafeboxUnlock`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SafeboxUnlockResponse {
    /// API status code (`0` = unlocked, `26` = wrong password, `-20` = additional verification required).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Remaining password retry attempts when `errno` is `26`.
    #[serde(default)]
    pub retry: Option<i64>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for SafeboxUnlock {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/sbox/auth/unlockbox";
    type Response = SafeboxUnlockResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("prod", "sbox_new");
        if self.bioc {
            query.push("bioc", 1);
        }
        query.push_opt("svcp_stk", self.svcp_stk.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("passwd", &self.passwd)
            .push_opt("vcode_input", self.vcode_input.as_deref())
            .push_opt("vcode_str", self.vcode_str.as_deref());
        Ok(form.into_form())
    }
}

/// Queries user certification and real-name verification status.
///
/// Ref: `browserengine.dll @ 0x180adfdf0`.
///
/// # Responses
/// - `0`: Success - returns certification metadata in `data`.
/// - `!= 0`: Request failed.
///
/// # Example
/// ```ignore
/// let cert = client.execute(&account::CertUserGet {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct CertUserGet {}

/// Response payload for [`CertUserGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Certification status payload.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CertUserGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/certuser/get";
    type Response = CertUserGetResponse;
}

/// Fetches the user's customized sidebar slider configuration (`cate`, `fav`, `utils`).
///
/// Ref: `core.asar:renderer.js (mod 229601, o.vPn)`.
///
/// # Responses
/// - `0`: Success - returns ordered sidebar category IDs in `cate`, favorite IDs in `fav`, and utility tool keys in `utils`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct AccountGetSlider;

/// Response payload for [`AccountGetSlider`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountGetSliderResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Ordered sidebar category identifiers (`cate`).
    #[serde(default)]
    pub cate: Vec<serde_json::Value>,
    /// Ordered favorite/pinned item identifiers (`fav`).
    #[serde(default)]
    pub fav: Vec<serde_json::Value>,
    /// Ordered sidebar utility tool keys (`utils`, e.g. `"workspace"`, `"appDownload"`).
    #[serde(default)]
    pub utils: Vec<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for AccountGetSlider {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/account/getslider";
    type Response = AccountGetSliderResponse;
}

/// Sidebar slider section updated by [`AccountSetSlider`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccountSliderKind {
    /// Category list section (form field `catedata`).
    #[default]
    Cate,
    /// Favorites list section (form field `favdata`).
    Favor,
    /// Utility tools section (form field `utilsdata`).
    Utils,
}

impl AccountSliderKind {
    /// Exact form field name expected by `/api/account/setslider`.
    pub const fn form_field(self) -> &'static str {
        match self {
            Self::Cate => "catedata",
            Self::Favor => "favdata",
            Self::Utils => "utilsdata",
        }
    }
}

/// Updates one section of the user's sidebar slider configuration.
///
/// Sends `application/x-www-form-urlencoded` with one JSON-encoded field:
/// `catedata`, `favdata`, or `utilsdata`.
///
/// Ref: `core.asar:renderer.js (mod 229601, o.xAN)`.
///
/// # Responses
/// - `0`: Success - slider section updated.
/// - `!= 0`: Request failed; client reverts to the previous list.
#[derive(Debug, Clone)]
pub struct AccountSetSlider {
    /// Target sidebar section determining the form field name (`catedata`/`favdata`/`utilsdata`).
    pub kind: AccountSliderKind,
    /// Ordered section items serialized as a JSON array string.
    pub items: Vec<serde_json::Value>,
}

impl Endpoint for AccountSetSlider {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/account/setslider";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json(self.kind.form_field(), &self.items)?;
        Ok(form.into_form())
    }
}

/// Queries whether the user or enterprise has confirmed a service agreement.
///
/// Ref: `core.asar:renderer.js (mod 364042.l1); core.asar:9899.js`.
///
/// # Responses
/// - `0`: Success - check `data.is_confirm` (`false` triggers the agreement dialog).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct AgreementConfirmGet {
    /// Target user or enterprise organization ID (`ucid`).
    pub ucid: String,
    /// Agreement identifier type (`id_type`, e.g. `1` for enterprise service agreement).
    pub id_type: u32,
}

/// Nested confirmation state returned in [`AgreementConfirmGetResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgreementConfirmData {
    /// Whether the agreement has been confirmed (`is_confirm`).
    #[serde(default)]
    pub is_confirm: Option<bool>,
    /// Additional confirmation payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`AgreementConfirmGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgreementConfirmGetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Agreement confirmation payload.
    #[serde(default)]
    pub data: Option<AgreementConfirmData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for AgreementConfirmGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/agreement/confirm/get";
    type Response = AgreementConfirmGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("ucid", &self.ucid).push("id_type", self.id_type);
        Ok(query.into_vec())
    }
}

/// Records the user's or enterprise's acceptance of a service agreement.
///
/// Ref: `core.asar:renderer.js (mod 364042.hv); core.asar:9899.js`.
///
/// # Responses
/// - `0`: Success - agreement confirmation saved.
/// - `!= 0`: Request failed; check `err_msg`.
#[derive(Debug, Clone)]
pub struct AgreementConfirmSet {
    /// Target user or enterprise organization ID (`ucid`).
    pub ucid: String,
    /// Agreement identifier type (`id_type`, e.g. `1` for enterprise service agreement).
    pub id_type: u32,
}

/// Response payload for [`AgreementConfirmSet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgreementConfirmSetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional error message displayed on failure (`err_msg`).
    #[serde(default, alias = "errmsg", alias = "error_msg")]
    pub err_msg: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for AgreementConfirmSet {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/agreement/confirm/set";
    type Response = AgreementConfirmSetResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("ucid", &self.ucid).push("id_type", self.id_type);
        Ok(form.into_form())
    }
}

/// Validates an enterprise registration invitation code (`invitecode`).
///
/// Ref: `app.asar:@baidu/enterprise-components/dist/lib/main-a0MjmSqn.js`.
///
/// # Responses
/// - `0`: Valid invitation code.
/// - `3055`: Invitation code does not exist.
/// - `3056`: Campaign has ended.
/// - `3057`: Campaign has not started yet.
#[derive(Debug, Clone)]
pub struct CertUserCheckCode {
    /// Invitation code to validate (`invitecode`).
    pub invitecode: String,
    /// Optional consultation channel type (`consult_type`).
    pub consult_type: Option<String>,
}

/// Response payload for [`CertUserCheckCode`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserCheckCodeResponse {
    /// API status code (`0` = valid, `3055` = not found, `3056` = ended, `3057` = not started).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CertUserCheckCode {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/certuser/checkcode";
    type Response = CertUserCheckCodeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("invitecode", &self.invitecode)
            .push_opt("consult_type", self.consult_type.as_deref());
        Ok(query.into_vec())
    }
}

/// Reports completion of an enterprise onboarding guide task step.
///
/// Sends `cid` in the query string and a JSON body `{ "class_code", "step_no" }`.
///
/// Ref: `core.asar:renderer.js (mod 719860.J$); app.asar:@baidu/enterprise-components/dist/lib/main-a0MjmSqn.js`.
///
/// # Responses
/// - `0`: Success - step marked complete.
/// - `!= 0`: Request failed; check `show_msg`.
#[derive(Debug, Clone)]
pub struct CertUserFinishGuideTask {
    /// Enterprise organization ID (`cid`, query parameter).
    pub cid: String,
    /// Industry guide class code (`class_code`, JSON body).
    pub class_code: String,
    /// Completed onboarding step number (`step_no`, JSON body).
    pub step_no: i64,
}

/// Response payload for [`CertUserFinishGuideTask`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserFinishGuideTaskResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional user-facing message on error (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CertUserFinishGuideTask {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/certuser/finishguidetask";
    type Response = CertUserFinishGuideTaskResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "class_code": self.class_code,
            "step_no": self.step_no,
        })))
    }
}

/// Queries enterprise certification payment records (`/mid_enterprise_v2/api/certuser/getcertpay`).
///
/// Note: `ENDPOINTS_CATALOG.md` lists this path as `/api/certuser/getcertpay`; the runtime client
/// prepends `/mid_enterprise_v2` and attaches `app_id=24029990` and `cid`.
///
/// Ref: `core.asar:renderer.js (mod 926982.p5, mod 364042.ic)`.
///
/// # Responses
/// - `0`: Success - returns certification payment entries in `data`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct CertUserGetCertPay {
    /// Optional enterprise organization ID (`cid`).
    pub cid: Option<String>,
}

/// Certification payment entry returned in [`CertUserGetCertPayResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserCertPayItem {
    /// Validity timestamp returned by the server (`vaildTime`, preserving server spelling).
    #[serde(default, rename = "vaildTime")]
    pub vaild_time: Option<serde_json::Value>,
    /// Additional payment record fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`CertUserGetCertPay`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserGetCertPayResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Certification payment entries.
    #[serde(default)]
    pub data: Vec<CertUserCertPayItem>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CertUserGetCertPay {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/certuser/getcertpay";
    type Response = CertUserGetCertPayResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push_opt("cid", self.cid.as_deref());
        Ok(query.into_vec())
    }
}

/// Fetches the hierarchical industry classification tree for enterprise registration.
///
/// Ref: `app.asar:@baidu/enterprise-components/dist/lib/main-a0MjmSqn.js`.
///
/// # Responses
/// - `0`: Success - returns the classification tree rooted at `data.children`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct CertUserGetClassTable {
    /// Whether to return all nodes (`all`, desktop caller sends `0`).
    pub all: u8,
    /// Whether to include classification codes (`code`, desktop caller sends `1`).
    pub code: u8,
}

impl Default for CertUserGetClassTable {
    fn default() -> Self {
        Self { all: 0, code: 1 }
    }
}

/// Node in the industry classification tree returned by [`CertUserGetClassTable`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserClassTableNode {
    /// Display name of the industry category (`name`).
    #[serde(default)]
    pub name: Option<String>,
    /// Industry classification code (`code`).
    #[serde(default)]
    pub code: Option<serde_json::Value>,
    /// Nested sub-categories (`children`).
    #[serde(default)]
    pub children: Vec<CertUserClassTableNode>,
    /// Additional node fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`CertUserGetClassTable`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserGetClassTableResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Root classification tree node containing top-level `children`.
    #[serde(default)]
    pub data: Option<CertUserClassTableNode>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CertUserGetClassTable {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/certuser/getclasstable";
    type Response = CertUserGetClassTableResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("all", self.all).push("code", self.code);
        Ok(query.into_vec())
    }
}

/// Queries the WeChat service-consultation QR code URL for an enterprise (`querycode`).
///
/// Note: `ENDPOINTS_CATALOG.md` lists this path as `/api/certuser/querycode`; the runtime client
/// prepends `/mid_enterprise_v2` and attaches `app_id=24029990` and `cid`.
///
/// Ref: `core.asar:renderer.js (mod 926982.f6, mod 364042.hp)`.
///
/// # Responses
/// - `0`: Success - returns `data.weixin_qrcode`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct CertUserQueryCode {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Nested QR code payload returned in [`CertUserQueryCodeResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserQueryCodeData {
    /// HTTPS URL of the WeChat consultation QR code image (`weixin_qrcode`).
    #[serde(default)]
    pub weixin_qrcode: Option<String>,
    /// Additional QR code fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`CertUserQueryCode`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserQueryCodeResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Query code payload containing `weixin_qrcode`.
    #[serde(default)]
    pub data: Option<CertUserQueryCodeData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CertUserQueryCode {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/certuser/querycode";
    type Response = CertUserQueryCodeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Registers a new enterprise space (`/api/certuser/register`).
///
/// Sends `application/x-www-form-urlencoded` form fields merged with server-configured
/// `TeamCreateForm` values (`extra_fields`).
///
/// Ref: `app.asar:@baidu/enterprise-components/dist/lib/main-a0MjmSqn.js`.
///
/// # Responses
/// - `0`: Enterprise registered successfully.
/// - `3020`: Company name already exists.
/// - `3033`: User already owns an enterprise space.
/// - `3072` / `13090`: Invalid verification code.
/// - `3088` / `86124`: Registration failed.
/// - `13091`: Verification code expired.
/// - `13092`: Verification code delivery failed.
/// - `13093`: SMS rate-limited.
/// - `13094`: Verification code fetch failed.
#[derive(Debug, Clone)]
pub struct CertUserRegister {
    /// Registration request source identifier (`req_source`).
    pub req_source: String,
    /// Enterprise product type (`product_type`, client sends `1`).
    pub product_type: u32,
    /// Optional enterprise/company name (`company_name`).
    pub company_name: Option<String>,
    /// Optional operator phone number (`op_telephone`).
    pub op_telephone: Option<String>,
    /// Optional SMS verification code (`verify_code`).
    pub verify_code: Option<String>,
    /// Optional team size/scale value (`scale`).
    pub scale: Option<String>,
    /// Optional industry classification code (`class`).
    pub class: Option<String>,
    /// Optional invitation or consultation source code (`invitecode`).
    pub invitecode: Option<String>,
    /// Optional SNS identifier (`snsid`).
    pub snsid: Option<String>,
    /// Optional phone origin tag (`phone_from`, e.g. `"consult_record"` or `"user_profile"`).
    pub phone_from: Option<String>,
    /// Additional dynamic form fields returned by the remote form configuration.
    pub extra_fields: BTreeMap<String, String>,
}

/// Response payload for [`CertUserRegister`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserRegisterResponse {
    /// API status code (`0` = success; see [`CertUserRegister`] docs for known codes).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional user-facing error message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Optional registration result payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CertUserRegister {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/certuser/register";
    type Response = CertUserRegisterResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.extend_map(&self.extra_fields);
        form.push_opt("company_name", self.company_name.as_deref())
            .push_opt("op_telephone", self.op_telephone.as_deref())
            .push_opt("verify_code", self.verify_code.as_deref())
            .push_opt("scale", self.scale.as_deref())
            .push_opt("class", self.class.as_deref())
            .push_opt("invitecode", self.invitecode.as_deref())
            .push_opt("snsid", self.snsid.as_deref())
            .push_opt("phone_from", self.phone_from.as_deref())
            .push("req_source", &self.req_source)
            .push("product_type", self.product_type);
        Ok(form.into_form())
    }
}

/// Extends or triggers renewal state for an expired enterprise certification.
///
/// Ref: `core.asar:renderer.js (mod 827167.Q5, mod 606940.Hn); core.asar:9899.js`.
///
/// # Responses
/// - `0`: Success - renewal period extended / acknowledged.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct CertUserRenewal;

impl Endpoint for CertUserRenewal {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/certuser/renewal";
    type Response = GenericPanResponse;
}

/// Updates certification popup dismissal or display state on the server.
///
/// The desktop wrapper forwards an opaque parameter map via query string.
///
/// Ref: `core.asar:renderer.js (mod 827167.$u, mod 606940.HB); core.asar:9899.js`.
///
/// # Responses
/// - `0`: Success - popup state updated.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct CertUserSetPopup {
    /// Popup state query parameters forwarded verbatim from the header UI event.
    pub params: BTreeMap<String, String>,
}

impl Endpoint for CertUserSetPopup {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/certuser/setpopup";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.extend_map(&self.params);
        Ok(query.into_vec())
    }
}

/// Switches the active industry scenario for enterprise onboarding guide tasks.
///
/// Sends `cid` and `class_code` in the query string with an empty `POST` body.
///
/// Ref: `app.asar:@baidu/enterprise-components/dist/lib/main-a0MjmSqn.js`.
///
/// # Responses
/// - `0`: Success - onboarding guide class switched.
/// - `!= 0`: Request failed; check `show_msg`.
#[derive(Debug, Clone)]
pub struct CertUserSwitchGuideClass {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target industry guide class code (`class_code`).
    pub class_code: String,
}

/// Response payload for [`CertUserSwitchGuideClass`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserSwitchGuideClassResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional user-facing message on error (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CertUserSwitchGuideClass {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/certuser/switchguideclass";
    type Response = CertUserSwitchGuideClassResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("class_code", &self.class_code);
        Ok(query.into_vec())
    }
}

/// Metadata object describing a collected link in `/api/jiancang/apply` and `/api/jiancang/query`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JiancangMetaInfo {
    /// Title of the collected item (`title`).
    #[serde(default)]
    pub title: Option<String>,
    /// Source URL (`link`).
    #[serde(default)]
    pub link: Option<String>,
    /// Creation timestamp (`ctime`).
    #[serde(default)]
    pub ctime: Option<serde_json::Value>,
    /// Author or publisher name (`author`).
    #[serde(default)]
    pub author: Option<String>,
    /// Content category (`category`).
    #[serde(default)]
    pub category: Option<serde_json::Value>,
    /// Additional metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Submits a URL to the AI Collection (`jiancang`) service.
///
/// Ref: `core.asar:renderer.js (mod 167121.Db, o.Z86); core.asar:239.js`.
///
/// # Responses
/// - `0`: Success - returns the created task `sk_id` and `meta_info` in `data`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct JiancangApply {
    /// Target URL to collect (`link`).
    pub link: String,
}

/// Nested payload returned in [`JiancangApplyResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JiancangApplyData {
    /// Collection task identifier (`sk_id`).
    #[serde(default)]
    pub sk_id: Option<String>,
    /// Parsed metadata for the submitted URL (`meta_info`).
    #[serde(default)]
    pub meta_info: Option<JiancangMetaInfo>,
    /// Additional apply payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`JiancangApply`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JiancangApplyResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Collection task result payload.
    #[serde(default)]
    pub data: Option<JiancangApplyData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for JiancangApply {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/jiancang/apply";
    type Response = JiancangApplyResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("link", &self.link);
        Ok(form.into_form())
    }
}

/// Checks whether a URL is valid and eligible for AI Collection (`jiancang`).
///
/// Ref: `core.asar:renderer.js (mod 167121.CU, o.$H5); core.asar:239.js`.
///
/// # Responses
/// - `0`: Success - `data.status == 0` means the URL is valid; non-zero indicates invalid/expired.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct JiancangCheck {
    /// Target URL to validate (`link`).
    pub link: String,
}

/// Nested check result returned in [`JiancangCheckResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JiancangCheckData {
    /// Validation status (`0` = valid link; non-zero = invalid/incomplete/expired).
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional check result fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`JiancangCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JiancangCheckResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Link validation result payload.
    #[serde(default)]
    pub data: Option<JiancangCheckData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for JiancangCheck {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/jiancang/check";
    type Response = JiancangCheckResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("link", &self.link);
        Ok(form.into_form())
    }
}

/// Queries the current user's AI Collection (`jiancang`) permission and remaining quota.
///
/// Ref: `core.asar:renderer.js (mod 167121.fh, o.Lrf); core.asar:239.js`.
///
/// # Responses
/// - `0`: Success - returns `allow` and remaining `times` in `data`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct JiancangPermissions {
    /// Whether detailed quota information is requested (`need`, client defaults to `1`).
    pub need: u32,
}

impl Default for JiancangPermissions {
    fn default() -> Self {
        Self { need: 1 }
    }
}

/// Nested permissions payload returned in [`JiancangPermissionsResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JiancangPermissionsData {
    /// Whether the user is allowed to use AI Collection (`allow`).
    #[serde(default)]
    pub allow: Option<bool>,
    /// Remaining AI Collection quota count (`times`).
    #[serde(default)]
    pub times: Option<i64>,
    /// Additional permissions fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`JiancangPermissions`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JiancangPermissionsResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Permissions and remaining quota payload.
    #[serde(default)]
    pub data: Option<JiancangPermissionsData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for JiancangPermissions {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/jiancang/permissions";
    type Response = JiancangPermissionsResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("need", self.need);
        Ok(form.into_form())
    }
}

/// Terminal task status codes returned by `/api/jiancang/query`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum JiancangTaskStatus {
    /// Quota or size limit exceeded (`1`).
    #[default]
    Exceed = 1,
    /// Collection completed successfully (`2`).
    Success = 2,
    /// Collection failed (`3`).
    Failed = 3,
    /// Task deleted (`4`).
    Delete = 4,
}

/// Task status item returned in [`JiancangQueryData::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JiancangTaskItem {
    /// Collection task identifier (`sk_id`).
    #[serde(default)]
    pub sk_id: Option<String>,
    /// Parsed metadata for the collected URL (`meta_info`).
    #[serde(default)]
    pub meta_info: Option<JiancangMetaInfo>,
    /// Whether processing has finished (`false` = pending).
    #[serde(default)]
    pub finish: Option<bool>,
    /// Terminal task status (`1` = exceed, `2` = success, `3` = failed, `4` = delete).
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional task fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries status and remaining quota for an AI Collection (`jiancang`) task.
///
/// Ref: `core.asar:renderer.js (mod 167121.zJ, o.dwR); core.asar:6472060`.
///
/// # Responses
/// - `0`: Success - returns task entries in `data.data` and remaining quota in `data.residue_times`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct JiancangQuery {
    /// Collection task identifier (`sk_id`).
    pub sk_id: String,
}

/// Nested query payload returned in [`JiancangQueryResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JiancangQueryData {
    /// Matching collection task status items (`data`).
    #[serde(default)]
    pub data: Vec<JiancangTaskItem>,
    /// Remaining AI Collection quota count (`residue_times`).
    #[serde(default)]
    pub residue_times: Option<i64>,
    /// Additional query payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`JiancangQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JiancangQueryResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Task status list and remaining quota payload.
    #[serde(default)]
    pub data: Option<JiancangQueryData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for JiancangQuery {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/jiancang/query";
    type Response = JiancangQueryResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("sk_id", &self.sk_id);
        Ok(form.into_form())
    }
}

/// Resolves a friend/group pan-code (`pcode`) or legacy group QR invite (`/api/mg/pcode/get`).
///
/// Two flows share this endpoint:
/// - Pan-code flow: pass `pcode` (omit `scene`).
/// - Legacy group QR flow: pass `scene=1`, `gid`, `invite_uk`, `invite_time`, and `sign`.
///
/// Ref: `app.asar:@baidu/disk-im-c/components/addFriendDialog/panCode.js; service.js; core.asar:renderer.js`.
///
/// # Responses
/// - `0`: Success - check `data.mg_type` (`1` = friend with `data.creater_info`, `101` = group with `data.group_info`).
/// - `106`: Pan-code is invalid or does not exist.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct PcodeGet {
    /// Magic-code application ID (`mg_appid`, client sends `10010`).
    pub mg_appid: u32,
    /// Magic-code access key (`mg_ak`, client sends `"pc_mbox"`).
    pub mg_ak: String,
    /// Optional pan-code string to resolve (`pcode`).
    pub pcode: Option<String>,
    /// Optional lookup scene (`scene=1` for legacy group QR flow).
    pub scene: Option<u32>,
    /// Optional legacy group ID (`gid`).
    pub gid: Option<String>,
    /// Optional inviter user key (`invite_uk`).
    pub invite_uk: Option<String>,
    /// Optional invitation timestamp (`invite_time`).
    pub invite_time: Option<String>,
    /// Optional invitation hex signature (`sign`).
    pub sign: Option<String>,
}

impl Default for PcodeGet {
    fn default() -> Self {
        Self {
            mg_appid: 10010,
            mg_ak: "pc_mbox".to_owned(),
            pcode: None,
            scene: None,
            gid: None,
            invite_uk: None,
            invite_time: None,
            sign: None,
        }
    }
}

/// Creator metadata returned for friend pan-codes (`mg_type == 1`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcodeCreatorInfo {
    /// Creator user key (`uk`, may exceed JS safe integer range).
    #[serde(default)]
    pub uk: Option<serde_json::Value>,
    /// Additional creator fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Group avatar entry inside [`PcodeGroupInfo::photo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcodeGroupPhoto {
    /// Member user key (`uk`).
    #[serde(default)]
    pub uk: Option<serde_json::Value>,
    /// Member username (`uname`).
    #[serde(default)]
    pub uname: Option<String>,
    /// Member avatar image URL (`photo`).
    #[serde(default)]
    pub photo: Option<String>,
    /// Additional avatar fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Group metadata returned for group pan-codes (`mg_type == 101`) or legacy group QRs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcodeGroupInfo {
    /// Internal group identifier (`gid`).
    #[serde(default)]
    pub gid: Option<serde_json::Value>,
    /// Public group number (`group_id`).
    #[serde(default)]
    pub group_id: Option<serde_json::Value>,
    /// Group display name (`gname`).
    #[serde(default)]
    pub gname: Option<String>,
    /// Member avatar entries (`photo`).
    #[serde(default)]
    pub photo: Vec<PcodeGroupPhoto>,
    /// Pre-join invitation signature (`sign`).
    #[serde(default)]
    pub sign: Option<String>,
    /// Inviter user key (`invite_uk`).
    #[serde(default)]
    pub invite_uk: Option<serde_json::Value>,
    /// Invitation timestamp (`invite_time`).
    #[serde(default)]
    pub invite_time: Option<serde_json::Value>,
    /// Whether the current user has already joined (`0` or `1`).
    #[serde(default)]
    pub is_join: Option<serde_json::Value>,
    /// Group status code (`2` = dismissed, `3` = violation, `4` = frozen check).
    #[serde(default)]
    pub status: Option<serde_json::Value>,
    /// Current group member count (`user_count`).
    #[serde(default)]
    pub user_count: Option<serde_json::Value>,
    /// Maximum group member capacity (`max_count`).
    #[serde(default)]
    pub max_count: Option<serde_json::Value>,
    /// Auto-create / fission group flag (`auto_create`).
    #[serde(default)]
    pub auto_create: Option<serde_json::Value>,
    /// Whether the member is frozen (`is_frozen_member`).
    #[serde(default)]
    pub is_frozen_member: Option<serde_json::Value>,
    /// Additional group fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Nested payload returned in [`PcodeGetResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcodeGetData {
    /// Pan-code business type (`1` = friend, `101` = group; may be int or decimal string).
    #[serde(default)]
    pub mg_type: Option<serde_json::Value>,
    /// Friend pan-code creator info (`creater_info`, preserving server spelling).
    #[serde(default)]
    pub creater_info: Option<PcodeCreatorInfo>,
    /// Group pan-code metadata (`group_info`).
    #[serde(default)]
    pub group_info: Option<PcodeGroupInfo>,
    /// Additional pan-code payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`PcodeGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcodeGetResponse {
    /// API status code (`0` = success, `106` = invalid or missing pan-code).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Resolved pan-code payload.
    #[serde(default)]
    pub data: Option<PcodeGetData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for PcodeGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/mg/pcode/get";
    type Response = PcodeGetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("mg_appid", self.mg_appid)
            .push("mg_ak", &self.mg_ak)
            .push_opt("pcode", self.pcode.as_deref())
            .push_opt("scene", self.scene)
            .push_opt("gid", self.gid.as_deref())
            .push_opt("invite_uk", self.invite_uk.as_deref())
            .push_opt("invite_time", self.invite_time.as_deref())
            .push_opt("sign", self.sign.as_deref());
        Ok(query.into_vec())
    }
}

/// Generates or retrieves the current user's shareable friend pan-code message.
///
/// Ref: `app.asar:@baidu/disk-im-c/components/addFriendDialog/service.js; controller.js`.
///
/// # Responses
/// - `0`: Success - returns shareable message text in `data.msg`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct PcodeSet {
    /// Magic-code application ID (`mg_appid`, client sends `10010`).
    pub mg_appid: u32,
    /// Magic-code access key (`mg_ak`, client sends `"pc_mbox"`).
    pub mg_ak: String,
    /// Magic-code type (`mg_type`, client sends `1` for friend card).
    pub mg_type: u32,
    /// Payload flag (`pdata`, client sends `1`).
    pub pdata: u32,
    /// Include user key flag (`need_uk`, client sends `1`).
    pub need_uk: u32,
    /// Payload format (`pdata_format`, client sends `"schema"`).
    pub pdata_format: String,
}

impl Default for PcodeSet {
    fn default() -> Self {
        Self {
            mg_appid: 10010,
            mg_ak: "pc_mbox".to_owned(),
            mg_type: 1,
            pdata: 1,
            need_uk: 1,
            pdata_format: "schema".to_owned(),
        }
    }
}

/// Nested payload returned in [`PcodeSetResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcodeSetData {
    /// Shareable pan-code message text (`msg`).
    #[serde(default)]
    pub msg: Option<String>,
    /// Additional pan-code fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`PcodeSet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PcodeSetResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Generated pan-code payload.
    #[serde(default)]
    pub data: Option<PcodeSetData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for PcodeSet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/mg/pcode/set";
    type Response = PcodeSetResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("mg_appid", self.mg_appid)
            .push("mg_ak", &self.mg_ak)
            .push("mg_type", self.mg_type)
            .push("pdata", self.pdata)
            .push("need_uk", self.need_uk)
            .push("pdata_format", &self.pdata_format);
        Ok(query.into_vec())
    }
}

/// Queries profile and optional relation/board info for one or more users by `uk`.
///
/// The `disk-im-c` module calls this via HTTP `GET` (`fetchGet`) with query parameters; `core.asar`
/// module `504128` also invokes the same path with `need_boardinfo=1` via `$fetch.post` form body.
///
/// Ref: `app.asar:@baidu/disk-im-c/components/addFriendDialog/panCode.js; core.asar:renderer.js (mod 504128, o._yx)`.
///
/// # Responses
/// - `0`: Success - returns matching profile objects in root-level `records`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct UserGetInfo {
    /// Target user keys serialized as a JSON array in `user_list` (e.g. `["12345"]`).
    pub user_list: Vec<String>,
    /// Optional flag to include follow/block relation fields (`need_relation`, `0` or `1`).
    pub need_relation: Option<u8>,
    /// Optional flag to include self-profile details (`need_selfinfo`, `0` or `1`).
    pub need_selfinfo: Option<u8>,
    /// Optional flag to include board metadata (`need_boardinfo`, `0` or `1`).
    pub need_boardinfo: Option<u8>,
    /// Optional flag to include secret/private profile fields (`need_secret_info`, `0` or `1`).
    pub need_secret_info: Option<u8>,
}

/// User profile record returned in [`UserGetInfoResponse::records`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserInfoRecord {
    /// User key (`uk`, may exceed JS safe integer range).
    #[serde(default)]
    pub uk: Option<serde_json::Value>,
    /// Baidu account username (`uname`).
    #[serde(default)]
    pub uname: Option<String>,
    /// User nickname (`nick_name`).
    #[serde(default)]
    pub nick_name: Option<String>,
    /// Preferred display name (`display_name`).
    #[serde(default)]
    pub display_name: Option<String>,
    /// Fallback priority display name (`priority_name`).
    #[serde(default)]
    pub priority_name: Option<String>,
    /// Avatar image URL (`avatar_url`).
    #[serde(default)]
    pub avatar_url: Option<String>,
    /// Friend/follow relation flag (`"1"` or `1` means friend).
    #[serde(default)]
    pub follow_flag: Option<serde_json::Value>,
    /// Blacklist relation flag (`"1"` or `1` means blocked).
    #[serde(default)]
    pub black_flag: Option<serde_json::Value>,
    /// Optional board metadata returned when `need_boardinfo=1`.
    #[serde(default)]
    pub board_info: Option<serde_json::Value>,
    /// Additional user profile fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`UserGetInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserGetInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Root-level list of user profile records (`records`).
    #[serde(default)]
    pub records: Vec<UserInfoRecord>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for UserGetInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/user/getinfo";
    type Response = UserGetInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push_json("user_list", &self.user_list)?
            .push_opt("need_relation", self.need_relation)
            .push_opt("need_selfinfo", self.need_selfinfo)
            .push_opt("need_boardinfo", self.need_boardinfo)
            .push_opt("need_secret_info", self.need_secret_info);
        Ok(query.into_vec())
    }
}

/// Checks whether the current user belongs to a targeted feature-rollout crowd.
///
/// Ref: `core.asar:renderer.js (mod 229601.c9, o.pxg); core.asar:2842.js`.
///
/// # Responses
/// - `0`: Success - `is_hit == 1` (or `data.is_hit == 1`) indicates the user is in the crowd.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct UserIsHitCrowd {
    /// Target experiment/crowd business type (`bizType`, e.g. `"un180usebackup"`).
    pub biz_type: String,
}

/// Optional nested payload returned in [`UserIsHitCrowdResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserIsHitCrowdData {
    /// Crowd hit flag (`1` = hit, `0` = not hit; JSON key `isHit`).
    #[serde(default, rename = "isHit")]
    pub is_hit: Option<i64>,
    /// Additional crowd payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`UserIsHitCrowd`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserIsHitCrowdResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Top-level crowd hit flag (`1` = hit, `0` = not hit; JSON key `isHit`).
    #[serde(default, rename = "isHit")]
    pub is_hit: Option<i64>,
    /// Optional nested crowd payload when `isHit` is wrapped in `data`.
    #[serde(default)]
    pub data: Option<UserIsHitCrowdData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for UserIsHitCrowd {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/user/isHitCrowd";
    type Response = UserIsHitCrowdResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("bizType", &self.biz_type);
        Ok(query.into_vec())
    }
}

/// Queries whether the current user is eligible for the feedback/rating prompt audience.
///
/// Ref: `core.asar:renderer.js (mod 229601.tx, o.ujX)`.
///
/// # Responses
/// - `0`: Success - check `enable` (`true` enables the feedback guide prompt).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct UserCenterScoreAudiencesStatus;

/// Response payload for [`UserCenterScoreAudiencesStatus`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserCenterScoreAudiencesStatusResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Whether the score/feedback prompt audience is enabled (`enable`).
    #[serde(default)]
    pub enable: Option<bool>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for UserCenterScoreAudiencesStatus {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/usercenter/scoreaudiencesstatus";
    type Response = UserCenterScoreAudiencesStatusResponse;
}

/// Fetches preset onboarding guide files for an enterprise certification class (`/api/certuser/getguidepresetfile`).
///
/// Ref: `core.asar:renderer.js @ 8397659 (mod 719860)`.
///
/// # Responses
///
/// - `0`: Success - returns preset file metadata in `data`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`CertUserRestoreGuidePresetFile`]
/// - [`CertUserGetGuideTask`]
#[derive(Debug, Clone, Default)]
pub struct CertUserGetGuidePresetFile {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Enterprise certification class code (`class_code`).
    pub class_code: String,
    /// Optional onboarding step number (`step_no`).
    pub step_no: Option<u32>,
}

/// Response payload for [`CertUserGetGuidePresetFile`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserGetGuidePresetFileResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Preset guide file payload (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CertUserGetGuidePresetFile {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/certuser/getguidepresetfile";
    type Response = CertUserGetGuidePresetFileResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("class_code", &self.class_code)
            .push_opt("step_no", self.step_no);
        Ok(query.into_vec())
    }
}

/// Restores preset onboarding guide files for an enterprise certification class (`/api/certuser/restoreguidepresetfile`).
///
/// Ref: `core.asar:renderer.js @ 8397804 (mod 719860)`.
///
/// # Responses
///
/// - `0`: Success - preset files restored.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`CertUserGetGuidePresetFile`]
/// - [`CertUserFinishGuideTask`]
#[derive(Debug, Clone, Default)]
pub struct CertUserRestoreGuidePresetFile {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Enterprise certification class code (`class_code`).
    pub class_code: String,
    /// Optional onboarding step number (`step_no`).
    pub step_no: Option<u32>,
}

impl Endpoint for CertUserRestoreGuidePresetFile {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/certuser/restoreguidepresetfile";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("class_code", &self.class_code)
            .push_opt("step_no", self.step_no);
        Ok(query.into_vec())
    }
}

/// Queries enterprise onboarding guide task progress (`/api/certuser/getguidetask`).
///
/// Ref: `core.asar:renderer.js @ 8397966 (mod 719860)`.
///
/// # Responses
///
/// - `0`: Success - returns onboarding guide tasks in `data`.
/// - `!= 0`: Request failed.
///
/// # See also
/// - [`CertUserFinishGuideTask`]
/// - [`CertUserGetGuidePresetFile`]
#[derive(Debug, Clone, Default)]
pub struct CertUserGetGuideTask {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
}

/// Response payload for [`CertUserGetGuideTask`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CertUserGetGuideTaskResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Array or payload of guide tasks (`data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for CertUserGetGuideTask {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/certuser/getguidetask";
    type Response = CertUserGetGuideTaskResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("cid", &self.cid);
        Ok(query.into_vec())
    }
}
