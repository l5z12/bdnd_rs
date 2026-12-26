//! Authentication, Passport QR login, `STOKEN` exchange, and post-login session bootstrap.
//!
//! # Workflow: QR Code Login & Session Bootstrap
//!
//! Full 7-step startup flow from unauthenticated client to a signed [`crate::session::SessionState`].
//!
//! 1. **Request QR Channel** ([`GetQrCode`]): Render `imgurl` as QR code and keep `sign` as QR `channel_id`. Produces: `qr_sign`.
//! 2. **Long-Poll Scan Confirmation** ([`UnicastPoll`]): Poll until `channel_v` confirms and returns the login ticket `v`. Produces: `bduss_ticket`.
//! 3. **Exchange Ticket for Passport Tokens** ([`BdussLogin`]): Obtain `BDUSS`, `ptoken`, and `PASS_STOKEN`. Produces: `bduss`, `ptoken`.
//! 4. **Exchange for Netdisk STOKEN** ([`PassportAuth`]): Sign form body with `passport_sig` MD5 to receive product-scoped `STOKEN`. Produces: `stoken`.
//! 5. **Fetch uk & bdstoken** ([`LoginStatus`]): Call `/api/account/uinfo` and `/api/loginStatus` with `BDUSS`+`STOKEN` cookies. Produces: `uk`, `bdstoken`.
//! 6. **Fetch uinfo & Decrypt sign_key** ([`ReportUser`]): Base64-decode `uinfo` and RC4-decrypt with `str(uk)` to obtain `sign_key`. Produces: `sign_key`.
//! 7. **Query Membership Tier** ([`crate::api::tickets::MembershipUserQuery`]): Compute `vip` (`0`/`1`/`2`) and `vip_level` for the common query suffix. Produces: `vip`, `vip_level`.

use crate::crypto::compute_passport_sig;
use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{
    BinaryStreamResponse, GenericPanResponse, deserialize_i64_or_string,
    deserialize_opt_i64_or_string, deserialize_opt_u64_or_string, deserialize_string_or_null,
    deserialize_u64_or_string_or_null,
};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

/// Request a Passport QR login image URL and channel sign.
///
/// Render `imgurl` as a QR code and pass `sign` to [`UnicastPoll`].
///
/// Ref: `logonbd.dll @ 0x180377e60`.
///
/// # Responses
///
/// - `0`: Success - returns `imgurl` and `sign`.
///
/// # Example
/// ```ignore
/// let qr = client.execute(&auth::GetQrCode).await?;
/// ```
///
/// # See also
/// - [`UnicastPoll`]
#[derive(Debug, Clone, Default)]
pub struct GetQrCode;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetQrCodeResponse {
    /// Passport status code (`0` = QR channel allocated).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// HTTPS URL (or scheme-relative URL) of the scannable QR code PNG image.
    #[serde(default)]
    pub imgurl: String,
    /// Channel ID (`sign`) passed to [`UnicastPoll`].
    #[serde(default)]
    pub sign: String,
}

impl Endpoint for GetQrCode {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v2/api/getqrcode";
    type Response = GetQrCodeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("lp", "pc")
            .push("tpl", "netdisk")
            .push("client", "windows")
            .push("clientfrom", "winsdk")
            .push("callback", "");
        Ok(query.into_vec())
    }
}

/// Long-poll Passport channel until the QR code is scanned and confirmed.
///
/// Keep polling until `channel_v` contains the confirmed login ticket `v`,
/// then pass it to [`BdussLogin`].
///
/// Ref: `logonbd.dll @ 0x1803788f0`.
///
/// # Responses
///
/// - `0`: Channel update received - inspect inner `channel_v` JSON `status`: `1` = scanned (keep polling), `0` with non-empty `v` = confirmed ticket, `2` = expired/cancelled.
/// - `1`: Long-poll timeout - keep polling immediately.
///
/// # Example
/// ```ignore
/// let poll = client.execute(&auth::UnicastPoll { channel_id: qr.sign }).await?;
/// ```
///
/// # See also
/// - [`GetQrCode`]
/// - [`BdussLogin`]
#[derive(Debug, Clone)]
pub struct UnicastPoll {
    /// Channel sign returned by [`GetQrCode`].
    pub channel_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UnicastPollResponse {
    /// Poll status code (`0` = event received, `1` = long-poll timeout - retry immediately, `2` = expired).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Echoed QR channel sign (`channel_id`).
    #[serde(default)]
    pub channel_id: String,
    /// JSON-encoded string containing `status` and `v` (`bduss` ticket) once confirmed.
    #[serde(default)]
    pub channel_v: Option<String>,
}

impl Endpoint for UnicastPoll {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/channel/unicast";
    type Response = UnicastPollResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("channel_id", &self.channel_id)
            .push("tpl", "netdisk")
            .push("apiver", "v3")
            .push("client", "windows")
            .push("clientfrom", "winsdk")
            .push("callback", "");
        Ok(query.into_vec())
    }
}

/// Exchange confirmed QR login ticket for `BDUSS`, `ptoken`, and `PASS_STOKEN`.
///
/// Ref: `logonbd.dll @ 0x1803792e0`.
///
/// # Responses
///
/// - `0` or `110000`: Success - returns credentials inside the nested `res` JSON object
///   (`bduss`, `ptoken`, `stoken_list.netdisk`, `stoken`, `uid`, `uname`, `displayname`),
///   or at the top level on legacy responses (`logonbd.dll @ 0x1803792e0, 0x180345430, 0x180367af0`).
///
/// # Example
/// ```ignore
/// let creds = client.execute(&auth::BdussLogin { bduss: ticket }).await?;
/// ```
///
/// # See also
/// - [`PassportAuth`]
#[derive(Debug, Clone)]
pub struct BdussLogin {
    /// Confirmed login ticket `v` from [`UnicastPoll`].
    pub bduss: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BdussLoginResponse {
    /// Passport status code (`0`, `110000`, or absent = login succeeded; accepts integer or numeric string).
    #[serde(default, deserialize_with = "deserialize_opt_i64_or_string")]
    pub errno: Option<i64>,
    /// Primary Baidu session cookie (`BDUSS`).
    #[serde(default)]
    pub bduss: String,
    /// Passport token (`ptoken`) required for [`PassportAuth`] product `STOKEN` exchange.
    #[serde(default)]
    pub ptoken: String,
    /// Passport-scoped `STOKEN` (`PASS_STOKEN`, distinct from Netdisk `STOKEN`).
    #[serde(default)]
    pub stoken: String,
    /// Map of product template name (e.g. `"netdisk"`) to product-scoped `STOKEN` value when returned at the top level.
    #[serde(default)]
    pub stoken_list: HashMap<String, String>,
    /// Stringified Baidu user ID (`uid`).
    #[serde(default)]
    pub uid: String,
    /// Baidu account username (`username`).
    #[serde(default)]
    pub username: String,
    /// Optional error message returned when `errno != 0` (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Nested JSON response payload (`res`) containing `bduss`, `ptoken`, `stoken_list`, `stoken`, `uid`, and `uname`.
    #[serde(default)]
    pub res: Option<serde_json::Value>,
}

impl BdussLoginResponse {
    /// Returns `true` when `errno` indicates success (`0`, `110000`, or absent).
    ///
    /// Ref: `logonbd.dll @ 0x180345430`.
    pub fn is_ok(&self) -> bool {
        matches!(self.errno.unwrap_or(0), 0 | 110000)
    }

