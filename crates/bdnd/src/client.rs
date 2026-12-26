//! Core [`Bdnd`] client handle, fluent [`BdndBuilder`], and middleware/retry execution pipeline.

use crate::error::{Error, Result};
use crate::middleware::{Interceptor, RequestContext, ResponseContext};
use crate::observer::{
    DefaultServerSelector, NoopCheckpointer, RankUrlSelector, ServerSelector, TransferCheckpointer,
    UrlSelector,
};
use crate::policy::{
    Clock, ExponentialBackoff, NoRateLimit, RateLimiter, RetryPolicy, SystemClock, TokenBucket,
};
use crate::services::{
    AuthService, CloudDlService, FsService, RecycleService, ShareService, TicketsService,
    TransferService,
};
use crate::store::{MemorySessionStore, SessionStore, StoredProfile, generate_random_devuid};
use crate::transport::{Transport, TransportResponse};
use bdnd_core::crypto::DevUid;
use bdnd_core::types::{PanEnvelope, Platform};
use bdnd_core::{ClientConfig, DssDeviceCredentials, Endpoint, SessionState, TransportProfile};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

/// Default concurrency and transfer settings inherited by [`TransferService`] calls.
#[derive(Debug, Clone)]
pub struct TransferDefaults {
    /// Concurrent chunk upload workers.
    pub upload_concurrency: usize,
    /// Concurrent range download workers.
    pub download_concurrency: usize,
    /// Range size for downloads (bytes; default `2 MiB`).
    pub download_chunk_size: u64,
    /// Whether to recover full staged chunks reported by `/api/batch/getpartlist` via
    /// `/api/batch/partcommit` when resuming an upload (non-fatal fallback to `superfile2`
    /// re-upload; normal uploads finalize chunks directly via `superfile2`).
    pub use_part_commit: bool,
    /// Whether to verify server-returned chunk MD5 on uploads.
    pub verify_part_md5: bool,
    /// Whether to verify whole-file MD5 on downloads when metadata provides one.
    pub verify_download_md5: bool,
    /// Whether to request transit-encrypted download URLs (`eck=1`).
    pub eck: u8,
}

impl Default for TransferDefaults {
    fn default() -> Self {
        Self {
            upload_concurrency: 4,
            download_concurrency: 4,
            download_chunk_size: bdnd_core::transit::DOWNLOAD_PIECE_SIZE,
            use_part_commit: true,
            verify_part_md5: true,
            verify_download_md5: true,
            eck: 0,
        }
    }
}

pub(crate) struct BdndInner {
    pub(crate) config: RwLock<ClientConfig>,
    pub(crate) session: RwLock<Option<SessionState>>,
    pub(crate) dss: RwLock<Option<DssDeviceCredentials>>,
    pub(crate) store: Arc<dyn SessionStore>,
    pub(crate) transport: Arc<dyn Transport>,
    pub(crate) retry: Arc<dyn RetryPolicy>,
    pub(crate) rate_limiter: Arc<dyn RateLimiter>,
    pub(crate) bandwidth_limiter: Arc<dyn RateLimiter>,
    pub(crate) interceptors: Vec<Arc<dyn Interceptor>>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) url_selector: Arc<dyn UrlSelector>,
    pub(crate) server_selector: Arc<dyn ServerSelector>,
    pub(crate) checkpointer: Arc<dyn TransferCheckpointer>,
    pub(crate) transfer_defaults: TransferDefaults,
    logid_seq: AtomicU32,
}

/// Customizable, cheaply cloneable high-level async client for Baidu Netdisk.
#[derive(Clone)]
pub struct Bdnd {
    pub(crate) inner: Arc<BdndInner>,
}

impl std::fmt::Debug for Bdnd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bdnd")
            .field("interceptors", &self.inner.interceptors.len())
            .field("transfer_defaults", &self.inner.transfer_defaults)
            .finish_non_exhaustive()
    }
}

impl Bdnd {
    /// Start configuring a new [`Bdnd`] instance.
    pub fn builder() -> BdndBuilder {
        BdndBuilder::new()
    }

    /// Snapshot the current [`ClientConfig`].
    pub async fn config(&self) -> ClientConfig {
        self.inner.config.read().await.clone()
    }

