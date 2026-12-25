//! Request/response interceptor pipeline for logging, headers, query injection, and hooks.

use crate::error::{Error, Result};
use crate::transport::TransportResponse;
use async_trait::async_trait;
use bdnd_core::{TransportProfile, WireRequest};
use std::time::Duration;
use url::Url;

/// Metadata passed into [`Interceptor::before_request`].
#[derive(Debug, Clone)]
pub struct RequestContext {
    /// Endpoint path (e.g. `"/api/list"`).
    pub endpoint: &'static str,
    /// Transport profile used by the endpoint.
    pub profile: TransportProfile,
    /// 1-based attempt number for this request.
    pub attempt: u32,
}

/// Metadata passed into [`Interceptor::after_response`].
#[derive(Debug, Clone)]
pub struct ResponseContext {
    /// Endpoint path.
    pub endpoint: &'static str,
    /// 1-based attempt number.
    pub attempt: u32,
    /// Wall-clock elapsed time for the transport round-trip.
    pub elapsed: Duration,
}

/// Middleware hook invoked around every HTTP call made by [`crate::Bdnd`].
#[async_trait]
pub trait Interceptor: Send + Sync {
    /// Mutate or inspect a [`WireRequest`] before it is dispatched.
    async fn before_request(&self, _ctx: &RequestContext, _req: &mut WireRequest) -> Result<()> {
        Ok(())
    }

    /// Inspect or transform a [`TransportResponse`] after receiving it.
    async fn after_response(
        &self,
        _ctx: &ResponseContext,
        _resp: &mut TransportResponse,
    ) -> Result<()> {
        Ok(())
    }

    /// Observe a transport or HTTP error on a given attempt.
    async fn on_error(&self, _ctx: &RequestContext, _err: &Error) {}
}

/// Adds or replaces an HTTP header on every outgoing request.
#[derive(Debug, Clone)]
pub struct HeaderInterceptor {
    name: String,
    value: String,
    overwrite: bool,
}

impl HeaderInterceptor {
    /// Set a header (replacing any existing header with the same name).
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            overwrite: true,
        }
    }

    /// Only add the header when it is not already present.
    pub fn if_absent(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            overwrite: false,
        }
    }
}

#[async_trait]
impl Interceptor for HeaderInterceptor {
    async fn before_request(&self, _ctx: &RequestContext, req: &mut WireRequest) -> Result<()> {
        if let Some(pos) = req
            .headers
            .iter()
            .position(|(k, _)| k.eq_ignore_ascii_case(&self.name))
        {
            if self.overwrite {
                req.headers[pos].1 = self.value.clone();
            }
        } else {
            req.headers.push((self.name.clone(), self.value.clone()));
        }
        Ok(())
    }
}

/// Appends a query parameter to every outgoing request URL.
#[derive(Debug, Clone)]
pub struct QueryParamInterceptor {
    key: String,
    value: String,
}

impl QueryParamInterceptor {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

#[async_trait]
impl Interceptor for QueryParamInterceptor {
    async fn before_request(&self, _ctx: &RequestContext, req: &mut WireRequest) -> Result<()> {
        let mut parsed = Url::parse(&req.url).map_err(|e| Error::Core(bdnd_core::Error::Url(e)))?;
        parsed.query_pairs_mut().append_pair(&self.key, &self.value);
        req.url = parsed.to_string();
        Ok(())
    }
}

/// Built-in `tracing` interceptor logging method, URL (with secrets redacted), status, and timing.
#[derive(Debug, Default, Clone)]
pub struct TracingInterceptor;

fn redact_url(raw: &str) -> String {
    let Ok(mut parsed) = Url::parse(raw) else {
        return raw.to_owned();
    };
    let pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .map(|(k, v)| {
            let redacted = if matches!(
                k.to_ascii_lowercase().as_str(),
                "bduss" | "stoken" | "ptoken" | "sig" | "sign" | "sekey" | "randsk"
            ) {
                "***".to_owned()
            } else {
                v.into_owned()
            };
            (k.into_owned(), redacted)
        })
        .collect();
    if !pairs.is_empty() {
        parsed.query_pairs_mut().clear().extend_pairs(pairs);
    }
    parsed.to_string()
}

#[async_trait]
impl Interceptor for TracingInterceptor {
    async fn before_request(&self, ctx: &RequestContext, req: &mut WireRequest) -> Result<()> {
        tracing::debug!(
            endpoint = ctx.endpoint,
            attempt = ctx.attempt,
            method = %req.method,
            url = %redact_url(&req.url),
            "sending bdnd request"
        );
        Ok(())
    }

    async fn after_response(
        &self,
        ctx: &ResponseContext,
        resp: &mut TransportResponse,
    ) -> Result<()> {
        tracing::debug!(
            endpoint = ctx.endpoint,
            attempt = ctx.attempt,
            status = resp.status,
            elapsed_ms = ctx.elapsed.as_millis() as u64,
            bytes = resp.body.len(),
            "received bdnd response"
        );
        Ok(())
    }

    async fn on_error(&self, ctx: &RequestContext, err: &Error) {
        tracing::warn!(
            endpoint = ctx.endpoint,
            attempt = ctx.attempt,
            error = %err,
            "bdnd request failed"
        );
    }
}

/// Closure-based [`Interceptor`] running before every request.
pub struct FnBeforeInterceptor<F>(pub F);

#[async_trait]
impl<F> Interceptor for FnBeforeInterceptor<F>
where
    F: Fn(&RequestContext, &mut WireRequest) -> Result<()> + Send + Sync,
{
    async fn before_request(&self, ctx: &RequestContext, req: &mut WireRequest) -> Result<()> {
        (self.0)(ctx, req)
    }
}

/// Closure-based [`Interceptor`] running after every response.
pub struct FnAfterInterceptor<F>(pub F);

#[async_trait]
impl<F> Interceptor for FnAfterInterceptor<F>
where
    F: Fn(&ResponseContext, &mut TransportResponse) -> Result<()> + Send + Sync,
{
    async fn after_response(
        &self,
        ctx: &ResponseContext,
        resp: &mut TransportResponse,
    ) -> Result<()> {
        (self.0)(ctx, resp)
    }
}
