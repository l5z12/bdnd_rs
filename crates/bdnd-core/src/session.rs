//! Typed session and token lifecycle structs.
//!
//! The Baidu Netdisk desktop client obtains ~10 distinct session tokens in a strict order:
//!
//! 1. [`PassportCredentials`] — from `GET /v2/api/bdusslogin` (`bduss`, `ptoken`, `pass_stoken`).
//! 2. [`NetdiskCookies`] — from `POST /v3/login/api/auth/` (`bduss` + product-scoped `stoken`).
//! 3. [`SessionState`] — hydrated after post-login bootstrap:
//!    - `uk` from `POST /api/account/uinfo?udr=1`
//!    - `bdstoken` from `POST /api/loginStatus` (or `GET /api/gettemplatevariable`)
//!    - `sign_key` decrypted via RC4 from `uinfo` in `POST /api/report/user`
//!    - `vip` / `vip_level` from `GET /rest/2.0/membership/user?method=query`
//! 4. [`DssDeviceCredentials`] — optional push channel tokens from `POST /rest/2.0/dss/device?method=register`.

use crate::types::VipType;
use serde::{Deserialize, Serialize};

/// Stage 1: Passport credentials returned by [`crate::api::auth::BdussLogin`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassportCredentials {
    /// Primary Baidu account session cookie (`bduss`) returned by [`crate::api::auth::BdussLogin`];
    /// `SHA-1(BDUSS)` is mixed into `rand`, `rand2`, and `kernel_rand`.
    pub bduss: String,
    /// Passport token (`ptoken`) returned by [`crate::api::auth::BdussLogin`] to exchange `BDUSS`
    /// for a netdisk-scoped `STOKEN`.
    pub ptoken: String,
    /// Passport-scoped `stoken` (`PASS_STOKEN`).
    pub pass_stoken: String,
    /// Passport user ID string.
    pub uid: String,
    /// Baidu account username.
    pub username: String,
}

/// Stage 2: Product-scoped cookies sent on `https://pan.baidu.com` requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetdiskCookies {
    /// `BDUSS` cookie value.
    pub bduss: String,
    /// Product-scoped netdisk cookie (`stoken_list`) returned by [`crate::api::auth::PassportAuth`],
    /// sent alongside `BDUSS` on `pan.baidu.com`.
    pub stoken: String,
}

impl NetdiskCookies {
    /// Format `Cookie` header value for `pan.baidu.com` (`BDUSS=<bduss>;STOKEN=<stoken>`).
    pub fn to_pan_cookie_header(&self) -> String {
        format!("BDUSS={};STOKEN={}", self.bduss, self.stoken)
    }

    /// Format `Cookie` header value for `d.pcs.baidu.com` (`BDUSS=<bduss>`).
    pub fn to_pcs_cookie_header(&self) -> String {
        format!("BDUSS={}", self.bduss)
    }
}

/// Stage 3: Full authenticated desktop session state required for signed `pan.baidu.com` and
/// `d.pcs.baidu.com` requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionState {
    /// Active `BDUSS` + `STOKEN` cookies.
    pub cookies: NetdiskCookies,
    /// 64-bit numeric Baidu Netdisk user ID (`uk`) from [`crate::api::auth::AccountUinfo`];
    /// also used as the ASCII RC4 key to decrypt `uinfo` → `sign_key`.
    pub uk: u64,
    /// Session CSRF / action token (`bdstoken`) from [`crate::api::auth::LoginStatus`],
    /// required by DSS and mutating web APIs.
    pub bdstoken: String,
    /// Plaintext session signing key decrypted via RC4 from `uinfo` returned by
    /// [`crate::api::auth::ReportUser`]; mixed into every `rand`, `rand2`, and `kernel_rand`.
    pub sign_key: String,
    /// Membership tier ([`VipType`]) computed from `product_infos` in
    /// [`crate::api::tickets::MembershipUserQuery`].
    pub vip: VipType,
    /// Integer VIP growth level from `level_info` in [`crate::api::tickets::MembershipUserQuery`],
    /// appended as `vip_level=` (`core.asar @ 13317051`).
    pub vip_level: u32,
    /// Enterprise organization ID (`"0"` for personal Netdisk).
    pub cid: String,
}

impl SessionState {
    /// Construct a personal-account session state (`cid = "0"`).
    pub fn personal(
        cookies: NetdiskCookies,
        uk: u64,
        bdstoken: impl Into<String>,
        sign_key: impl Into<String>,
        vip: VipType,
        vip_level: u32,
    ) -> Self {
        Self {
            cookies,
            uk,
            bdstoken: bdstoken.into(),
            sign_key: sign_key.into(),
            vip,
            vip_level,
            cid: "0".to_owned(),
        }
    }
}

/// Optional DSS push device registration credentials returned by [`crate::api::dss::DssDeviceRegister`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DssDeviceCredentials {
    /// DSS push channel `device_id` & `device_token` returned by [`crate::api::dss::DssDeviceRegister`].
    pub device_id: String,
    /// Per-device secret token authenticating subsequent DSS push and command requests.
    pub device_token: String,
}
