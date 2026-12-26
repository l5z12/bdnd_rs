//! Authentication, QR login, and session bootstrap service.

use crate::client::Bdnd;
use crate::error::{Error, Result};
use crate::policy::CancelToken;
use crate::services::check_errno;
use bdnd_core::api::auth::{
    AccountUinfo, AccountUinfoResponse, BdussLogin, GetQrCode, LoginStatus, PassportAuth,
    ReportUser, ReportUserAction, UnicastPoll,
};
use bdnd_core::api::tickets::MembershipUserQuery;
use bdnd_core::crypto::{decrypt_sign_key, uk_to_uid};
use bdnd_core::types::VipType;
use bdnd_core::{NetdiskCookies, PassportCredentials, RequestBody, SessionState, WireRequest};
use std::time::{Duration, Instant};

/// Parsed update returned by [`QrLoginSession::poll_once`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QrPollStatus {
    /// Still waiting for the user to scan.
    Waiting,
    /// QR code scanned on phone; waiting for confirmation tap.
    Scanned,
    /// User confirmed login; contains the one-time login ticket `v`.
    Confirmed { ticket: String },
    /// QR channel expired.
    Expired,
    /// User cancelled on phone.
    Cancelled,
}

/// Active Passport QR login session.
#[derive(Debug, Clone)]
pub struct QrLoginSession {
    bdnd: Bdnd,
    /// Raw QR image URL returned by `/v2/api/getqrcode`.
    pub img_url: String,
    /// Channel sign (`channel_id`) passed to `/channel/unicast`.
    pub channel_id: String,
}

impl QrLoginSession {
    /// Normalize `img_url` to an absolute HTTPS/HTTP URL.
    pub fn qr_url(&self) -> String {
        if self.img_url.starts_with("//") {
            format!("https:{}", self.img_url)
        } else if self.img_url.starts_with("http://") || self.img_url.starts_with("https://") {
            self.img_url.clone()
        } else {
            format!("https://{}", self.img_url)
        }
    }

    /// Fetch the raw QR code PNG bytes for display or saving to disk using a plain `GET`.
    ///
    /// Ref: `logonbd.dll @ 0x180373180 -> 0x18035e700`.
    pub async fn qr_png_bytes(&self) -> Result<bytes::Bytes> {
        let url = self.qr_url();
        let resp = self
            .bdnd
            .transport()
            .send(WireRequest {
                method: http::Method::GET,
                url: url.clone(),
                headers: vec![
                    ("User-Agent".to_owned(), "ie; windowsSdk".to_owned()),
                    ("Accept".to_owned(), "*/*".to_owned()),
                ],
                body: RequestBody::None,
            })
            .await?;
        if !(200..300).contains(&resp.status) {
            return Err(Error::HttpStatus {
                status: resp.status,
                url,
                body: resp.text(),
            });
        }
        Ok(resp.body)
    }