    fn res_object(&self) -> Option<Cow<'_, serde_json::Map<String, serde_json::Value>>> {
        match self.res.as_ref()? {
            serde_json::Value::Object(map) => Some(Cow::Borrowed(map)),
            serde_json::Value::String(raw) => {
                match serde_json::from_str::<serde_json::Value>(raw).ok()? {
                    serde_json::Value::Object(map) => Some(Cow::Owned(map)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn res_non_empty_str(&self, key: &str) -> Option<String> {
        self.res_object()?
            .get(key)
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }

    /// Extract non-empty `bduss` from `res.bduss`, falling back to top-level `bduss`.
    pub fn effective_bduss(&self) -> Option<String> {
        self.res_non_empty_str("bduss")
            .or_else(|| (!self.bduss.is_empty()).then(|| self.bduss.clone()))
    }

    /// Extract non-empty `ptoken` from `res.ptoken`, falling back to top-level `ptoken`.
    pub fn effective_ptoken(&self) -> Option<String> {
        self.res_non_empty_str("ptoken")
            .or_else(|| (!self.ptoken.is_empty()).then(|| self.ptoken.clone()))
    }

    /// Extract non-empty product-scoped `stoken` for `tpl` from `res.stoken_list[tpl]`
    /// (object or JSON-encoded string), falling back to top-level `stoken_list[tpl]`.
    ///
    /// Ref: `logonbd.dll @ 0x180367af0`.
    pub fn effective_stoken_for(&self, tpl: &str) -> Option<String> {
        if let Some(res) = self.res_object()
            && let Some(val) = res.get("stoken_list")
        {
            match val {
                serde_json::Value::Object(map) => {
                    if let Some(s) = map
                        .get(tpl)
                        .and_then(serde_json::Value::as_str)
                        .filter(|s| !s.is_empty())
                    {
                        return Some(s.to_owned());
                    }
                }
                serde_json::Value::String(raw) => {
                    if let Ok(serde_json::Value::Object(map)) =
                        serde_json::from_str::<serde_json::Value>(raw)
                        && let Some(s) = map
                            .get(tpl)
                            .and_then(serde_json::Value::as_str)
                            .filter(|s| !s.is_empty())
                    {
                        return Some(s.to_owned());
                    }
                }
                _ => {}
            }
        }
        self.stoken_list.get(tpl).filter(|s| !s.is_empty()).cloned()
    }

    /// Extract non-empty Passport-scoped `stoken` from `res.stoken`, falling back to top-level `stoken`.
    pub fn effective_pass_stoken(&self) -> Option<String> {
        self.res_non_empty_str("stoken")
            .or_else(|| (!self.stoken.is_empty()).then(|| self.stoken.clone()))
    }

    /// Extract non-empty `uid` from `res.uid` (string, `i64`, or `u64`), falling back to top-level `uid`.
    ///
    /// Ref: `YunLogic.dll @ 0x1800df730`.
    pub fn effective_uid(&self) -> Option<String> {
        if let Some(res) = self.res_object()
            && let Some(val) = res.get("uid")
        {
            match val {
                serde_json::Value::String(s) if !s.is_empty() => return Some(s.clone()),
                serde_json::Value::Number(n) => {
                    if let Some(u) = n.as_u64() {
                        return Some(u.to_string());
                    }
                    if let Some(i) = n.as_i64() {
                        return Some(i.to_string());
                    }
                }
                _ => {}
            }
        }
        (!self.uid.is_empty()).then(|| self.uid.clone())
    }

    /// Extract non-empty username from `res.username`, `res.uname`, `res.displayname`,
    /// falling back to top-level `username`.
    pub fn effective_username(&self) -> Option<String> {
        self.res_non_empty_str("username")
            .or_else(|| self.res_non_empty_str("uname"))
            .or_else(|| self.res_non_empty_str("displayname"))
            .or_else(|| (!self.username.is_empty()).then(|| self.username.clone()))
    }

    /// Build [`crate::session::PassportCredentials`] from the effective nested/top-level fields.
    pub fn to_passport_credentials(&self) -> crate::session::PassportCredentials {
        crate::session::PassportCredentials {
            bduss: self.effective_bduss().unwrap_or_default(),
            ptoken: self.effective_ptoken().unwrap_or_default(),
            pass_stoken: self.effective_pass_stoken().unwrap_or_default(),
            uid: self.effective_uid().unwrap_or_default(),
            username: self.effective_username().unwrap_or_default(),
        }
    }
}

impl Endpoint for BdussLogin {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v2/api/bdusslogin";
    type Response = BdussLoginResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("bduss", &self.bduss)
            .push("callback", "")
            .push("tpl", "netdisk")
            .push("clientfrom", "winsdk")
            .push("client", "windows")
            .push("apiver", "v3")
            .push("display", "pcsdk");
        Ok(query.into_vec())
    }
}

/// Exchange `(BDUSS, ptoken)` for product-scoped `netdisk` `STOKEN` using MD5 `sig`.
///
/// The form field `sig` is computed automatically via [`compute_passport_sig`] as the
/// lowercase hex MD5 of `appid=...&bduss=...&ptoken=...&return_type=1&tpl=...&tpl_list=...&sign_key=...`.
///
/// Ref: `YunLogic.dll @ 0x1800c8830, logonbd.dll @ 0x180397b70`.
///
/// # Responses
///
/// - `0`: Success - returns `stoken_list["netdisk"]`.
///
/// # Example
/// ```ignore
/// let auth = client.execute(&auth::PassportAuth::netdisk(creds.bduss, creds.ptoken)).await?;
/// ```
///
/// # See also
/// - [`compute_passport_sig`]
/// - [`AccountUinfo`]
#[derive(Debug, Clone)]
pub struct PassportAuth {
    /// `BDUSS` from [`BdussLogin`].
    pub bduss: String,
    /// `ptoken` from [`BdussLogin`].
    pub ptoken: String,
    /// Target product list (typically `"netdisk"`).
    pub tpl_list: String,
}

impl PassportAuth {
    pub fn netdisk(bduss: impl Into<String>, ptoken: impl Into<String>) -> Self {
        Self {
            bduss: bduss.into(),
            ptoken: ptoken.into(),
            tpl_list: "netdisk".to_owned(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PassportAuthResponse {
    /// Passport status code (`0` = success; accepts integer or numeric string).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Optional Passport error message returned when `errno != 0` (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Single-product `STOKEN` fallback returned when `stoken_list` is absent (`logonbd.dll @ 0x180397b70`).
    #[serde(default)]
    pub stoken: Option<String>,
    /// Map of product template name (e.g. `"netdisk"`) to product-scoped `STOKEN` value.
    #[serde(default)]
    pub stoken_list: HashMap<String, String>,
}

impl PassportAuthResponse {
    /// Resolve the non-empty `STOKEN` for `tpl`, falling back to the single-product `stoken` field.
    pub fn stoken_for(&self, tpl: &str) -> Option<&str> {
        self.stoken_list
            .get(tpl)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .or_else(|| self.stoken.as_deref().filter(|s| !s.is_empty()))
    }

    /// Return the server `errmsg` if non-empty, otherwise `"passport auth failed"`.
    pub fn error_message(&self) -> &str {
        self.errmsg
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("passport auth failed")
    }
}

impl Endpoint for PassportAuth {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v3/login/api/auth";
    type Response = PassportAuthResponse;

    fn extra_headers(&self) -> Vec<(String, String)> {
        vec![("Cookie".to_owned(), format!("BDUSS={}", self.bduss))]
    }

    fn body(&self) -> Result<RequestBody> {
        let sig = compute_passport_sig(&self.bduss, &self.ptoken, &self.tpl_list);
        let mut form = Params::new();
        form.push("appid", 1)
            .push("bduss", &self.bduss)
            .push("ptoken", &self.ptoken)
            .push("return_type", 1)
            .push("tpl", "netdisk")
            .push("tpl_list", &self.tpl_list)
            .push("sig", sig);
        Ok(form.into_form())
    }
}

/// Bootstrap numeric user ID (`uk`) and account metadata flags.
///
/// Note: Live `POST /api/account/uinfo?udr=1` returns `{ errno, request_id, type, activity_time,
/// mdr, wdr, uk }` without display profile fields. Username and avatar URL come from
/// [`LoginStatus`] (`login_info.{username, photo_url}`) or `/api/user/getinfo`.
///
/// Ref: `core.asar @ 827167`.
///
/// # Responses
///
/// - `0`: Success - returns numeric `uk` and bootstrap metadata flags.
///
/// # Example
/// ```ignore
/// let uinfo = client.execute(&auth::AccountUinfo).await?;
/// ```
///
/// # See also
/// - [`LoginStatus`]
#[derive(Debug, Clone, Default)]
pub struct AccountUinfo;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountUinfoResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Optional server error message when `errno != 0` (`errmsg`).
    #[serde(default, alias = "show_msg")]
    pub errmsg: Option<String>,
    /// 64-bit numeric Baidu user ID (`uk`), used as the RC4 key to decrypt `uinfo` and mixed into `rand`/`rand2`.
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub uk: u64,
    /// Account type flag returned by `/api/account/uinfo?udr=1` (`type`).
    #[serde(
        default,
        rename = "type",
        deserialize_with = "deserialize_opt_i64_or_string"
    )]
    pub account_type: Option<i64>,
    /// Last account activity timestamp (`activity_time`).
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub activity_time: Option<u64>,
    /// Account metadata hash (`mdr`).
    #[serde(default)]
    pub mdr: Option<String>,
    /// Account metadata hash (`wdr`).
    #[serde(default)]
    pub wdr: Option<String>,
    /// Legacy account display name (`uname`, not always returned by `udr=1`).
    #[serde(default)]
    pub uname: Option<String>,
    /// User profile avatar image URL (`avatar_url`, not always returned by `udr=1`).
    #[serde(default)]
    pub avatar_url: Option<String>,
    /// Baidu Passport display name (`baidu_name`, not always returned by `udr=1`).
    #[serde(default)]
    pub baidu_name: Option<String>,
    /// Netdisk-specific nickname (`netdisk_name`, not always returned by `udr=1`).
    #[serde(default)]
    pub netdisk_name: Option<String>,
    /// Additional response fields returned by `/api/account/uinfo`.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl AccountUinfoResponse {
    /// Return the server `errmsg` if non-empty, otherwise `"account uinfo failed"`.
    pub fn error_message(&self) -> &str {
        self.errmsg
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("account uinfo failed")
    }
}

impl Endpoint for AccountUinfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanBootstrap;
    const PATH: &'static str = "/api/account/uinfo";
    type Response = AccountUinfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("udr", 1);
        Ok(query.into_vec())
    }
}

/// Verify Netdisk cookies and retrieve `bdstoken` and `uk`.
///
/// Ref: `core.asar @ 26343919`.
///
/// # Responses
///
/// - `0`: Success - returns `login_info.{uk, username, bdstoken, photo_url}`.
/// - `-6`: Invalid or expired `BDUSS`/`STOKEN` cookies.
///
/// # Example
/// ```ignore
/// let status = client.execute(&auth::LoginStatus).await?;
/// ```
///
/// # See also
/// - [`ReportUser`]
#[derive(Debug, Clone, Default)]
pub struct LoginStatus;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginInfo {
    /// 64-bit numeric Baidu user ID (`uk`).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub uk: u64,
    /// Baidu account username (`username`).
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub username: String,
    /// Session CSRF/action token (`bdstoken`) required by DSS and mutating endpoints.
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub bdstoken: String,
    /// User profile avatar image URL (`photo_url`).
    #[serde(default)]
    pub photo_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoginStatusResponse {
    /// API status code (`0` = authenticated).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Optional server error message when `errno != 0` (`show_msg`).
    #[serde(default, alias = "errmsg")]
    pub show_msg: Option<String>,
    /// Active session identity and `bdstoken` details (`login_info`).
    #[serde(default)]
    pub login_info: Option<LoginInfo>,
}

impl LoginStatusResponse {
    /// Return the server `show_msg` if non-empty, otherwise `"login status failed"`.
    pub fn error_message(&self) -> &str {
        self.show_msg
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("login status failed")
    }
}

impl Endpoint for LoginStatus {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanBootstrap;
    const PATH: &'static str = "/api/loginStatus";
    type Response = LoginStatusResponse;
}

/// Login event action reported to [`ReportUser`] (`/api/report/user`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReportUserAction {
    /// Standard web / embedded login report (`"web_login"`).
    #[serde(rename = "web_login")]
    WebLogin,
    /// Windows/desktop PC client login report (`"pc_uniyunguanjia_login"`).
    #[default]
    #[serde(rename = "pc_uniyunguanjia_login")]
    PcDesktopLogin,
}

impl ReportUserAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WebLogin => "web_login",
            Self::PcDesktopLogin => "pc_uniyunguanjia_login",
        }
    }
}