    /// Update the active [`ClientConfig`].
    pub async fn set_config(&self, config: ClientConfig) {
        *self.inner.config.write().await = config;
    }

    /// Snapshot the active [`SessionState`], if authenticated.
    pub async fn session(&self) -> Option<SessionState> {
        self.inner.session.read().await.clone()
    }

    /// Replace the active [`SessionState`] in memory.
    pub async fn set_session(&self, session: SessionState) {
        *self.inner.session.write().await = Some(session);
    }

    /// Clear the active [`SessionState`] in memory.
    pub async fn clear_memory_session(&self) {
        *self.inner.session.write().await = None;
    }

    /// Snapshot optional [`DssDeviceCredentials`].
    pub async fn dss_credentials(&self) -> Option<DssDeviceCredentials> {
        self.inner.dss.read().await.clone()
    }

    /// Set optional [`DssDeviceCredentials`] in memory.
    pub async fn set_dss_credentials(&self, dss: DssDeviceCredentials) {
        *self.inner.dss.write().await = Some(dss);
    }

    /// Persist the current config, session, and DSS credentials to the configured [`SessionStore`].
    pub async fn save_session(&self) -> Result<()> {
        let profile = StoredProfile {
            client_config: self.config().await,
            session: self.session().await,
            dss: self.dss_credentials().await,
        };
        self.inner.store.save(&profile).await
    }

    /// Clear both in-memory session state and the configured [`SessionStore`].
    pub async fn clear_session(&self) -> Result<()> {
        *self.inner.session.write().await = None;
        *self.inner.dss.write().await = None;
        self.inner.store.clear().await
    }

    /// Load a stored profile from the configured [`SessionStore`] into memory.
    pub async fn load_session(&self) -> Result<Option<StoredProfile>> {
        let loaded = self.inner.store.load().await?;
        if let Some(ref profile) = loaded {
            *self.inner.config.write().await = profile.client_config.clone();
            *self.inner.session.write().await = profile.session.clone();
            *self.inner.dss.write().await = profile.dss.clone();
        }
        Ok(loaded)
    }

    /// Access the configured [`Transport`].
    pub fn transport(&self) -> Arc<dyn Transport> {
        Arc::clone(&self.inner.transport)
    }

    /// Access the configured [`UrlSelector`].
    pub fn url_selector(&self) -> Arc<dyn UrlSelector> {
        Arc::clone(&self.inner.url_selector)
    }

    /// Access the configured [`ServerSelector`].
    pub fn server_selector(&self) -> Arc<dyn ServerSelector> {
        Arc::clone(&self.inner.server_selector)
    }

    /// Access the configured [`TransferCheckpointer`].
    pub fn checkpointer(&self) -> Arc<dyn TransferCheckpointer> {
        Arc::clone(&self.inner.checkpointer)
    }

    /// Access default transfer settings.
    pub fn transfer_defaults(&self) -> &TransferDefaults {
        &self.inner.transfer_defaults
    }

