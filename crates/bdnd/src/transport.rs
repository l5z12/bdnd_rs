//! Pluggable HTTP transport abstraction and default `reqwest` implementation.

use crate::error::{Error, Result};
use async_trait::async_trait;
use bdnd_core::WireRequest;
use bytes::Bytes;
use http::HeaderMap;
use serde::de::DeserializeOwned;
use std::time::Duration;

/// Raw HTTP response returned by a [`Transport`].
#[derive(Debug, Clone)]
pub struct TransportResponse {
    /// HTTP status code (e.g. `200`, `206`).
    pub status: u16,
    /// Response headers.
    pub headers: HeaderMap,
    /// Raw response body bytes.
    pub body: Bytes,
}

impl TransportResponse {
    /// Look up the first header value by name (case-insensitive) as UTF-8.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    /// Decode the body as lossy UTF-8 text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// Deserialize the body as JSON (stripping a leading UTF-8 BOM if present).
    pub fn json<T: DeserializeOwned>(&self) -> Result<T> {
        let slice = self
            .body
            .strip_prefix(&[0xEF, 0xBB, 0xBF])
            .unwrap_or(&self.body);
        serde_json::from_slice(slice).map_err(|err| Error::Core(bdnd_core::Error::Json(err)))
    }
}

/// Pluggable async HTTP transport executed by [`crate::Bdnd`].
///
/// Implement this trait to plug in a custom HTTP client, proxy stack, HAR replayer, or
/// deterministic test mock.
#[async_trait]
pub trait Transport: Send + Sync {
    /// Send a fully materialized [`WireRequest`].
    async fn send(&self, req: WireRequest) -> Result<TransportResponse>;

    /// Fetch an inclusive HTTP byte range `[start, end]` from a CDN URL, preserving `User-Agent`,
    /// `Range`, and any `extra_headers` across cross-origin redirects.
    async fn get_range(
        &self,
        url: &str,
        user_agent: &str,
        start: u64,
        end: u64,
        extra_headers: &[(String, String)],
    ) -> Result<TransportResponse>;
}

/// Default `reqwest`-backed [`Transport`].
#[cfg(feature = "reqwest-transport")]
#[derive(Debug, Clone)]
pub struct ReqwestTransport {
    client: reqwest::Client,
    no_redirect_client: reqwest::Client,
    default_headers: Vec<(String, String)>,
    max_redirects: usize,
}

#[cfg(feature = "reqwest-transport")]
impl ReqwestTransport {
    /// Create a default `reqwest` transport with a 60s request timeout and 10 max CDN redirects.
    pub fn new() -> Result<Self> {
        Self::builder().build()
    }

    /// Create a transport wrapping an existing `reqwest::Client`.
    ///
    /// Note: CDN range redirects follow `reqwest`'s configured policy unless built with
    /// [`Self::builder`].
    pub fn from_client(client: reqwest::Client) -> Self {
        Self {
            no_redirect_client: client.clone(),
            client,
            default_headers: Vec::new(),
            max_redirects: 10,
        }
    }

    /// Start configuring a [`ReqwestTransport`] via [`ReqwestTransportBuilder`].
    pub fn builder() -> ReqwestTransportBuilder {
        ReqwestTransportBuilder::default()
    }
}

#[cfg(feature = "reqwest-transport")]
impl Default for ReqwestTransport {
    fn default() -> Self {
        Self::new().expect("default reqwest transport")
    }
}

/// Builder for [`ReqwestTransport`].
#[cfg(feature = "reqwest-transport")]
#[derive(Debug, Clone)]
pub struct ReqwestTransportBuilder {
    timeout: Option<Duration>,
    connect_timeout: Option<Duration>,
    proxy: Option<String>,
    no_proxy: bool,
    danger_accept_invalid_certs: bool,
    default_headers: Vec<(String, String)>,
    max_redirects: usize,
}

#[cfg(feature = "reqwest-transport")]
impl Default for ReqwestTransportBuilder {
    fn default() -> Self {
        Self {
            timeout: Some(Duration::from_secs(60)),
            connect_timeout: Some(Duration::from_secs(15)),
            proxy: None,
            no_proxy: false,
            danger_accept_invalid_certs: false,
            default_headers: Vec::new(),
            max_redirects: 10,
        }
    }
}