impl std::fmt::Display for ReportUserAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Returns Base64+RC4-encrypted `uinfo`; decrypt with `decrypt_sign_key(uid, uinfo)` to obtain
/// `sign_key` (where `uid = uk_to_uid(uk)`).
///
/// Uses [`crate::crypto::decrypt_sign_key`] with ASCII `str(uid)` as the RC4 key to unwrap the
/// session `sign_key`.
///
/// Ref: `browserengine.dll @ 0x1805bd940, core.asar @ 26343919`.
///
/// # Responses
///
/// - `0`: Success - returns `uinfo` ciphertext.
///
/// # Example
/// ```ignore
/// let r = client.execute(&auth::ReportUser::default()).await?;
/// let sign_key = bdnd_core::crypto::decrypt_sign_key(bdnd_core::crypto::uk_to_uid(uk), &r.uinfo)?;
/// ```
///
/// # See also
/// - [`crate::crypto::decrypt_sign_key`]
#[derive(Debug, Clone, Default)]
pub struct ReportUser {
    /// Login event action label.
    pub action: ReportUserAction,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReportUserResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Optional server error message when `errno != 0` (`errmsg`).
    #[serde(default, alias = "show_msg")]
    pub errmsg: Option<String>,
    /// Base64 + RC4-encrypted session signing key returned upon login report (decrypt with key
    /// `str(uid)` where `uid = uk_to_uid(uk)`).
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub uinfo: String,
}

impl ReportUserResponse {
    /// Return the server `errmsg` if non-empty, otherwise `"report user failed"`.
    pub fn error_message(&self) -> &str {
        self.errmsg
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("report user failed")
    }
}