    /// Access the configured [`Clock`].
    pub fn clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.inner.clock)
    }

    /// Materialize a [`bdnd_core::WireRequest`] for an endpoint using the configured clock.
    pub async fn prepare<E: Endpoint>(&self, endpoint: &E) -> Result<bdnd_core::WireRequest> {
        let cfg = self.config().await;
        let sess = self.session().await;
        let now = self.inner.clock.now_unix_secs();
        let seq = self.inner.logid_seq.fetch_add(1, Ordering::Relaxed);
        Ok(endpoint.build_wire_request(&cfg, sess.as_ref(), now, seq)?)
    }

    /// Execute an [`Endpoint`] through the rate limiter, interceptor pipeline, and retry policy,
    /// returning the raw [`TransportResponse`].
    pub async fn execute_raw<E: Endpoint>(&self, endpoint: &E) -> Result<TransportResponse> {
        let mut attempt = 0u32;
        loop {
            attempt += 1;
            self.inner.rate_limiter.acquire(1).await;

            let mut wire = self.prepare(endpoint).await?;
            let req_ctx = RequestContext {
                endpoint: E::PATH,
                profile: E::PROFILE,
                attempt,
            };

            for interceptor in &self.inner.interceptors {
                interceptor.before_request(&req_ctx, &mut wire).await?;
            }

            let start = Instant::now();
            let send_res = self.inner.transport.send(wire).await;
            let elapsed = start.elapsed();

            match send_res {
                Ok(mut resp) => {
                    let resp_ctx = ResponseContext {
                        endpoint: E::PATH,
                        attempt,
                        elapsed,
                    };
                    for interceptor in &self.inner.interceptors {
                        interceptor.after_response(&resp_ctx, &mut resp).await?;
                    }
                    if !(200..300).contains(&resp.status) {
                        let body_text = resp.text();
                        let err = if (400..500).contains(&resp.status)
                            && let Some(api_err) = inspect_retryable_api_error(
                                E::PATH,
                                body_text.trim_start_matches('\u{FEFF}'),
                            ) {
                            api_err
                        } else {
                            Error::HttpStatus {
                                status: resp.status,
                                url: E::PATH.to_owned(),
                                body: truncate_body(&body_text, 512),
                            }
                        };
                        for interceptor in &self.inner.interceptors {
                            interceptor.on_error(&req_ctx, &err).await;
                        }
                        if let Some(delay) = self.inner.retry.next_delay(attempt, &err) {
                            tokio::time::sleep(delay).await;
                            continue;
                        }
                        return Err(err);
                    }
                    return Ok(resp);
                }
                Err(err) => {
                    for interceptor in &self.inner.interceptors {
                        interceptor.on_error(&req_ctx, &err).await;
                    }
                    if let Some(delay) = self.inner.retry.next_delay(attempt, &err) {
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                    return Err(err);
                }
            }
        }
    }

    /// Execute an [`Endpoint`] and deserialize its JSON response, retrying retryable Baidu
    /// `errno`/`error_code` responses (e.g. `31034` rate limit, `-1` transient server error).
    pub async fn execute<E: Endpoint>(&self, endpoint: &E) -> Result<E::Response> {
        let mut attempt = 0u32;
        loop {
            attempt += 1;
            let resp = self.execute_raw(endpoint).await?;
            let text = resp.text();
            let cleaned = text.trim_start_matches('\u{FEFF}');
            if let Some(api_err) = inspect_retryable_api_error(E::PATH, cleaned)
                && let Some(delay) = self.inner.retry.next_delay(attempt, &api_err)
            {
                let req_ctx = RequestContext {
                    endpoint: E::PATH,
                    profile: E::PROFILE,
                    attempt,
                };
                for interceptor in &self.inner.interceptors {
                    interceptor.on_error(&req_ctx, &api_err).await;
                }
                tokio::time::sleep(delay).await;
                continue;
            }
            return serde_json::from_str(cleaned)
                .map_err(|err| Error::Core(bdnd_core::Error::Json(err)));
        }
    }

    /// Execute an [`Endpoint`] and return the raw response body bytes.
    pub async fn execute_bytes<E: Endpoint>(&self, endpoint: &E) -> Result<bytes::Bytes> {
        Ok(self.execute_raw(endpoint).await?.body)
    }

    /// Execute an endpoint returning [`PanEnvelope<T>`], converting non-zero `errno` into [`Error::Api`].
    pub async fn execute_envelope<T, E>(&self, endpoint: &E) -> Result<T>
    where
        E: Endpoint<Response = PanEnvelope<T>>,
    {
        let env = self.execute(endpoint).await?;
        if env.errno != 0 {
            return Err(Error::Api {
                endpoint: E::PATH.to_owned(),
                code: env.errno,
                message: env.errmsg.unwrap_or_default(),
            });
        }
        Ok(env.payload)
    }

    /// Fetch an inclusive CDN byte range with retries and bandwidth throttling.
    pub async fn get_range_with_retry(
        &self,
        url: &str,
        user_agent: &str,
        start: u64,
        end: u64,
        extra_headers: &[(String, String)],
    ) -> Result<TransportResponse> {
        let mut attempt = 0u32;
        loop {
            attempt += 1;
            self.inner.rate_limiter.acquire(1).await;
            let res = self
                .inner
                .transport
                .get_range(url, user_agent, start, end, extra_headers)
                .await;
            match res {
                Ok(resp) => {
                    if !(200..300).contains(&resp.status) {
                        let err = Error::HttpStatus {
                            status: resp.status,
                            url: url.to_owned(),
                            body: truncate_body(&resp.text(), 256),
                        };
                        if let Some(delay) = self.inner.retry.next_delay(attempt, &err) {
                            tokio::time::sleep(delay).await;
                            continue;
                        }
                        return Err(err);
                    }
                    self.inner
                        .bandwidth_limiter
                        .acquire(resp.body.len() as u64)
                        .await;
                    return Ok(resp);
                }
                Err(err) => {
                    if let Some(delay) = self.inner.retry.next_delay(attempt, &err) {
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                    return Err(err);
                }
            }
        }
    }

    /// Ensure an authenticated session exists, returning [`Error::NotAuthenticated`] otherwise.
    pub async fn require_session(&self) -> Result<SessionState> {
        self.session().await.ok_or(Error::NotAuthenticated)
    }

    /// Authentication and session bootstrap service.
    pub fn auth(&self) -> AuthService {
        AuthService::new(self.clone())
    }

    /// File system, search, quota, and workspace diff service.
    pub fn fs(&self) -> FsService {
        FsService::new(self.clone())
    }

    /// Upload and download pipeline service.
    pub fn transfer(&self) -> TransferService {
        TransferService::new(self.clone())
    }

    /// Sharing service.
    pub fn share(&self) -> ShareService {
        ShareService::new(self.clone())
    }

    /// Recycle bin service.
    pub fn recycle(&self) -> RecycleService {
        RecycleService::new(self.clone())
    }

    /// Offline download (`cloud_dl`) service.
    pub fn cloud_dl(&self) -> CloudDlService {
        CloudDlService::new(self.clone())
    }

    /// Acceleration tickets and membership service.
    pub fn tickets(&self) -> TicketsService {
        TicketsService::new(self.clone())
    }

    /// Helper returning the configured `PcsKernel` `User-Agent` string.
    pub async fn kernel_user_agent(&self) -> String {
        let cfg = self.config().await;
        TransportProfile::PcsKernel.user_agent(&cfg)
    }
}

fn inspect_retryable_api_error(endpoint: &str, text: &str) -> Option<Error> {
    let val: serde_json::Value = serde_json::from_str(text).ok()?;
    let code = val
        .get("errno")
        .or_else(|| val.get("error_code"))
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
        })?;
    if code == 0 {
        return None;
    }
    let message = val
        .get("errmsg")
        .or_else(|| val.get("error_msg"))
        .or_else(|| val.get("show_msg"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_owned();
    Some(Error::Api {
        endpoint: endpoint.to_owned(),
        code,
        message,
    })
}

fn truncate_body(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_owned()
    } else {
        let mut end = max;
        while end > 0 && !s.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}...", &s[..end])
    }
}