    /// Perform a single long-poll against `/channel/unicast`.
    pub async fn poll_once(&self) -> Result<QrPollStatus> {
        let resp = self
            .bdnd
            .execute(&UnicastPoll {
                channel_id: self.channel_id.clone(),
            })
            .await?;
        if resp.errno == 1 {
            return Ok(QrPollStatus::Waiting);
        }
        if resp.errno == 2 {
            return Ok(QrPollStatus::Expired);
        }
        check_errno("/channel/unicast", resp.errno, "unicast poll failed")?;
        let Some(raw) = resp.channel_v else {
            return Ok(QrPollStatus::Waiting);
        };
        let inner: serde_json::Value =
            serde_json::from_str(&raw).map_err(|e| Error::Core(bdnd_core::Error::Json(e)))?;
        let status = inner
            .get("status")
            .and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
            })
            .unwrap_or(-1);
        match status {
            1 => Ok(QrPollStatus::Scanned),
            0 => {
                if let Some(ticket) = inner
                    .get("v")
                    .and_then(serde_json::Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    Ok(QrPollStatus::Confirmed {
                        ticket: ticket.to_owned(),
                    })
                } else {
                    Err(Error::Api {
                        endpoint: "/channel/unicast".to_owned(),
                        code: 0,
                        message: "unicast confirmed without login ticket".to_owned(),
                    })
                }
            }
            2 => Ok(QrPollStatus::Expired),
            3 => Ok(QrPollStatus::Cancelled),
            other => Err(Error::Api {
                endpoint: "/channel/unicast".to_owned(),
                code: other,
                message: format!("unexpected unicast channel status: {other}"),
            }),
        }
    }

    /// Poll until confirmed, expired, cancelled, timed out, or cancelled via `cancel`,
    /// then complete the full session bootstrap and save it to [`crate::SessionStore`].
    pub async fn wait_for_login(
        &self,
        timeout: Duration,
        cancel: Option<&CancelToken>,
        mut on_status: impl FnMut(&QrPollStatus),
    ) -> Result<SessionState> {
        let deadline = Instant::now() + timeout;
        loop {
            if cancel.is_some_and(CancelToken::is_cancelled) {
                return Err(Error::Cancelled);
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(Error::QrExpired);
            }
            let remaining = deadline - now;

            let st = if let Some(tok) = cancel {
                tokio::select! {
                    biased;
                    _ = tok.cancelled() => return Err(Error::Cancelled),
                    _ = tokio::time::sleep(remaining) => return Err(Error::QrExpired),
                    res = self.poll_once() => res?,
                }
            } else {
                tokio::select! {
                    biased;
                    _ = tokio::time::sleep(remaining) => return Err(Error::QrExpired),
                    res = self.poll_once() => res?,
                }
            };

            on_status(&st);
            match st {
                QrPollStatus::Confirmed { ticket } => {
                    let req = BdussLogin { bduss: ticket };
                    let login = if let Some(tok) = cancel {
                        tokio::select! {
                            biased;
                            _ = tok.cancelled() => return Err(Error::Cancelled),
                            res = self.bdnd.execute(&req) => res?,
                        }
                    } else {
                        self.bdnd.execute(&req).await?
                    };
                    if !login.is_ok() {
                        return Err(Error::Api {
                            endpoint: "/v2/api/bdusslogin".to_owned(),
                            code: login.errno.unwrap_or(-1),
                            message: login
                                .errmsg
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| "bdusslogin failed".to_owned()),
                        });
                    }
                    let bduss = login.effective_bduss().ok_or(Error::Core(
                        bdnd_core::Error::MissingSessionState("bdusslogin.res.bduss"),
                    ))?;
                    let passport_uid = login
                        .effective_uid()
                        .and_then(|s| s.trim().parse::<u64>().ok())
                        .filter(|&u| u != 0);
                    let auth_svc = self.bdnd.auth();
                    let fut = async {
                        if let Some(netdisk_stoken) = login.effective_stoken_for("netdisk") {
                            auth_svc
                                .login_with_cookies_and_uid(&bduss, &netdisk_stoken, passport_uid)
                                .await
                        } else if let Some(ptoken) = login.effective_ptoken() {
                            auth_svc
                                .login_with_bduss_ptoken_and_uid(&bduss, &ptoken, passport_uid)
                                .await
                        } else if let Some(stoken) = login.effective_pass_stoken() {
                            auth_svc
                                .login_with_cookies_and_uid(&bduss, &stoken, passport_uid)
                                .await
                        } else {
                            Err(Error::Core(bdnd_core::Error::MissingSessionState(
                                "bdusslogin.res.stoken_list.netdisk",
                            )))
                        }
                    };
                    return if let Some(tok) = cancel {
                        tokio::select! {
                            biased;
                            _ = tok.cancelled() => Err(Error::Cancelled),
                            res = fut => res,
                        }
                    } else {
                        fut.await
                    };
                }
                QrPollStatus::Expired => return Err(Error::QrExpired),
                QrPollStatus::Cancelled => return Err(Error::QrCancelled),
                QrPollStatus::Waiting | QrPollStatus::Scanned => {
                    let sleep_for = Duration::from_millis(500)
                        .min(deadline.saturating_duration_since(Instant::now()));
                    if let Some(tok) = cancel {
                        tokio::select! {
                            biased;
                            _ = tok.cancelled() => return Err(Error::Cancelled),
                            _ = tokio::time::sleep(sleep_for) => {}
                        }
                    } else {
                        tokio::time::sleep(sleep_for).await;
                    }
                }
            }
        }
    }
}

