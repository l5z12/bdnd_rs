//! Async HTTP client executing [`Endpoint`] implementations via `reqwest`.

use crate::api::auth::{AccountUinfo, LoginStatus, PassportAuth, ReportUser, ReportUserAction};
use crate::api::tickets::MembershipUserQuery;
use crate::crypto::decrypt_sign_key;
use crate::endpoint::{Endpoint, WireRequest};
use crate::error::{Error, Result};
use crate::profile::{ClientConfig, TransportProfile};
use crate::session::{NetdiskCookies, PassportCredentials, SessionState};
use crate::transit::{TransitDecryptor, align_to_slice};
use crate::types::{PanEnvelope, VipType};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Async Baidu Netdisk desktop client.
#[derive(Debug)]
pub struct BdndClient {
    http: reqwest::Client,
    config: ClientConfig,
    session: Option<SessionState>,
    logid_seq: AtomicU32,
}

impl BdndClient {
    /// Create a new client with default `reqwest` settings (cookie store disabled because cookies
    /// are attached explicitly per [`TransportProfile`]).
    pub fn new(config: ClientConfig) -> Result<Self> {
        let http = reqwest::Client::builder().build()?;
        Ok(Self {
            http,
            config,
            session: None,
            logid_seq: AtomicU32::new(100_000),
        })
    }

    /// Create a client wrapping an existing `reqwest::Client`.
    pub fn with_http(http: reqwest::Client, config: ClientConfig) -> Self {
        Self {
            http,
            config,
            session: None,
            logid_seq: AtomicU32::new(100_000),
        }
    }

    /// Access the immutable [`ClientConfig`].
    pub fn config(&self) -> &ClientConfig {
        &self.config
    }

    /// Access the active [`SessionState`], if authenticated.
    pub fn session(&self) -> Option<&SessionState> {
        self.session.as_ref()
    }

    /// Set or update the active [`SessionState`].
    pub fn set_session(&mut self, session: SessionState) {
        self.session = Some(session);
    }