/// Explicit device/protocol overrides preserved across [`BdndBuilder::build_and_load`].
#[derive(Debug, Clone, Default)]
struct DeviceOverrides {
    platform: Option<Platform>,
    os_ver: Option<String>,
    channel_id: Option<String>,
    win64: Option<bool>,
    devuid: Option<DevUid>,
    app_ver: Option<String>,
    sdk_ver: Option<String>,
    kernel_ver: Option<String>,
    eck: Option<u8>,
    ehps: Option<u8>,
    ndut_fmt: Option<String>,
}

impl DeviceOverrides {
    fn apply_to(&self, config: &mut ClientConfig, update_platform_channel: bool) {
        if let Some(p) = self.platform {
            config.platform = p;
            if update_platform_channel && self.channel_id.is_none() {
                config.channel_id = p.default_channel_id().to_owned();
            }
        }
        if let Some(ref v) = self.os_ver {
            config.os_ver = v.clone();
        }
        if let Some(ref v) = self.channel_id {
            config.channel_id = v.clone();
        }
        if let Some(w) = self.win64 {
            config.win64 = w;
        }
        if let Some(ref d) = self.devuid {
            config.devuid = d.clone();
        }
        if let Some(ref v) = self.app_ver {
            config.app_ver = v.clone();
        }
        if let Some(ref v) = self.sdk_ver {
            config.sdk_ver = v.clone();
        }
        if let Some(ref v) = self.kernel_ver {
            config.kernel_ver = v.clone();
        }
        if let Some(e) = self.eck {
            config.eck = e;
        }
        if let Some(e) = self.ehps {
            config.ehps = e;
        }
        if let Some(ref n) = self.ndut_fmt {
            config.ndut_fmt = Some(n.clone());
        }
    }
}