/// High-level authentication and session bootstrap service.
#[derive(Debug, Clone)]
pub struct AuthService {
    bdnd: Bdnd,
}

impl AuthService {
    pub(crate) fn new(bdnd: Bdnd) -> Self {
        Self { bdnd }
    }

    /// Allocate a new Passport QR login channel.
    pub async fn start_qr_login(&self) -> Result<QrLoginSession> {
        let qr = self.bdnd.execute(&GetQrCode).await?;
        check_errno("/v2/api/getqrcode", qr.errno, "failed to obtain QR code")?;
        Ok(QrLoginSession {
            bdnd: self.bdnd.clone(),
            img_url: qr.imgurl,
            channel_id: qr.sign,
        })
    }

    /// Complete login from Stage 1 [`PassportCredentials`], persisting the bootstrapped session.
    pub async fn login_with_passport(&self, creds: &PassportCredentials) -> Result<SessionState> {
        let passport_uid = creds.uid.trim().parse::<u64>().ok().filter(|&u| u != 0);
        self.login_with_bduss_ptoken_and_uid(&creds.bduss, &creds.ptoken, passport_uid)
            .await
    }

    /// Exchange `(bduss, ptoken)` for a Netdisk `STOKEN`, bootstrap session state, and persist it.
    pub async fn login_with_bduss_ptoken(&self, bduss: &str, ptoken: &str) -> Result<SessionState> {
        self.login_with_bduss_ptoken_and_uid(bduss, ptoken, None)
            .await
    }

    /// Exchange `(bduss, ptoken)` for a Netdisk `STOKEN`, preserving an optional Passport `uid`.
    pub async fn login_with_bduss_ptoken_and_uid(
        &self,
        bduss: &str,
        ptoken: &str,
        passport_uid: Option<u64>,
    ) -> Result<SessionState> {
        if bduss.is_empty() {
            return Err(Error::Core(bdnd_core::Error::MissingSessionState(
                "PassportCredentials.bduss",
            )));
        }
        if ptoken.is_empty() {
            return Err(Error::Core(bdnd_core::Error::MissingSessionState(
                "PassportCredentials.ptoken",
            )));
        }
        let auth = self
            .bdnd
            .execute(&PassportAuth::netdisk(bduss, ptoken))
            .await?;
        check_errno("/v3/login/api/auth", auth.errno, auth.error_message())?;
        let stoken = auth
            .stoken_for("netdisk")
            .map(str::to_owned)
            .ok_or(Error::Core(bdnd_core::Error::MissingSessionState(
                "stoken_list.netdisk",
            )))?;
        self.login_with_cookies_and_uid(bduss, &stoken, passport_uid)
            .await
    }

    /// Bootstrap a full signed [`SessionState`] from `BDUSS` and Netdisk `STOKEN` cookies
    /// (`account/uinfo` → `loginStatus` → `report/user` RC4 `sign_key` → `membership/user`),
    /// then persist it to [`crate::SessionStore`].
    pub async fn login_with_cookies(&self, bduss: &str, stoken: &str) -> Result<SessionState> {
        self.login_with_cookies_and_uid(bduss, stoken, None).await
    }