impl Endpoint for ReportUser {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanBootstrap;
    const PATH: &'static str = "/api/report/user";
    type Response = ReportUserResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("action", self.action).push("need_boardinfo", 1);
        Ok(form.into_form())
    }
}

/// Query web template variables such as `bdstoken`, `sign1`, `sign3`, and `timestamp`.
///
/// Ref: `app.asar @ 91117013`.
///
/// # Responses
///
/// - `0`: Success - returns map of requested variable names in `result`.
///
/// # Example
/// ```ignore
/// let vars = client.execute(&auth::GetTemplateVariable { fields: vec!["bdstoken".into()] }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct GetTemplateVariable {
    /// Requested variable names serialized as a JSON array query parameter.
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetTemplateVariableResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Map of requested template variable names (e.g. `bdstoken`, `sign1`, `sign3`, `timestamp`) to their values.
    #[serde(default)]
    pub result: HashMap<String, serde_json::Value>,
}

impl Endpoint for GetTemplateVariable {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/gettemplatevariable";
    type Response = GetTemplateVariableResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_json("fields", &self.fields)?;
        Ok(query.into_vec())
    }
}

/// Fetch captcha image URL and `vcode_str` verification token.
///
/// Ref: `browserengine.dll @ 0x181845920`.
///
/// # Responses
///
/// - `0`: Success - returns `vcode_str` and `vcode_img`.
///
/// # Example
/// ```ignore
/// let cap = client.execute(&auth::GetCaptcha { prod: "shareverify".into() }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct GetCaptcha {
    /// Product/captcha flow name (e.g. `"shareverify"`).
    pub prod: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetCaptchaResponse {
    /// API status code (`0` = challenge generated).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Opaque CAPTCHA challenge identifier (`vcode_str`) submitted alongside the user's answer.
    #[serde(default)]
    pub vcode_str: String,
    /// URL of the CAPTCHA challenge image (`vcode_img`).
    #[serde(default)]
    pub vcode_img: String,
}

impl Endpoint for GetCaptcha {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/getcaptcha";
    type Response = GetCaptchaResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("prod", &self.prod);
        Ok(query.into_vec())
    }
}

/// Desktop OS platform identifier (`client`) for webview SSO token exchange endpoints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WebLoginClient {
    /// Windows desktop webview client (`"windows"`).
    #[default]
    Windows,
    /// macOS desktop webview client (`"mac"`).
    Mac,
}

impl WebLoginClient {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Mac => "mac",
        }
    }
}

impl std::fmt::Display for WebLoginClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Exchanges desktop `BDUSS` + `STOKEN` for a webview single-sign-on auth token.
///
/// Ref: `browserengine.dll @ 0x180709450`.
///
/// # Responses
/// - `0`: Success - returns webview SSO token payload in `data`.
/// - `!= 0`: Invalid or expired `BDUSS`/`STOKEN`.
#[derive(Debug, Clone)]
pub struct WebLoginAuthToken {
    /// Account `BDUSS` cookie.
    pub bduss: String,
    /// Product-scoped `STOKEN`.
    pub stoken: String,
    /// Desktop OS platform.
    pub client: WebLoginClient,
}

impl Endpoint for WebLoginAuthToken {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v3/login/webloginauthtoken";
    type Response = WebLoginAuthTokenV2Response;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("bduss", &self.bduss)
            .push("stoken", &self.stoken)
            .push("tpl", "netdisk")
            .push("client", self.client);
        Ok(form.into_form())
    }
}

/// Exchanges desktop `BDUSS` + `STOKEN` + target redirect URL `u` for a v2 webview SSO `auth_url`.
///
/// Ref: `browserengine.dll @ 0x180e4d370, 0x180e4dca0`.
///
/// # Responses
///
/// - `110000`: Success - this endpoint uses `110000` instead of `0`; returns `url` (mapped to `auth_url`).
#[derive(Debug, Clone)]
pub struct WebLoginAuthTokenV2 {
    /// Account `BDUSS` cookie.
    pub bduss: String,
    /// Product-scoped `STOKEN`.
    pub stoken: String,
    /// Target URL to open inside the authenticated webview.
    pub u: String,
    /// Desktop OS platform.
    pub client: WebLoginClient,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebLoginAuthTokenV2Response {
    /// Passport status code (`110000` = success on [`WebLoginAuthTokenV2`]; `0` = success on [`PanToken`]).
    #[serde(default)]
    pub errno: i64,
    /// Authenticated redirect target URL (`url`).
    #[serde(default)]
    pub url: Option<String>,
    /// One-time webview SSO jump URL (`auth_url`).
    #[serde(default)]
    pub auth_url: Option<String>,
    /// Additional SSO token fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WebLoginAuthTokenV2 {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v3/login/webloginauthtokenv2";
    type Response = WebLoginAuthTokenV2Response;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("bduss", &self.bduss)
            .push("stoken", &self.stoken)
            .push("u", &self.u)
            .push("tpl", "netdisk")
            .push("client", self.client);
        Ok(form.into_form())
    }
}

/// Wraps a target Netdisk URL `u` into an authenticated `pan.baidu.com` SSO `auth_url`.
///
/// Ref: `browserengine.dll @ 0x180e4e810, 0x180e4eb80`.
///
/// # Responses
///
/// - `0`: Success - returns `url` (unlike [`WebLoginAuthTokenV2`], which uses `110000`).
#[derive(Debug, Clone)]
pub struct PanToken {
    /// Target URL to authenticate (`u`).
    pub u: String,
}

impl Endpoint for PanToken {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/pantoken";
    type Response = WebLoginAuthTokenV2Response;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("u", &self.u);
        Ok(form.into_form())
    }
}

/// Exchanges SpeechSDK OAuth 2.0 client credentials on `openapi.baidu.com` for an `access_token`.
///
/// Ref: `SpeechSDK.dll`.
///
/// # Responses
/// - HTTP `200`: JSON object containing `access_token` and `expires_in`.
/// - HTTP `400`/`401`: Invalid client credentials (`error`, `error_description`).
#[derive(Debug, Clone)]
pub struct OAuthToken {
    /// OpenAPI OAuth client ID.
    pub client_id: String,
    /// OpenAPI OAuth client secret.
    pub client_secret: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OAuthTokenResponse {
    /// OAuth 2.0 bearer access token (`access_token`).
    #[serde(default)]
    pub access_token: String,
    /// Token lifetime in seconds (`expires_in`).
    #[serde(default)]
    pub expires_in: u64,
    /// Additional OAuth 2.0 metadata (`scope`, `refresh_token`, `session_key`).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for OAuthToken {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/oauth/2.0/token";
    type Response = OAuthTokenResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://openapi.baidu.com")
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("grant_type", "client_credentials")
            .push("client_id", &self.client_id)
            .push("client_secret", &self.client_secret);
        Ok(form.into_form())
    }
}