/// Fluent builder for customizing every layer of [`Bdnd`].
pub struct BdndBuilder {
    config: Option<ClientConfig>,
    overrides: DeviceOverrides,
    session: Option<SessionState>,
    dss: Option<DssDeviceCredentials>,
    store: Option<Arc<dyn SessionStore>>,
    transport: Option<Arc<dyn Transport>>,
    #[cfg(feature = "reqwest-transport")]
    proxy: Option<String>,
    #[cfg(feature = "reqwest-transport")]
    timeout: Option<Duration>,
    retry: Option<Arc<dyn RetryPolicy>>,
    rate_limiter: Option<Arc<dyn RateLimiter>>,
    bandwidth_limiter: Option<Arc<dyn RateLimiter>>,
    interceptors: Vec<Arc<dyn Interceptor>>,
    clock: Option<Arc<dyn Clock>>,
    url_selector: Option<Arc<dyn UrlSelector>>,
    server_selector: Option<Arc<dyn ServerSelector>>,
    checkpointer: Option<Arc<dyn TransferCheckpointer>>,
    transfer_defaults: TransferDefaults,
}

impl Default for BdndBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl BdndBuilder {
    pub fn new() -> Self {
        Self {
            config: None,
            overrides: DeviceOverrides::default(),
            session: None,
            dss: None,
            store: None,
            transport: None,
            #[cfg(feature = "reqwest-transport")]
            proxy: None,
            #[cfg(feature = "reqwest-transport")]
            timeout: None,
            retry: None,
            rate_limiter: None,
            bandwidth_limiter: None,
            interceptors: Vec::new(),
            clock: None,
            url_selector: None,
            server_selector: None,
            checkpointer: None,
            transfer_defaults: TransferDefaults::default(),
        }
    }

    /// Supply a complete [`ClientConfig`].
    pub fn client_config(mut self, config: ClientConfig) -> Self {
        self.config = Some(config);
        self
    }

    /// Override the desktop [`Platform`] when generating or loading a config.
    pub fn platform(mut self, platform: Platform) -> Self {
        self.overrides.platform = Some(platform);
        self
    }

    /// Override the numeric OS version string (e.g. `"10.0.22631"`, `"14.6.1"`).
    pub fn os_ver(mut self, os_ver: impl Into<String>) -> Self {
        self.overrides.os_ver = Some(os_ver.into());
        self
    }

    /// Override the installer distribution `channel_id`.
    pub fn channel_id(mut self, channel_id: impl Into<String>) -> Self {
        self.overrides.channel_id = Some(channel_id.into());
        self
    }

    /// Override the 64-bit Windows flag (`win64`).
    pub fn win64(mut self, win64: bool) -> Self {
        self.overrides.win64 = Some(win64);
        self
    }

    /// Supply a persistent [`DevUid`].
    pub fn devuid(mut self, devuid: DevUid) -> Self {
        self.overrides.devuid = Some(devuid);
        self
    }

    /// Override client version string (e.g. `"8.11.2.101"`).
    pub fn app_ver(mut self, app_ver: impl Into<String>) -> Self {
        self.overrides.app_ver = Some(app_ver.into());
        self
    }

    /// Override upload SDK version string (e.g. `"1.2.1.212"`).
    pub fn sdk_ver(mut self, sdk_ver: impl Into<String>) -> Self {
        self.overrides.sdk_ver = Some(sdk_ver.into());
        self
    }

    /// Override P2SP kernel version string (e.g. `"3.0.20.234"`).
    pub fn kernel_ver(mut self, kernel_ver: impl Into<String>) -> Self {
        self.overrides.kernel_ver = Some(kernel_ver.into());
        self
    }