#[cfg(feature = "reqwest-transport")]
impl ReqwestTransportBuilder {
    /// Overall request timeout.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// TCP/TLS connect timeout.
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = Some(timeout);
        self
    }

    /// HTTP/HTTPS/SOCKS proxy URL (e.g. `http://127.0.0.1:8080`).
    pub fn proxy(mut self, url: impl Into<String>) -> Self {
        self.proxy = Some(url.into());
        self
    }

    /// Disable system/environment proxies.
    pub fn no_proxy(mut self) -> Self {
        self.no_proxy = true;
        self
    }

    /// Disable TLS certificate verification (for debugging proxies only).
    pub fn danger_accept_invalid_certs(mut self, accept: bool) -> Self {
        self.danger_accept_invalid_certs = accept;
        self
    }

    /// Append a default header to every request if not already set.
    pub fn default_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.default_headers.push((name.into(), value.into()));
        self
    }

    /// Maximum number of manual redirects followed for [`Transport::get_range`].
    pub fn max_redirects(mut self, max: usize) -> Self {
        self.max_redirects = max;
        self
    }

    /// Build the [`ReqwestTransport`].
    pub fn build(self) -> Result<ReqwestTransport> {
        let make_builder = || -> Result<reqwest::ClientBuilder> {
            let mut b = reqwest::Client::builder();
            if let Some(t) = self.timeout {
                b = b.timeout(t);
            }
            if let Some(ct) = self.connect_timeout {
                b = b.connect_timeout(ct);
            }
            if self.no_proxy {
                b = b.no_proxy();
            } else if let Some(ref p) = self.proxy {
                let proxy = reqwest::Proxy::all(p)
                    .map_err(|e| Error::Config(format!("invalid proxy `{p}`: {e}")))?;
                b = b.proxy(proxy);
            }
            if self.danger_accept_invalid_certs {
                b = b.danger_accept_invalid_certs(true);
            }
            Ok(b)
        };

        let client = make_builder()?
            .redirect(reqwest::redirect::Policy::limited(self.max_redirects))
            .build()
            .map_err(|e| Error::Transport(e.to_string()))?;
        let no_redirect_client = make_builder()?
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| Error::Transport(e.to_string()))?;

        Ok(ReqwestTransport {
            client,
            no_redirect_client,
            default_headers: self.default_headers,
            max_redirects: self.max_redirects,
        })
    }
}

#[cfg(feature = "reqwest-transport")]
#[async_trait]
impl Transport for ReqwestTransport {
    async fn send(&self, req: WireRequest) -> Result<TransportResponse> {
        let mut builder = self.client.request(req.method.clone(), &req.url);
        for (k, v) in &self.default_headers {
            if !req.headers.iter().any(|(hk, _)| hk.eq_ignore_ascii_case(k)) {
                builder = builder.header(k.as_str(), v.as_str());
            }
        }
        for (k, v) in &req.headers {
            builder = builder.header(k.as_str(), v.as_str());
        }
        if let Some((_ct, bytes)) = req.body_bytes() {
            builder = builder.body(bytes);
        }
        let resp = builder
            .send()
            .await
            .map_err(|e| Error::Transport(e.to_string()))?;
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let body = resp
            .bytes()
            .await
            .map_err(|e| Error::Transport(e.to_string()))?;
        Ok(TransportResponse {
            status,
            headers,
            body,
        })
    }

    async fn get_range(
        &self,
        url: &str,
        user_agent: &str,
        start: u64,
        end: u64,
        extra_headers: &[(String, String)],
    ) -> Result<TransportResponse> {
        let mut current = url.to_owned();
        let range_val = format!("bytes={start}-{end}");
        let mut redirect_cookies: Vec<String> = Vec::new();

        for hop in 0..=self.max_redirects {
            let mut builder = self
                .no_redirect_client
                .get(&current)
                .header("User-Agent", user_agent)
                .header("Range", &range_val);
            for (k, v) in &self.default_headers {
                if !k.eq_ignore_ascii_case("user-agent")
                    && !k.eq_ignore_ascii_case("range")
                    && !extra_headers
                        .iter()
                        .any(|(hk, _)| hk.eq_ignore_ascii_case(k))
                {
                    builder = builder.header(k.as_str(), v.as_str());
                }
            }
            let mut merged_cookie: Option<String> = None;
            for (k, v) in extra_headers {
                if k.eq_ignore_ascii_case("cookie") {
                    match &mut merged_cookie {
                        Some(existing) => {
                            if !existing.is_empty() && !v.is_empty() {
                                existing.push(';');
                            }
                            existing.push_str(v);
                        }
                        None => merged_cookie = Some(v.clone()),
                    }
                } else {
                    builder = builder.header(k.as_str(), v.as_str());
                }
            }
            if !redirect_cookies.is_empty() {
                let extra_ck = redirect_cookies.join("; ");
                match &mut merged_cookie {
                    Some(existing) => {
                        if !existing.is_empty() {
                            existing.push_str("; ");
                        }
                        existing.push_str(&extra_ck);
                    }
                    None => merged_cookie = Some(extra_ck),
                }
            }
            if let Some(cookie) = merged_cookie {
                builder = builder.header("Cookie", cookie);
            }
            let resp = builder
                .send()
                .await
                .map_err(|e| Error::Transport(e.to_string()))?;
            let status = resp.status().as_u16();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                if hop == self.max_redirects {
                    return Err(Error::Transport(format!(
                        "too many redirects ({}) fetching {url}",
                        self.max_redirects
                    )));
                }
                for val in resp.headers().get_all(http::header::SET_COOKIE) {
                    if let Ok(raw) = val.to_str()
                        && let Some(pair) = raw.split(';').next()
                        && !pair.trim().is_empty()
                    {
                        redirect_cookies.push(pair.trim().to_owned());
                    }
                }
                let loc = resp
                    .headers()
                    .get(http::header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| {
                        Error::Transport(format!("redirect {status} missing Location header"))
                    })?;
                current = url::Url::parse(&current)
                    .map_err(|e| Error::Core(bdnd_core::Error::Url(e)))?
                    .join(loc)
                    .map_err(|e| Error::Core(bdnd_core::Error::Url(e)))?
                    .to_string();
                continue;
            }
            let headers = resp.headers().clone();
            let body = resp
                .bytes()
                .await
                .map_err(|e| Error::Transport(e.to_string()))?;
            return Ok(TransportResponse {
                status,
                headers,
                body,
            });
        }
        Err(Error::Transport("redirect loop exhausted".to_owned()))
    }
}