/// Performs an ECDH key exchange with `sofire.baidu.com/netdisk/exkey`.
///
/// Requires HTTP `200` with both `skey` (server public key) and `sttl` (key TTL) in the JSON body.
///
/// Ref: `kernel.dll, sec_sdk.dll`.
///
/// # Responses
///
/// - `200`: Success - returns `skey` and `sttl` for deriving the shared secret.
#[derive(Debug, Clone)]
pub struct SofireExKey {
    /// Device fingerprint / ECDH key-exchange JSON payload sent to `sofire.baidu.com`.
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SofireExKeyResponse {
    /// Optional status code; callers validate HTTP `200` and presence of `skey`/`sttl` rather than `errno`.
    #[serde(default)]
    pub errno: i64,
    /// Server ECDH key material (`skey`).
    #[serde(default)]
    pub skey: Option<String>,
    /// Server key time-to-live in seconds (`sttl`).
    #[serde(default)]
    pub sttl: Option<i64>,
    /// Optional legacy device-attestation cookie field (`ndut_fmt`).
    #[serde(default)]
    pub ndut_fmt: Option<String>,
    /// Additional key-exchange response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for SofireExKey {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/netdisk/exkey";
    type Response = SofireExKeyResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://sofire.baidu.com")
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(self.payload.clone()))
    }
}

/// Checks whether the current desktop device is flagged by anti-abuse systems (`/api/device/anticheck`).
///
/// Inspect `ischeat`: a value of `1` flags a limited/restricted device.
///
/// Ref: `browserengine.dll @ 0x1805c13c0, 0x1806ab1f0, 0x1806aacb0`.
///
/// # Responses
///
/// - `0`: Success - returns anti-abuse status (`ischeat`) and device limit metadata.
///
/// # Example
/// ```ignore
/// let status = client.execute(&auth::DeviceAntiCheck {}).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct DeviceAntiCheck {}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeviceAntiCheckResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Anti-abuse device flag (`1` = limited/restricted device).
    #[serde(default)]
    pub ischeat: Option<i64>,
    /// Recommended interval before the next anti-check query.
    #[serde(default)]
    pub next_query: Option<i64>,
    /// Anti-abuse classification code (`cheattype`).
    #[serde(default)]
    pub cheattype: Option<i64>,
    /// Whether phone verification is required (`needphoneauth`).
    #[serde(default)]
    pub needphoneauth: Option<i64>,
    /// Whether the device has already completed verification (`hasauthed`).
    #[serde(default)]
    pub hasauthed: Option<i64>,
    /// Remaining restriction/freeze duration (`freezetime`).
    #[serde(default)]
    pub freezetime: Option<i64>,
    /// Total associated device count (`device_num`).
    #[serde(default)]
    pub device_num: Option<i64>,
    /// Normal (non-SVIP) device count (`normal_device_num`).
    #[serde(default)]
    pub normal_device_num: Option<i64>,
    /// SVIP device count (`svip_device_num`).
    #[serde(default)]
    pub svip_device_num: Option<i64>,
    /// Whether the account has a designated primary device (`hasmaindevice`).
    #[serde(default)]
    pub hasmaindevice: Option<i64>,
    /// Currently online device count (`online_device_num`).
    #[serde(default)]
    pub online_device_num: Option<i64>,
    /// Maximum allowed device count (`limit_device_num`).
    #[serde(default)]
    pub limit_device_num: Option<i64>,
    /// Co-space exemption flag (`cospace_exempt`).
    #[serde(default)]
    pub cospace_exempt: Option<i64>,
    /// Additional anti-check metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for DeviceAntiCheck {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/device/anticheck";
    type Response = DeviceAntiCheckResponse;
}

/// Checks for Windows Passport SDK updates (`/v3/security/api/windowssdkcheckupdate`).
///
/// An update is available when `version` differs from the current requested version and `update == "1"`.
///
/// Ref: `logonbd.dll @ 0x18039e4c0`.
///
/// # Responses
///
/// - `0`: Update check response received - availability is determined from `update` and `version`, not `errno`.
///
/// # Example
/// ```ignore
/// let upd = client.execute(&auth::WindowsSdkCheckUpdate {
///     guid: "00000000".into(),
///     tpl: "netdisk".into(),
///     version: "1.0.0".into(),
///     sysinfo: None,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct WindowsSdkCheckUpdate {
    /// Passport SDK installation GUID (`guid`).
    pub guid: String,
    /// Product template identifier (`tpl=netdisk`).
    pub tpl: String,
    /// Current Passport SDK version string (`version`).
    pub version: String,
    /// Optional OS/system descriptor (`sysinfo`).
    pub sysinfo: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WindowsSdkCheckUpdateResponse {
    /// Passport status code (optional; update availability is determined from `update` and `version`).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Update availability flag or descriptor (`update`).
    #[serde(default)]
    pub update: Option<serde_json::Value>,
    /// Latest available SDK version string (`version`).
    #[serde(default)]
    pub version: Option<String>,
    /// Additional update metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WindowsSdkCheckUpdate {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v3/security/api/windowssdkcheckupdate";
    type Response = WindowsSdkCheckUpdateResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("guid", &self.guid)
            .push("tpl", &self.tpl)
            .push("version", &self.version)
            .push_opt("sysinfo", self.sysinfo.as_deref());
        Ok(query.into_vec())
    }
}

/// Persists the Passport `BDUSS` login flag (`/v3/security/sapi/setbdussloginflag`).
///
/// Ref: `logonbd.dll @ 0x180375830`.
///
/// # Responses
///
/// - `0`: Success - login flag persisted.
///
/// # Example
/// ```ignore
/// let res = client.execute(&auth::SetBdussLoginFlag {
///     bduss: "<bduss>".into(),
///     tpl: "netdisk".into(),
///     flag: 1,
///     time: 1_700_000_000,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct SetBdussLoginFlag {
    /// Active Passport `BDUSS` cookie value (`bduss`).
    pub bduss: String,
    /// Product template identifier (`tpl=netdisk`).
    pub tpl: String,
    /// Login flag value (`flag`).
    pub flag: i32,
    /// Request Unix timestamp in seconds (`time`).
    pub time: u64,
    /// Passport signing key used locally to compute MD5 `sig` (defaults to [`crate::crypto::PASSPORT_SIGN_KEY`] when empty).
    pub sign_key: String,
}

impl Endpoint for SetBdussLoginFlag {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v3/security/sapi/setbdussloginflag";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("bduss", &self.bduss)
            .push("tpl", &self.tpl)
            .push("flag", self.flag)
            .push("time", self.time);
        let sk = if self.sign_key.is_empty() {
            crate::crypto::PASSPORT_SIGN_KEY
        } else {
            &self.sign_key
        };
        Ok(sign_sapi_form_encoded(form, sk))
    }
}

/// Fetches supported phone country dialing codes for Passport SMS login
/// (`/v3/security/securitygetcountrycode`).
///
/// Ref: `logonbd.dll @ 0x180376700`.
///
/// # Responses
///
/// - `110000`: Success - this endpoint uses `110000` instead of `0`; returns `country`.
///
/// # Example
/// ```ignore
/// let codes = client.execute(&auth::SecurityGetCountryCode {
///     appid: 1,
///     sdkversion: "1.0.0".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct SecurityGetCountryCode {
    /// Passport client application ID (`appid=1`).
    pub appid: u32,
    /// Passport SDK version string (`sdkversion`).
    pub sdkversion: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SecurityGetCountryCodeResponse {
    /// Passport status code (`110000` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Country dialing code entries (`country[]`).
    #[serde(default)]
    pub country: Vec<serde_json::Value>,
    /// Additional country-code response metadata.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for SecurityGetCountryCode {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v3/security/securitygetcountrycode";
    type Response = SecurityGetCountryCodeResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("needcn", 1)
            .push("appid", self.appid)
            .push("sdkversion", &self.sdkversion);
        Ok(query.into_vec())
    }
}