    /// Set transit encryption request flag (`0` plaintext, `1` encrypted).
    pub fn eck(mut self, eck: u8) -> Self {
        self.overrides.eck = Some(eck);
        self.transfer_defaults.eck = eck;
        self
    }

    /// Set HTTPS locate flag (`ehps`).
    pub fn ehps(mut self, ehps: u8) -> Self {
        self.overrides.ehps = Some(ehps);
        self
    }

    /// Set optional PCS kernel `ndut_fmt` query parameter.
    pub fn ndut_fmt(mut self, ndut_fmt: impl Into<String>) -> Self {
        self.overrides.ndut_fmt = Some(ndut_fmt.into());
        self
    }

    /// Seed an initial [`SessionState`] in memory.
    pub fn session(mut self, session: SessionState) -> Self {
        self.session = Some(session);
        self
    }

    /// Seed optional [`DssDeviceCredentials`].
    pub fn dss_credentials(mut self, dss: DssDeviceCredentials) -> Self {
        self.dss = Some(dss);
        self
    }

    /// Plug in a custom [`SessionStore`].
    pub fn session_store(mut self, store: impl SessionStore + 'static) -> Self {
        self.store = Some(Arc::new(store));
        self
    }

    /// Plug in a shared [`SessionStore`].
    pub fn session_store_arc(mut self, store: Arc<dyn SessionStore>) -> Self {
        self.store = Some(store);
        self
    }

    /// Plug in a custom [`Transport`].
    pub fn transport(mut self, transport: impl Transport + 'static) -> Self {
        self.transport = Some(Arc::new(transport));
        self
    }

    /// Plug in a shared [`Transport`].
    pub fn transport_arc(mut self, transport: Arc<dyn Transport>) -> Self {
        self.transport = Some(transport);
        self
    }

    /// Wrap an existing `reqwest::Client` as the transport.
    #[cfg(feature = "reqwest-transport")]
    pub fn reqwest_client(mut self, client: reqwest::Client) -> Self {
        self.transport = Some(Arc::new(crate::transport::ReqwestTransport::from_client(
            client,
        )));
        self
    }

    /// Configure an HTTP/HTTPS/SOCKS proxy on the default `reqwest` transport.
    #[cfg(feature = "reqwest-transport")]
    pub fn proxy(mut self, proxy: impl Into<String>) -> Self {
        self.proxy = Some(proxy.into());
        self
    }

    /// Configure the request timeout on the default `reqwest` transport.
    #[cfg(feature = "reqwest-transport")]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Plug in a custom [`RetryPolicy`].
    pub fn retry_policy(mut self, policy: impl RetryPolicy + 'static) -> Self {
        self.retry = Some(Arc::new(policy));
        self
    }

    /// Plug in a custom request [`RateLimiter`].
    pub fn rate_limiter(mut self, limiter: impl RateLimiter + 'static) -> Self {
        self.rate_limiter = Some(Arc::new(limiter));
        self
    }

    /// Convenience helper setting a request-rate limit via [`TokenBucket::requests_per_sec`].
    pub fn max_requests_per_sec(self, rps: f64) -> Self {
        self.rate_limiter(TokenBucket::requests_per_sec(rps))
    }

    /// Plug in a custom transfer bandwidth [`RateLimiter`].
    pub fn bandwidth_limiter(mut self, limiter: impl RateLimiter + 'static) -> Self {
        self.bandwidth_limiter = Some(Arc::new(limiter));
        self
    }

    /// Convenience helper setting transfer bandwidth cap in bytes/sec.
    pub fn max_bytes_per_sec(self, bps: u64) -> Self {
        self.bandwidth_limiter(TokenBucket::bytes_per_sec(bps))
    }

    /// Append a request/response [`Interceptor`] to the middleware pipeline.
    pub fn interceptor(mut self, interceptor: impl Interceptor + 'static) -> Self {
        self.interceptors.push(Arc::new(interceptor));
        self
    }

    /// Plug in a custom [`Clock`].
    pub fn clock(mut self, clock: impl Clock + 'static) -> Self {
        self.clock = Some(Arc::new(clock));
        self
    }