    /// Build a [`WireRequest`] for an endpoint using the current Unix clock and sequence counter.
    pub fn prepare<E: Endpoint>(&self, endpoint: &E) -> Result<WireRequest> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let rand_u32 = self.logid_seq.fetch_add(1, Ordering::Relaxed);
        self.prepare_at(endpoint, now, rand_u32)
    }

    /// Build a deterministic [`WireRequest`] using explicit `unix_secs` and `rand_u32` inputs.
    pub fn prepare_at<E: Endpoint>(
        &self,
        endpoint: &E,
        unix_secs: u64,
        rand_u32: u32,
    ) -> Result<WireRequest> {
        endpoint.build_wire_request(&self.config, self.session.as_ref(), unix_secs, rand_u32)
    }

    /// Execute any [`Endpoint`] and return the raw `reqwest::Response` for SSE streaming,
    /// custom status handling, or header inspection.
    pub async fn execute_raw<E: Endpoint>(&self, endpoint: &E) -> Result<reqwest::Response> {
        let wire = self.prepare(endpoint)?;
        self.send_wire(wire).await
    }

    /// Execute any [`Endpoint`] and deserialize its JSON response.
    pub async fn execute<E: Endpoint>(&self, endpoint: &E) -> Result<E::Response> {
        let resp = self.execute_raw(endpoint).await?;
        let text = resp.text().await?;
        let cleaned = text.trim_start_matches('\u{FEFF}');
        Ok(serde_json::from_str(cleaned)?)
    }

    /// Execute an endpoint returning [`PanEnvelope<T>`], converting non-zero `errno` into
    /// [`Error::Api`].
    pub async fn execute_envelope<T, E>(&self, endpoint: &E) -> Result<T>
    where
        E: Endpoint<Response = PanEnvelope<T>>,
    {
        self.execute(endpoint).await?.into_result()
    }

    /// Execute any [`Endpoint`] and return the raw response body text (useful for JSONP/non-JSON
    /// Passport responses such as `/v2/api/getqrcode` or `/channel/unicast`).
    pub async fn execute_text<E: Endpoint>(&self, endpoint: &E) -> Result<String> {
        let resp = self.execute_raw(endpoint).await?;
        Ok(resp.text().await?)
    }

    /// Execute any [`Endpoint`] and return the raw response bytes (for binary endpoints such as
    /// QR codes, thumbnails, and file downloads).
    pub async fn execute_bytes<E: Endpoint>(&self, endpoint: &E) -> Result<Vec<u8>> {
        let resp = self.execute_raw(endpoint).await?.error_for_status()?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// Fetch a byte range `[start, end]` (inclusive) from a `locatedownload` CDN URL, optionally
    /// decrypting in-place when a [`TransitDecryptor`] is supplied (`encrypt == 1`).
    ///
    /// Preserves the P2SP kernel `User-Agent` and `Range` header across redirects.
    pub async fn download_range(
        &self,
        cdn_url: &str,
        start: u64,
        end: u64,
        decryptor: Option<&TransitDecryptor>,
    ) -> Result<Vec<u8>> {
        let ua = TransportProfile::PcsKernel.user_agent(&self.config);
        let resp = self
            .http
            .get(cdn_url)
            .header("User-Agent", ua)
            .header("Range", format!("bytes={start}-{end}"))
            .send()
            .await?
            .error_for_status()?;
        let mut bytes = resp.bytes().await?.to_vec();
        if let Some(dec) = decryptor {
            dec.decrypt_in_place(start, &mut bytes)?;
        }
        Ok(bytes)
    }

    /// Fetch an arbitrary unaligned byte slice `[offset, offset + len)` from a `locatedownload`
    /// CDN URL. When `decryptor` is `Some((dec, slice_size))`, aligns the request down to
    /// `slice_size`, decrypts in-place, and trims the leading alignment bytes.
    pub async fn download_slice(
        &self,
        cdn_url: &str,
        offset: u64,
        len: u64,
        file_size: u64,
        decryptor: Option<(&TransitDecryptor, u64)>,
    ) -> Result<Vec<u8>> {
        if len == 0 || file_size == 0 || offset >= file_size {
            return Ok(Vec::new());
        }
        let end = offset.saturating_add(len - 1).min(file_size - 1);
        let Some((dec, slice_size)) = decryptor else {
            return self.download_range(cdn_url, offset, end, None).await;
        };
        let (aligned, discard) = align_to_slice(offset, slice_size);
        let mut bytes = self
            .download_range(cdn_url, aligned, end, Some(dec))
            .await?;
        if discard >= bytes.len() {
            return Ok(Vec::new());
        }
        bytes.drain(..discard);
        Ok(bytes)
    }

    /// Complete the post-login bootstrap sequence from Stage 1 [`PassportCredentials`] to a fully
    /// hydrated, signed [`SessionState`], storing it on `self` and returning a clone.
    ///
    /// Executes:
    /// 1. `POST /v3/login/api/auth/` ([`PassportAuth`]) → product-scoped `STOKEN`
    /// 2. `POST /api/account/uinfo?udr=1` ([`AccountUinfo`]) → `uk`
    /// 3. `POST /api/loginStatus` ([`LoginStatus`]) → `bdstoken`
    /// 4. `POST /api/report/user` ([`ReportUser`]) → RC4 `uinfo` → `sign_key`
    /// 5. `GET /rest/2.0/membership/user?method=query` ([`MembershipUserQuery`]) → `vip` / `vip_level`
    pub async fn bootstrap_session(&mut self, creds: &PassportCredentials) -> Result<SessionState> {
        if creds.bduss.is_empty() {
            return Err(Error::MissingSessionState("PassportCredentials.bduss"));
        }
        if creds.ptoken.is_empty() {
            return Err(Error::MissingSessionState("PassportCredentials.ptoken"));
        }
        let auth_resp = self
            .execute(&PassportAuth {
                bduss: creds.bduss.clone(),
                ptoken: creds.ptoken.clone(),
                tpl_list: "netdisk".to_owned(),
            })
            .await?;
        if auth_resp.errno != 0 {
            return Err(Error::Api {
                code: auth_resp.errno,
                message: auth_resp.error_message().to_owned(),
            });
        }
        let stoken = auth_resp
            .stoken_for("netdisk")
            .map(str::to_owned)
            .ok_or(Error::MissingSessionState("stoken_list.netdisk"))?;

        let cookies = NetdiskCookies {
            bduss: creds.bduss.clone(),
            stoken,
        };
        // Seed a temporary bootstrap session so PanBootstrap endpoints attach BDUSS + STOKEN.
        self.session = Some(SessionState::personal(
            cookies.clone(),
            0,
            "",
            "",
            VipType::Normal,
            0,
        ));

        let uinfo = self.execute(&AccountUinfo).await?;
        if uinfo.errno != 0 {
            return Err(Error::Api {
                code: uinfo.errno,
                message: uinfo.error_message().to_owned(),
            });
        }
        let status = self.execute(&LoginStatus).await?;
        if status.errno != 0 {
            return Err(Error::Api {
                code: status.errno,
                message: status.error_message().to_owned(),
            });
        }
        let uk = if uinfo.uk != 0 {
            uinfo.uk
        } else {
            status.login_info.as_ref().map_or(0, |info| info.uk)
        };
        let passport_uid = creds.uid.trim().parse::<u64>().ok().filter(|&u| u != 0);
        let mut uid = passport_uid.unwrap_or_else(|| {
            if uk != 0 {
                crate::crypto::uk_to_uid(uk)
            } else {
                0
            }
        });
        let bdstoken = status
            .login_info
            .map(|info| info.bdstoken)
            .ok_or(Error::MissingSessionState("login_info.bdstoken"))?;

        let report = self
            .execute(&ReportUser {
                action: ReportUserAction::PcDesktopLogin,
            })
            .await?;
        if report.errno != 0 {
            return Err(Error::Api {
                code: report.errno,
                message: report.error_message().to_owned(),
            });
        }
        let sign_key = match decrypt_sign_key(uid, &report.uinfo) {
            Ok(sk) => sk,
            Err(primary_err) => {
                let derived = if uk != 0 {
                    crate::crypto::uk_to_uid(uk)
                } else {
                    0
                };
                if passport_uid.is_some() && derived != 0 && derived != uid {
                    uid = derived;
                    decrypt_sign_key(derived, &report.uinfo)?
                } else {
                    return Err(primary_err);
                }
            }
        };

        // Install base signed session before querying membership tier.
        self.session = Some(SessionState::personal_with_uid(
            cookies.clone(),
            uk,
            uid,
            bdstoken.clone(),
            sign_key.clone(),
            VipType::Normal,
            0,
        ));

        let membership = self.execute(&MembershipUserQuery).await?;
        if membership.error_code != 0 {
            return Err(Error::Api {
                code: membership.error_code,
                message: membership.error_message().to_owned(),
            });
        }
        let (vip, vip_level) = membership.resolve_vip_tier();

        let session =
            SessionState::personal_with_uid(cookies, uk, uid, bdstoken, sign_key, vip, vip_level);
        self.session = Some(session.clone());
        Ok(session)
    }

    async fn send_wire(&self, wire: WireRequest) -> Result<reqwest::Response> {
        let mut req = self.http.request(wire.method.clone(), &wire.url);
        for (k, v) in &wire.headers {
            req = req.header(k.as_str(), v.as_str());
        }
        if let Some((_ct, bytes)) = wire.body_bytes() {
            req = req.body(bytes);
        }
        Ok(req.send().await?)
    }
}