/// Computes the Passport SAPI `sig` parameter using raw parameter values
/// (`logonbd.dll @ 0x18037bb40`): sorts all form fields lexicographically by key (excluding
/// `sign_key`), joins them as `key=value&`, appends `sign_key=<sign_key>`, computes lowercase
/// hex MD5, and appends `sig`.
fn sign_sapi_form(form: Params, sign_key: &str) -> RequestBody {
    let mut pairs = form.into_vec();
    pairs.retain(|(k, _)| k.as_ref() != "sign_key");
    pairs.sort_by(|(a, _), (b, _)| a.cmp(b));

    let owned: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| (k.as_ref().to_owned(), v.clone()))
        .collect();
    let sig = crate::crypto::compute_sapi_sig(&owned, sign_key);
    pairs.push((Cow::Borrowed("sig"), sig));
    RequestBody::Form(pairs)
}

/// Computes the Passport SAPI `sig` parameter with URL-encoded values (space -> `+`) prior to
/// hashing (`logonbd.dll @ 0x18036f0f0`).
fn sign_sapi_form_encoded(form: Params, sign_key: &str) -> RequestBody {
    let mut pairs = form.into_vec();
    pairs.retain(|(k, _)| k.as_ref() != "sign_key");
    pairs.sort_by(|(a, _), (b, _)| a.cmp(b));

    let owned: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| (k.as_ref().to_owned(), v.clone()))
        .collect();
    let sig = crate::crypto::compute_sapi_sig_encoded(&owned, sign_key);
    pairs.push((Cow::Borrowed("sig"), sig));
    RequestBody::Form(pairs)
}

/// Generates a WeChat-scannable QR code PNG image for a share link (`/api/wechat/qrcode`).
///
/// Desktop callers fetch this URL with `BDUSS` and `STOKEN` cookies and base64-encode the
/// returned image bytes (`core.asar:2739.js`). Uses [`TransportProfile::PanBootstrap`] so the
/// explicit `clienttype` query parameter (e.g. `21`) is not duplicated by the desktop suffix.
///
/// Ref: `core.asar:2739.js @ 124769, 126105; core.asar:main.js @ 105627`.
///
/// # Responses
///
/// - HTTP `200`: Raw PNG image bytes representing the QR code.
/// - JSON error envelope (`error_code` / `errno`) on failure.
///
/// # Example
/// ```ignore
/// let qr_png_bytes = client.execute_bytes(&auth::WechatQrCode {
///     width: 150,
///     clienttype: 21,
///     shorturl: "https://pan.baidu.com/s/1abc".into(),
///     pwd: Some("abcd".into()),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct WechatQrCode {
    /// QR code image width in pixels (`width=150`).
    pub width: u32,
    /// Client type sent to the QR generator (`clienttype=21` in desktop share dialog).
    pub clienttype: u32,
    /// Share short URL to encode (`shorturl`).
    pub shorturl: String,
    /// Optional extraction password (`pwd`), included for non-public shares.
    pub pwd: Option<String>,
}

impl Endpoint for WechatQrCode {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanBootstrap;
    const PATH: &'static str = "/api/wechat/qrcode";
    type Response = BinaryStreamResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("width", self.width)
            .push("clienttype", self.clienttype)
            .push("shorturl", &self.shorturl)
            .push_opt("pwd", self.pwd.as_deref());
        Ok(query.into_vec())
    }
}

/// Sets/fills a Baidu Passport account username (`logonbd.dll @ 0x180374b80`).
///
/// Signs the form payload with `sign_key` via MD5 (`logonbd.dll @ 0x18036f0f0`) and sends fixed
/// `client=windowsSdk`.
///
/// Ref: `logonbd.dll @ 0x180374b80, 0x18036b910`.
///
/// # Responses
///
/// Parsed by `logonbd.dll @ 0x18036b910` (server may encode `errno` as integer or numeric string):
/// - `110000`, `160100`: Success (mapped to `0` by the native client).
/// - `160103`: Mapped to native error code `1`.
/// - `160104`: Mapped to native error code `2`.
/// - `160110`: Mapped to native error code `3`.
/// - `160111`: Mapped to native error code `4`.
/// - `160105`: Mapped to native error code `5`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&auth::SapiFillUname {
///     bduss: "<bduss>".into(),
///     appid: 1,
///     tpl: "netdisk".into(),
///     username: "example_user".into(),
///     clientid: None,
///     sign_key: "<sign_key>".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct SapiFillUname {
    /// Active Passport `BDUSS` cookie value (`bduss`).
    pub bduss: String,
    /// Passport application ID (`appid`).
    pub appid: u32,
    /// Product template identifier (`tpl`, e.g. `"netdisk"`).
    pub tpl: String,
    /// Desired account username (`username`).
    pub username: String,
    /// Optional client identifier (`clientid`), forwarded when present.
    pub clientid: Option<String>,
    /// Passport signing key used locally to compute MD5 `sig` (not transmitted).
    pub sign_key: String,
}

/// Response returned by [`SapiFillUname`] (`/v2/sapi/center/filluname`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SapiFillUnameResponse {
    /// Passport status code (`110000` or `160100` = success; `160103`/`160104`/`160110`/`160111`/`160105` = error).
    #[serde(
        default,
        alias = "error_code",
        deserialize_with = "deserialize_i64_or_string"
    )]
    pub errno: i64,
    /// Optional error message (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Additional Passport response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for SapiFillUname {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v2/sapi/center/filluname";
    type Response = SapiFillUnameResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("client", "windowsSdk")
            .push("bduss", &self.bduss)
            .push("appid", self.appid)
            .push("tpl", &self.tpl)
            .push("username", &self.username)
            .push_opt("clientid", self.clientid.as_deref());
        Ok(sign_sapi_form_encoded(form, &self.sign_key))
    }
}

/// Fetches Passport center user account info (`/v2/sapi/center/getuinfo`).
///
/// Injects fixed `sdk_version=3` and `windowsSdk=1` and signs the form body with `sign_key` via
/// MD5 (`logonbd.dll @ 0x18036f0f0`).
///
/// Ref: `logonbd.dll @ 0x180373500, 0x18036fa10`.
///
/// # Responses
///
/// Parsed by `logonbd.dll @ 0x18036fa10` (server may encode `errno` as integer or numeric string):
/// - `0` / `110000`: Success - account profile fields returned alongside `errno`.
/// - Non-zero: Passport error code returned to caller (`0x18034c6c0`).
///
/// # Example
/// ```ignore
/// let info = client.execute(&auth::SapiGetUinfo {
///     bduss: "<bduss>".into(),
///     appid: 1,
///     tpl: "netdisk".into(),
///     sign_key: "<sign_key>".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct SapiGetUinfo {
    /// Active Passport `BDUSS` cookie value (`bduss`).
    pub bduss: String,
    /// Passport application ID (`appid`).
    pub appid: u32,
    /// Product template identifier (`tpl`, e.g. `"netdisk"`).
    pub tpl: String,
    /// Passport signing key used locally to compute MD5 `sig` (not transmitted).
    pub sign_key: String,
}