    /// Plug in a custom download [`UrlSelector`].
    pub fn url_selector(mut self, selector: impl UrlSelector + 'static) -> Self {
        self.url_selector = Some(Arc::new(selector));
        self
    }

    /// Plug in a custom upload [`ServerSelector`].
    pub fn server_selector(mut self, selector: impl ServerSelector + 'static) -> Self {
        self.server_selector = Some(Arc::new(selector));
        self
    }

    /// Plug in a custom [`TransferCheckpointer`].
    pub fn checkpointer(mut self, checkpointer: impl TransferCheckpointer + 'static) -> Self {
        self.checkpointer = Some(Arc::new(checkpointer));
        self
    }

    /// Override [`TransferDefaults`].
    pub fn transfer_defaults(mut self, defaults: TransferDefaults) -> Self {
        self.transfer_defaults = defaults;
        self
    }

    /// Build a [`Bdnd`] instance without loading from [`SessionStore`].
    pub fn build(self) -> Result<Bdnd> {
        let mut config = match self.config {
            Some(c) => c,
            None => {
                let plat = self.overrides.platform.unwrap_or(Platform::Windows);
                let devuid = match self.overrides.devuid {
                    Some(ref d) => d.clone(),
                    None => generate_random_devuid(plat)?,
                };
                let mut c = ClientConfig::windows_default(devuid);
                c.platform = plat;
                c.channel_id = plat.default_channel_id().to_owned();
                c
            }
        };
        self.overrides.apply_to(&mut config, false);

        let transport: Arc<dyn Transport> = match self.transport {
            Some(t) => t,
            None => {
                #[cfg(feature = "reqwest-transport")]
                {
                    let mut tb = crate::transport::ReqwestTransport::builder();
                    if let Some(proxy) = self.proxy {
                        tb = tb.proxy(proxy);
                    }
                    if let Some(timeout) = self.timeout {
                        tb = tb.timeout(timeout);
                    }
                    Arc::new(tb.build()?)
                }
                #[cfg(not(feature = "reqwest-transport"))]
                {
                    return Err(Error::Config(
                        "no transport configured and `reqwest-transport` feature is disabled"
                            .into(),
                    ));
                }
            }
        };

        let store = self
            .store
            .unwrap_or_else(|| Arc::new(MemorySessionStore::new()));
        let retry = self
            .retry
            .unwrap_or_else(|| Arc::new(ExponentialBackoff::default()));
        let rate_limiter = self.rate_limiter.unwrap_or_else(|| Arc::new(NoRateLimit));
        let bandwidth_limiter = self
            .bandwidth_limiter
            .unwrap_or_else(|| Arc::new(NoRateLimit));
        let clock = self.clock.unwrap_or_else(|| Arc::new(SystemClock));
        let url_selector = self
            .url_selector
            .unwrap_or_else(|| Arc::new(RankUrlSelector::default()));
        let server_selector = self
            .server_selector
            .unwrap_or_else(|| Arc::new(DefaultServerSelector));
        let checkpointer = self
            .checkpointer
            .unwrap_or_else(|| Arc::new(NoopCheckpointer));

        Ok(Bdnd {
            inner: Arc::new(BdndInner {
                config: RwLock::new(config),
                session: RwLock::new(self.session),
                dss: RwLock::new(self.dss),
                store,
                transport,
                retry,
                rate_limiter,
                bandwidth_limiter,
                interceptors: self.interceptors,
                clock,
                url_selector,
                server_selector,
                checkpointer,
                transfer_defaults: self.transfer_defaults,
                logid_seq: AtomicU32::new(100_000),
            }),
        })
    }

    /// Build a [`Bdnd`] instance, load any stored profile from [`SessionStore`], and re-apply
    /// any explicit builder device overrides so config files and CLI flags always take effect.
    pub async fn build_and_load(self) -> Result<Bdnd> {
        let overrides = self.overrides.clone();
        let client = self.build()?;
        if client.load_session().await?.is_some() {
            let mut cfg = client.config().await;
            overrides.apply_to(&mut cfg, true);
            client.set_config(cfg).await;
        }
        Ok(client)
    }
}
