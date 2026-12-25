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
use bdnd_core::crypto::decrypt_sign_key;
use bdnd_core::types::VipType;
use bdnd_core::{NetdiskCookies, PassportCredentials, SessionState};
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

    /// Fetch the raw QR code PNG bytes for display or saving to disk.
    pub async fn qr_png_bytes(&self) -> Result<bytes::Bytes> {
        let url = self.qr_url();
        let resp = self
            .bdnd
            .transport()
            .get_range(&url, "ie; windowsSdk", 0, 1_048_575, &[])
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
        check_errno("/channel/unicast", resp.errno, "unicast poll failed")?;
        let Some(raw) = resp.channel_v else {
            return Ok(QrPollStatus::Waiting);
        };
        let inner: serde_json::Value =
            serde_json::from_str(&raw).map_err(|e| Error::Core(bdnd_core::Error::Json(e)))?;
        let status = inner
            .get("status")
            .and_then(serde_json::Value::as_i64)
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
                    Ok(QrPollStatus::Waiting)
                }
            }
            2 => Ok(QrPollStatus::Expired),
            3 => Ok(QrPollStatus::Cancelled),
            _ => Ok(QrPollStatus::Waiting),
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
                    let auth_svc = self.bdnd.auth();
                    let fut = async {
                        if let Some(netdisk_stoken) = login.effective_stoken_for("netdisk") {
                            auth_svc.login_with_cookies(&bduss, &netdisk_stoken).await
                        } else if let Some(ptoken) = login.effective_ptoken() {
                            auth_svc.login_with_bduss_ptoken(&bduss, &ptoken).await
                        } else if let Some(stoken) = login.effective_pass_stoken() {
                            auth_svc.login_with_cookies(&bduss, &stoken).await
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
        self.login_with_bduss_ptoken(&creds.bduss, &creds.ptoken)
            .await
    }

    /// Exchange `(bduss, ptoken)` for a Netdisk `STOKEN`, bootstrap session state, and persist it.
    pub async fn login_with_bduss_ptoken(&self, bduss: &str, ptoken: &str) -> Result<SessionState> {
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
        check_errno("/v3/login/api/auth/", auth.errno, auth.error_message())?;
        let stoken = auth
            .stoken_for("netdisk")
            .map(str::to_owned)
            .ok_or(Error::Core(bdnd_core::Error::MissingSessionState(
                "stoken_list.netdisk",
            )))?;
        self.login_with_cookies(bduss, &stoken).await
    }

    /// Bootstrap a full signed [`SessionState`] from `BDUSS` and Netdisk `STOKEN` cookies
    /// (`account/uinfo` → `loginStatus` → `report/user` RC4 `sign_key` → `membership/user`),
    /// then persist it to [`crate::SessionStore`].
    pub async fn login_with_cookies(&self, bduss: &str, stoken: &str) -> Result<SessionState> {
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
        check_errno("/api/account/uinfo", uinfo.errno, "account uinfo failed")?;
        let uk = uinfo.uk;

        let status = self.bdnd.execute(&LoginStatus).await?;
        check_errno("/api/loginStatus", status.errno, "login status failed")?;
        let bdstoken = status
            .login_info
            .map(|info| info.bdstoken)
            .ok_or(Error::Core(bdnd_core::Error::MissingSessionState(
                "login_info.bdstoken",
            )))?;

        let report = self
            .bdnd
            .execute(&ReportUser {
                action: ReportUserAction::PcDesktopLogin,
            })
            .await?;
        check_errno("/api/report/user", report.errno, "report user failed")?;
        let sign_key = decrypt_sign_key(uk, &report.uinfo)?;

        // Install base signed session before querying membership tier.
        self.bdnd
            .set_session(SessionState::personal(
                cookies.clone(),
                uk,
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
            "membership query failed",
        )?;
        let now = membership.currenttime;
        let mut vip = VipType::Normal;
        for info in &membership.product_infos {
            if info.status == 0 && info.end_time >= now {
                if info.product_name.starts_with("svip") {
                    vip = VipType::Svip;
                    break;
                } else if info.product_name.starts_with("vip") {
                    vip = VipType::Vip;
                }
            }
        }
        let vip_level = membership
            .level_info
            .as_ref()
            .and_then(|v| v.get("current_level"))
            .and_then(serde_json::Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0);

        let session = SessionState::personal(cookies, uk, bdstoken, sign_key, vip, vip_level);
        self.bdnd.set_session(session.clone()).await;
        self.bdnd.save_session().await?;
        Ok(session)
    }

    /// Re-run the bootstrap sequence using the currently loaded `BDUSS` and `STOKEN`.
    pub async fn refresh_session(&self) -> Result<SessionState> {
        let current = self.bdnd.require_session().await?;
        self.login_with_cookies(&current.cookies.bduss, &current.cookies.stoken)
            .await
    }

    /// Fetch the current account profile from `/api/account/uinfo`.
    pub async fn whoami(&self) -> Result<AccountUinfoResponse> {
        let _ = self.bdnd.require_session().await?;
        let resp = self.bdnd.execute(&AccountUinfo).await?;
        check_errno("/api/account/uinfo", resp.errno, "account uinfo failed")?;
        Ok(resp)
    }

    /// Clear in-memory and persisted session state.
    pub async fn logout(&self) -> Result<()> {
        self.bdnd.clear_session().await
    }
}