/// Response returned by [`SapiGetUinfo`] (`/v2/sapi/center/getuinfo`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SapiGetUinfoResponse {
    /// Passport status code (`0` or `110000` = success).
    #[serde(
        default,
        alias = "error_code",
        deserialize_with = "deserialize_i64_or_string"
    )]
    pub errno: i64,
    /// Optional error message (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Account profile fields returned by Passport center.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for SapiGetUinfo {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v2/sapi/center/getuinfo";
    type Response = SapiGetUinfoResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("bduss", &self.bduss)
            .push("appid", self.appid)
            .push("tpl", &self.tpl)
            .push("sdk_version", "3")
            .push("windowsSdk", "1");
        Ok(sign_sapi_form_encoded(form, &self.sign_key))
    }
}

/// Requests a one-time SMS dynamic password (`dpass`) for Passport login (`/v2/sapi/getdpass`).
///
/// Signed with `sign_key` via MD5 (`logonbd.dll @ 0x18036f0f0`). Caller parameters are confirmed
/// from `logonbd.dll @ 0x180346d80`.
///
/// Ref: `logonbd.dll @ 0x180377220, 0x180346d80`.
///
/// # Responses
///
/// - `0` / `110000`: Success - SMS dynamic password requested.
/// - Non-zero: May include `vcodestr`/`vcodesign` CAPTCHA challenge or `sdk.action` guidance.
///
/// # Example
/// ```ignore
/// let res = client.execute(&auth::SapiGetDpass {
///     username: "13800138000".into(),
///     countrycode: Some("0086".into()),
///     appid: 1,
///     tpl: "netdisk".into(),
///     lang: Some("zh_cn".into()),
///     vcodestr: None,
///     vcodesign: None,
///     verifycode: None,
///     sign_key: "<sign_key>".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct SapiGetDpass {
    /// Target phone number or account identifier (`username`).
    pub username: String,
    /// Optional country dialing code (e.g. `"0086"`).
    pub countrycode: Option<String>,
    /// Passport application ID (`appid`).
    pub appid: u32,
    /// Product template identifier (`tpl`, e.g. `"netdisk"`).
    pub tpl: String,
    /// Optional locale string (e.g. `"zh_cn"`).
    pub lang: Option<String>,
    /// Optional CAPTCHA challenge identifier (`vcodestr`).
    pub vcodestr: Option<String>,
    /// Optional CAPTCHA challenge signature (`vcodesign`).
    pub vcodesign: Option<String>,
    /// Optional user-entered CAPTCHA answer (`verifycode`).
    pub verifycode: Option<String>,
    /// Passport signing key used locally to compute MD5 `sig` (not transmitted).
    pub sign_key: String,
}

/// Nested `sdk` object returned by [`SapiGetDpass`] (`/v2/sapi/getdpass`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SapiGetDpassSdkInfo {
    /// Native SDK action directive (e.g. `"msg"`).
    #[serde(default)]
    pub action: Option<String>,
    /// Message text extracted when `action == "msg"`.
    #[serde(default)]
    pub msg: Option<String>,
    /// Additional action-keyed SDK fields (the native parser looks up `sdk[action]`).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response returned by [`SapiGetDpass`] (`/v2/sapi/getdpass`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SapiGetDpassResponse {
    /// Passport status code (`errno`, may be returned as string or integer on the wire).
    #[serde(
        default,
        alias = "error_code",
        deserialize_with = "deserialize_i64_or_string"
    )]
    pub errno: i64,
    /// Optional CAPTCHA token (`vcodestr`) when verification is required.
    #[serde(default)]
    pub vcodestr: Option<String>,
    /// Optional CAPTCHA signature (`vcodesign`) when verification is required.
    #[serde(default)]
    pub vcodesign: Option<String>,
    /// Optional nested SDK action payload (`sdk`).
    #[serde(default)]
    pub sdk: Option<SapiGetDpassSdkInfo>,
    /// Additional dynamic-password response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for SapiGetDpass {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v2/sapi/getdpass";
    type Response = SapiGetDpassResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("username", &self.username)
            .push_opt("countrycode", self.countrycode.as_deref())
            .push("appid", self.appid)
            .push("tpl", &self.tpl)
            .push_opt("lang", self.lang.as_deref())
            .push("sdk_version", "3")
            .push("client", "windows")
            .push("clientfrom", "winsdk")
            .push_opt("vcodestr", self.vcodestr.as_deref())
            .push_opt("vcodesign", self.vcodesign.as_deref())
            .push_opt("verifycode", self.verifycode.as_deref());
        Ok(sign_sapi_form_encoded(form, &self.sign_key))
    }
}

/// Passport SAPI login `crypttype` discriminator verified across the three `logonbd.dll`
/// `/v2/sapi/login` call paths.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SapiLoginCryptType {
    /// Captcha / verifycode login path (`crypttype=4`, `logonbd.dll @ 0x18037aae0`).
    #[serde(rename = "4")]
    VerifyCode,
    /// Encrypted `userinfo` password/relogin path (`crypttype=6`, `logonbd.dll @ 0x18036cc20`).
    #[default]
    #[serde(rename = "6")]
    Password,
    /// Netdisk desktop (`subpro=netdisk_yunguanjia`) login path (`crypttype=7`, `logonbd.dll @ 0x18037bb40`).
    #[serde(rename = "7")]
    NetdiskDesktop,
}

impl SapiLoginCryptType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VerifyCode => "4",
            Self::Password => "6",
            Self::NetdiskDesktop => "7",
        }
    }
}

impl std::fmt::Display for SapiLoginCryptType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Executes Passport Windows SDK SAPI login (`/v2/sapi/login`).
///
/// Covers all three `logonbd.dll` call paths:
/// - `0x18036cc20`: `crypttype=6` with locally encrypted `userinfo`, `sdk_version=3`, `windowsSdk=1`, `timestamp`, `clientip`, optional `winsdk_err` (`login_type`/`username`/`key`/`password` are stripped before signing).
/// - `0x18037aae0`: `crypttype=4` with optional `vcodestr` and `verifycode`.
/// - `0x18037bb40`: `crypttype=7` with `sdk_version=3`, `supphttps=1`, `subpro=netdisk_yunguanjia`.
///
/// Fixed query parameters: `tpl=<tpl>&ver=1.7.3.6` (`dword_18048F3F8`).
///
/// Ref: `logonbd.dll @ 0x18036cc20, 0x18037aae0, 0x18037bb40`.
///
/// # Responses
///
/// - `0` / `110000`: Success - session tokens/cookies returned in response body or headers.
/// - Non-zero: Passport error code (`errno`, integer or string) alongside optional `crypttype`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&auth::SapiLogin {
///     tpl: "netdisk".into(),
///     crypttype: auth::SapiLoginCryptType::Password,
///     clientip: None,
///     sdk_version: Some("3".into()),
///     windows_sdk: Some("1".into()),
///     supphttps: None,
///     subpro: None,
///     timestamp: Some(1_700_000_000),
///     userinfo: Some("<encrypted_userinfo>".into()),
///     vcodestr: None,
///     verifycode: None,
///     winsdk_err: None,
///     sign_key: "<sign_key>".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct SapiLogin {
    /// Product template identifier (`tpl`, sent in both query string and form body).
    pub tpl: String,
    /// Encryption/flow discriminator (`crypttype`: `"4"`, `"6"`, or `"7"`).
    pub crypttype: SapiLoginCryptType,
    /// Optional client IP address (`clientip`, `0x18036cc20`).
    pub clientip: Option<String>,
    /// Optional SDK protocol version (`sdk_version="3"` on `0x18036cc20` and `0x18037bb40`).
    pub sdk_version: Option<String>,
    /// Optional Windows SDK flag (`windowsSdk="1"` on `0x18036cc20`).
    pub windows_sdk: Option<String>,
    /// Optional HTTPS support flag (`supphttps="1"` on `0x18037bb40`).
    pub supphttps: Option<String>,
    /// Optional sub-product tag (`subpro="netdisk_yunguanjia"` on `0x18037bb40`).
    pub subpro: Option<String>,
    /// Optional request Unix timestamp in seconds (`timestamp`, `0x18036cc20`).
    pub timestamp: Option<u64>,
    /// Optional locally encrypted `userinfo` blob (`{login_type, username, password, key, timestamp}`, `0x18036cc20`).
    pub userinfo: Option<String>,
    /// Optional CAPTCHA challenge identifier (`vcodestr`, `0x18037aae0`).
    pub vcodestr: Option<String>,
    /// Optional user-entered CAPTCHA answer (`verifycode`, `0x18037aae0`).
    pub verifycode: Option<String>,
    /// Optional Windows SDK error context (`winsdk_err`, `0x18036cc20`).
    pub winsdk_err: Option<String>,
    /// Passport signing key used locally to compute MD5 `sig` (not transmitted).
    pub sign_key: String,
}