    /// Bootstrap a full signed [`SessionState`] from `BDUSS`, Netdisk `STOKEN`, and an optional
    /// explicit Passport `uid` (falling back to [`uk_to_uid`] when omitted or mismatched).
    pub async fn login_with_cookies_and_uid(
        &self,
        bduss: &str,
        stoken: &str,
        passport_uid: Option<u64>,
    ) -> Result<SessionState> {
        let cookies = NetdiskCookies {
            bduss: bduss.to_owned(),
            stoken: stoken.to_owned(),
        };
        // Seed temporary bootstrap cookies for PanBootstrap endpoints.
        self.bdnd
            .set_session(SessionState::personal(
                cookies.clone(),
                0,
                "",
                "",
                VipType::Normal,
                0,
            ))
            .await;

        let uinfo = self.bdnd.execute(&AccountUinfo).await?;
        check_errno("/api/account/uinfo", uinfo.errno, uinfo.error_message())?;

        let status = self.bdnd.execute(&LoginStatus).await?;
        check_errno("/api/loginStatus", status.errno, status.error_message())?;
        let uk = if uinfo.uk != 0 {
            uinfo.uk
        } else {
            status.login_info.as_ref().map_or(0, |info| info.uk)
        };
        let bdstoken = status
            .login_info
            .map(|info| info.bdstoken)
            .ok_or(Error::Core(bdnd_core::Error::MissingSessionState(
                "login_info.bdstoken",
            )))?;

        let derived_uid = if uk != 0 { uk_to_uid(uk) } else { 0 };
        let mut uid = passport_uid.filter(|&u| u != 0).unwrap_or(derived_uid);

        let report = self
            .bdnd
            .execute(&ReportUser {
                action: ReportUserAction::PcDesktopLogin,
            })
            .await?;
        check_errno("/api/report/user", report.errno, report.error_message())?;
        let sign_key = match decrypt_sign_key(uid, &report.uinfo) {
            Ok(sk) => sk,
            Err(primary_err) => {
                if passport_uid.is_some() && derived_uid != 0 && derived_uid != uid {
                    uid = derived_uid;
                    decrypt_sign_key(derived_uid, &report.uinfo)?
                } else {
                    return Err(Error::Core(primary_err));
                }
            }
        };

        // Install base signed session before querying membership tier.
        self.bdnd
            .set_session(SessionState::personal_with_uid(
                cookies.clone(),
                uk,
                uid,
                bdstoken.clone(),
                sign_key.clone(),
                VipType::Normal,
                0,
            ))
            .await;

        let membership = self.bdnd.execute(&MembershipUserQuery).await?;
        check_errno(
            "/rest/2.0/membership/user",
            membership.error_code,
            membership.error_message(),
        )?;
        let (vip, vip_level) = membership.resolve_vip_tier();

        let session =
            SessionState::personal_with_uid(cookies, uk, uid, bdstoken, sign_key, vip, vip_level);
        self.bdnd.set_session(session.clone()).await;
        self.bdnd.save_session().await?;
        Ok(session)
    }

    /// Re-run the bootstrap sequence using the currently loaded `BDUSS` and `STOKEN`.
    pub async fn refresh_session(&self) -> Result<SessionState> {
        let current = self.bdnd.require_session().await?;
        let passport_uid = (current.uid != 0).then_some(current.uid);
        self.login_with_cookies_and_uid(
            &current.cookies.bduss,
            &current.cookies.stoken,
            passport_uid,
        )
        .await
    }

    /// Fetch the current account profile from `/api/account/uinfo`, enriching missing display
    /// fields (`uname`, `baidu_name`, `avatar_url`, `uk`) from `/api/loginStatus` since
    /// `/api/account/uinfo?udr=1` omits them on live desktop accounts.
    pub async fn whoami(&self) -> Result<AccountUinfoResponse> {
        let _ = self.bdnd.require_session().await?;
        let mut resp = self.bdnd.execute(&AccountUinfo).await?;
        check_errno("/api/account/uinfo", resp.errno, "account uinfo failed")?;
        let needs_profile = resp.uname.as_deref().is_none_or(str::is_empty)
            && resp.baidu_name.as_deref().is_none_or(str::is_empty)
            || resp.avatar_url.as_deref().is_none_or(str::is_empty);
        if needs_profile
            && let Ok(status) = self.bdnd.execute(&LoginStatus).await
            && status.errno == 0
            && let Some(info) = status.login_info
        {
            if resp.uk == 0 && info.uk != 0 {
                resp.uk = info.uk;
            }
            if !info.username.is_empty() {
                if resp.uname.as_deref().is_none_or(str::is_empty) {
                    resp.uname = Some(info.username.clone());
                }
                if resp.baidu_name.as_deref().is_none_or(str::is_empty) {
                    resp.baidu_name = Some(info.username);
                }
            }
            if resp.avatar_url.as_deref().is_none_or(str::is_empty)
                && let Some(photo) = info.photo_url.filter(|s| !s.is_empty())
            {
                resp.avatar_url = Some(photo);
            }
        }
        Ok(resp)
    }

    /// Clear in-memory and persisted session state.
    pub async fn logout(&self) -> Result<()> {
        self.bdnd.clear_session().await
    }
}