/// Response returned by [`SapiLogin`] (`/v2/sapi/login`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SapiLoginResponse {
    /// Passport status code (`errno`, may be returned as integer or numeric string on the wire).
    #[serde(
        default,
        alias = "error_code",
        deserialize_with = "deserialize_i64_or_string"
    )]
    pub errno: i64,
    /// Optional `crypttype` echoed by Passport (`0x18037aae0`, `0x18037bb40`).
    #[serde(default)]
    pub crypttype: Option<i64>,
    /// Optional error message (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Additional Passport login response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for SapiLogin {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v2/sapi/login";
    type Response = SapiLoginResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("tpl", &self.tpl).push("ver", "1.7.3.6");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("tpl", &self.tpl)
            .push("crypttype", self.crypttype)
            .push("cert_id", "1")
            .push("client", "windows")
            .push("clientfrom", "winsdk")
            .push_opt("clientip", self.clientip.as_deref())
            .push_opt("sdk_version", self.sdk_version.as_deref())
            .push_opt("windowsSdk", self.windows_sdk.as_deref())
            .push_opt("supphttps", self.supphttps.as_deref())
            .push_opt("subpro", self.subpro.as_deref())
            .push_opt("timestamp", self.timestamp)
            .push_opt("userinfo", self.userinfo.as_deref())
            .push_opt("vcodestr", self.vcodestr.as_deref())
            .push_opt("verifycode", self.verifycode.as_deref())
            .push_opt("winsdk_err", self.winsdk_err.as_deref());
        Ok(sign_sapi_form(form, &self.sign_key))
    }
}

/// Checks whether a candidate Passport username is valid/available (`/v3/ucenter/checkusername`).
///
/// Signed with `sign_key` via MD5 (`logonbd.dll @ 0x18036f0f0`).
///
/// Ref: `logonbd.dll @ 0x180371190`.
///
/// # Responses
///
/// - `0` / `110000`: Success - username check passed.
/// - Non-zero: Passport error code parsed directly from `errno`.
///
/// # Example
/// ```ignore
/// let res = client.execute(&auth::PassportCheckUsername {
///     tpl: "netdisk".into(),
///     appid: 1,
///     bduss: "<bduss>".into(),
///     ptoken: "<ptoken>".into(),
///     username: "example_user".into(),
///     sign_key: "<sign_key>".into(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct PassportCheckUsername {
    /// Product template identifier (`tpl`, e.g. `"netdisk"`).
    pub tpl: String,
    /// Passport application ID (`appid`).
    pub appid: u32,
    /// Active Passport `BDUSS` cookie value (`bduss`).
    pub bduss: String,
    /// Active Passport `ptoken` (`ptoken`).
    pub ptoken: String,
    /// Candidate username to validate (`username`).
    pub username: String,
    /// Passport signing key used locally to compute MD5 `sig` (not transmitted).
    pub sign_key: String,
}

/// Response returned by [`PassportCheckUsername`] (`/v3/ucenter/checkusername`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PassportCheckUsernameResponse {
    /// Passport status code (`errno`).
    #[serde(
        default,
        alias = "error_code",
        deserialize_with = "deserialize_i64_or_string"
    )]
    pub errno: i64,
    /// Optional error message (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Additional Passport response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for PassportCheckUsername {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::Passport;
    const PATH: &'static str = "/v3/ucenter/checkusername";
    type Response = PassportCheckUsernameResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("tpl", &self.tpl)
            .push("appid", self.appid)
            .push("bduss", &self.bduss)
            .push("ptoken", &self.ptoken)
            .push("username", &self.username);
        Ok(sign_sapi_form_encoded(form, &self.sign_key))
    }
}

/// WAP login proxy callback URL used by embedded Passport webviews
/// (`https://wappass.baidu.com/wp/login/proxy`).
///
/// In `logonbd.dll`, `sub_1803A0F40` returns this URL as the WAP login-proxy redirect target and
/// `sub_1803A1110` matches navigation URLs against it (alongside
/// `https://passport.baidu.com/v2/?loginproxy`).
///
/// Ref: `logonbd.dll @ 0x1803a0f40, 0x1803a1110`.
///
/// # Responses
///
/// - HTTP `200` / `302`: WebView proxy redirect/completion response.
///
/// # Example
/// ```ignore
/// let _ = client.execute(&auth::WappassLoginProxy).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct WappassLoginProxy;

/// Response envelope for [`WappassLoginProxy`] (`https://wappass.baidu.com/wp/login/proxy`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WappassLoginProxyResponse {
    /// Optional status code if JSON is returned (`errno`).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional error message (`errmsg`).
    #[serde(default)]
    pub errmsg: Option<String>,
    /// Additional proxy response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WappassLoginProxy {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/wp/login/proxy";
    type Response = WappassLoginProxyResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://wappass.baidu.com")
    }
}

/// Fetches the static Windows Passport SDK update manifest
/// (`https://wappass.baidu.com/static/appsapi/conf/winsdk.txt`).
///
/// Ref: `logonbd.dll @ 0x18039ddc0`.
///
/// # Responses
///
/// - HTTP `200`: JSON manifest containing `md5`, `url`, and optional `length` (parsed in
///   `logonbd.dll @ 0x18039ddc0`).
///
/// # Example
/// ```ignore
/// let manifest = client.execute(&auth::WappassWinsdkConfig).await?;
/// ```
#[derive(Debug, Clone, Default)]
pub struct WappassWinsdkConfig;

/// JSON manifest returned by [`WappassWinsdkConfig`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WappassWinsdkConfigResponse {
    /// Hex MD5 checksum of the referenced SDK package (`md5`).
    #[serde(default)]
    pub md5: String,
    /// Download URL of the SDK package (`url`).
    #[serde(default)]
    pub url: String,
    /// Optional SDK package size in bytes (`length`).
    #[serde(default)]
    pub length: Option<u64>,
    /// Additional manifest fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WappassWinsdkConfig {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::External;
    const PATH: &'static str = "/static/appsapi/conf/winsdk.txt";
    type Response = WappassWinsdkConfigResponse;

    fn host_override(&self) -> Option<&str> {
        Some("https://wappass.baidu.com")
    }
}
