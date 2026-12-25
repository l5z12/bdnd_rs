//! First-class [`Endpoint`] trait, [`Params`] builder, and [`WireRequest`] materializer.
//!
//! Every typed API request struct implements [`Endpoint`], declaring its exact HTTP method,
//! [`TransportProfile`], path, query parameters, and body.
//! Calling [`Endpoint::build_wire_request`] materializes the full resolved HTTP request (host,
//! `User-Agent`, `Cookie`, percent-encoded query parameters, and automatic signing suffix) without
//! performing network I/O; useful both for the async client and for deterministic unit tests.

use crate::crypto::{
    KERNEL_DEFAULT_PSIGN_SK, compute_desktop_rand, compute_desktop_rand2, compute_kernel_rand,
    compute_logid_raw, compute_psign,
};
use crate::error::{Error, Result};
use crate::profile::{ClientConfig, SigningScheme, TransportProfile};
use crate::session::SessionState;
use crate::types::{AppId, JsonString, VipType, percent_encode_utf8};
use http::Method;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::borrow::Cow;
use std::fmt;

/// Ergonomic builder for ordered, unencoded HTTP query or form key-value pairs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Params(Vec<(Cow<'static, str>, String)>);

impl Params {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn push(&mut self, key: &'static str, value: impl fmt::Display) -> &mut Self {
        self.0.push((Cow::Borrowed(key), value.to_string()));
        self
    }

    pub fn push_bool(&mut self, key: &'static str, value: bool) -> &mut Self {
        self.push(key, u8::from(value))
    }

    pub fn push_opt<T: fmt::Display>(&mut self, key: &'static str, value: Option<T>) -> &mut Self {
        if let Some(val) = value {
            self.push(key, val);
        }
        self
    }

    pub fn push_json<T: Serialize>(&mut self, key: &'static str, value: &T) -> Result<&mut Self> {
        let encoded = JsonString(value).to_json_string()?;
        self.0.push((Cow::Borrowed(key), encoded));
        Ok(self)
    }

    pub fn push_csv<T: fmt::Display>(&mut self, key: &'static str, values: &[T]) -> &mut Self {
        let joined = values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        self.0.push((Cow::Borrowed(key), joined));
        self
    }

    pub fn push_owned(&mut self, key: impl Into<String>, value: impl fmt::Display) -> &mut Self {
        self.0.push((Cow::Owned(key.into()), value.to_string()));
        self
    }

    pub fn extend_map(&mut self, map: &std::collections::BTreeMap<String, String>) -> &mut Self {
        for (k, v) in map {
            self.0.push((Cow::Owned(k.clone()), v.clone()));
        }
        self
    }

    pub fn extend_opt_map(
        &mut self,
        map: Option<&std::collections::BTreeMap<String, String>>,
    ) -> &mut Self {
        if let Some(m) = map {
            self.extend_map(m);
        }
        self
    }

    pub fn into_vec(self) -> Vec<(Cow<'static, str>, String)> {
        self.0
    }

    pub fn into_form(self) -> RequestBody {
        RequestBody::Form(self.0)
    }
}

/// Deterministic multipart boundary for [`RequestBody::MultipartFile`].
const MULTIPART_BOUNDARY: &str = "----bdndFormBoundary7MA4YWxkTrZu0gW";
pub(crate) const MULTIPART_CONTENT_TYPE: &str =
    "multipart/form-data; boundary=----bdndFormBoundary7MA4YWxkTrZu0gW";

/// Encoded request body for an [`Endpoint`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestBody {
    /// No body (typical for `GET`).
    None,
    /// `application/x-www-form-urlencoded` key/value pairs (each value percent-encoded on the wire).
    Form(Vec<(Cow<'static, str>, String)>),
    /// `application/json` body.
    Json(serde_json::Value),
    /// Raw bytes (`application/octet-stream` or custom content type).
    RawBytes {
        content_type: &'static str,
        bytes: Vec<u8>,
    },
    /// `multipart/form-data` single file part (used by PCS `superfile2` chunk uploads).
    MultipartFile {
        field_name: &'static str,
        file_name: &'static str,
        content_type: &'static str,
        bytes: Vec<u8>,
    },
}

/// Fully resolved HTTP wire request ready for inspection or execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireRequest {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: RequestBody,
}

impl WireRequest {
    /// Serialize the request body into wire bytes (and its `Content-Type` header if applicable).
    pub fn body_bytes(&self) -> Option<(&'static str, Vec<u8>)> {
        match &self.body {
            RequestBody::None => None,
            RequestBody::Form(pairs) => {
                let encoded = pairs
                    .iter()
                    .map(|(k, v)| format!("{}={}", percent_encode_utf8(k), percent_encode_utf8(v)))
                    .collect::<Vec<_>>()
                    .join("&");
                Some(("application/x-www-form-urlencoded", encoded.into_bytes()))
            }
            RequestBody::Json(val) => Some((
                "application/json",
                serde_json::to_vec(val).unwrap_or_default(),
            )),
            RequestBody::RawBytes {
                content_type,
                bytes,
            } => Some((content_type, bytes.clone())),
            RequestBody::MultipartFile {
                field_name,
                file_name,
                content_type,
                bytes,
            } => {
                let mut buf = Vec::with_capacity(bytes.len() + 256);
                buf.extend_from_slice(
                    format!(
                        "--{MULTIPART_BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field_name}\"; filename=\"{file_name}\"\r\nContent-Type: {content_type}\r\n\r\n"
                    )
                    .as_bytes(),
                );
                buf.extend_from_slice(bytes);
                buf.extend_from_slice(format!("\r\n--{MULTIPART_BOUNDARY}--\r\n").as_bytes());
                Some((MULTIPART_CONTENT_TYPE, buf))
            }
        }
    }
}

/// Declarative contract for a single Baidu Netdisk HTTP endpoint.
pub trait Endpoint {
    /// HTTP method (`GET`, `POST`, etc.).
    const METHOD: Method;
    /// Subsystem transport profile (fixes host, `User-Agent`, cookies, and automatic signing suffix).
    const PROFILE: TransportProfile;
    /// URL path starting with `/` (without query string).
    const PATH: &'static str;

    /// Deserialized response type.
    type Response: DeserializeOwned;

    /// Optional host override (e.g. an upload server returned by `locateupload`).
    fn host_override(&self) -> Option<&str> {
        None
    }

    /// Endpoint-specific query parameters (unencoded key/value pairs).
    ///
    /// Encoding (`percent_encode_utf8`) and profile signing suffixes are applied automatically by
    /// [`Self::build_wire_request`].
    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        Ok(Vec::new())
    }

    /// Endpoint-specific request body.
    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::None)
    }

    /// Additional endpoint-specific HTTP headers (beyond `User-Agent`, `Accept*`, `Cookie`, `Content-Type`).
    fn extra_headers(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Whether to automatically append `bdstoken=<session.bdstoken>` to the query string when
    /// authenticated and not already present.
    fn include_bdstoken(&self) -> bool {
        false
    }

    /// Materialize the full resolved HTTP [`WireRequest`].
    ///
    /// - `session` is required for profiles that send cookies or signed suffixes (`PanDesktop`,
    ///   `PanBootstrap`, `BnusdkPan`, `BnusdkPcs`, `PcsKernel`, `DssPush`).
    /// - `unix_secs` and `rand_u32` are injected explicitly for deterministic signing & testing.
    fn build_wire_request(
        &self,
        cfg: &ClientConfig,
        session: Option<&SessionState>,
        unix_secs: u64,
        rand_u32: u32,
    ) -> Result<WireRequest> {
        let base = self
            .host_override()
            .unwrap_or_else(|| Self::PROFILE.host().base_url())
            .trim_end_matches('/');

        let mut query = self.query_params()?;
        if self.include_bdstoken()
            && let Some(sess) = session
            && !sess.bdstoken.is_empty()
            && !query.iter().any(|(k, _)| k == "bdstoken")
        {
            query.push((Cow::Borrowed("bdstoken"), sess.bdstoken.clone()));
        }
        let scheme = Self::PROFILE.signing_scheme();
        append_signing_suffix(scheme, &mut query, cfg, session, unix_secs, rand_u32)?;

        let url = if query.is_empty() {
            format!("{base}{}", Self::PATH)
        } else if scheme == SigningScheme::PcsKernelRand {
            let mut encoded: Vec<(String, String)> = query
                .iter()
                .map(|(k, v)| (percent_encode_utf8(k), percent_encode_utf8(v)))
                .collect();
            encoded.sort_by(|(a, _), (b, _)| a.cmp(b));
            let psign = compute_psign(&encoded, KERNEL_DEFAULT_PSIGN_SK);
            encoded.push(("psign".to_owned(), psign));
            let qs = encoded
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("&");
            format!("{base}{}?{qs}", Self::PATH)
        } else {
            let qs = query
                .iter()
                .map(|(k, v)| format!("{}={}", percent_encode_utf8(k), percent_encode_utf8(v)))
                .collect::<Vec<_>>()
                .join("&");
            format!("{base}{}?{qs}", Self::PATH)
        };

        let mut headers = vec![
            ("User-Agent".to_owned(), Self::PROFILE.user_agent(cfg)),
            ("Accept".to_owned(), "*/*".to_owned()),
            ("Accept-Language".to_owned(), "zh-CN".to_owned()),
        ];

        if Self::PROFILE.sends_netdisk_cookies()
            && let Some(sess) = session
        {
            let cookie = sess
                .cookies
                .to_cookie_header_with_ndut(cfg.ndut_fmt.as_deref());
            headers.push(("Cookie".to_owned(), cookie));
        }

        let body = self.body()?;
        match &body {
            RequestBody::None => {}
            RequestBody::Form(_) => {
                headers.push((
                    "Content-Type".to_owned(),
                    "application/x-www-form-urlencoded".to_owned(),
                ));
            }
            RequestBody::Json(_) => {
                headers.push(("Content-Type".to_owned(), "application/json".to_owned()));
            }
            RequestBody::RawBytes { content_type, .. } => {
                headers.push(("Content-Type".to_owned(), (*content_type).to_owned()));
            }
            RequestBody::MultipartFile { .. } => {
                headers.push(("Content-Type".to_owned(), MULTIPART_CONTENT_TYPE.to_owned()));
            }
        }

        for (k, v) in self.extra_headers() {
            if k.eq_ignore_ascii_case("cookie")
                && let Some((_, existing)) = headers
                    .iter_mut()
                    .find(|(hk, _)| hk.eq_ignore_ascii_case("cookie"))
            {
                if !existing.is_empty() && !v.is_empty() {
                    existing.push(';');
                }
                existing.push_str(&v);
            } else {
                headers.push((k, v));
            }
        }

        Ok(WireRequest {
            method: Self::METHOD,
            url,
            headers,
            body,
        })
    }
}

fn append_signing_suffix(
    scheme: SigningScheme,
    query: &mut Vec<(Cow<'static, str>, String)>,
    cfg: &ClientConfig,
    session: Option<&SessionState>,
    unix_secs: u64,
    rand_u32: u32,
) -> Result<()> {
    match scheme {
        SigningScheme::None => {}
        SigningScheme::PanDesktopCommon => {
            let has_clienttype = query.iter().any(|(k, _)| k == "clienttype");
            let logid = compute_logid_raw(unix_secs, rand_u32);
            let vip = session.map_or(VipType::Normal, |s| s.vip);
            let vip_level = session.map_or(0, |s| s.vip_level);

            let mut suffix = Params::new();
            if !has_clienttype {
                suffix.push("clienttype", cfg.client_type());
            }
            suffix
                .push("channel", cfg.channel())
                .push("version", &cfg.app_ver)
                .push("devuid", &cfg.devuid);
            if cfg.win64 {
                suffix.push("win64", 1);
            }
            suffix
                .push("vip", vip)
                .push("vip_level", vip_level)
                .push("logid", logid);
            query.extend(suffix.into_vec());
        }
        SigningScheme::PanDesktopRand2 => {
            let sess = session.ok_or(Error::MissingSessionState("SessionState"))?;
            let uid = sess.effective_uid();
            let rand = compute_desktop_rand(
                &sess.cookies.bduss,
                uid,
                &sess.sign_key,
                unix_secs,
                &cfg.devuid,
            );
            let rand2 = compute_desktop_rand2(
                &sess.cookies.bduss,
                uid,
                &sess.sign_key,
                unix_secs,
                &cfg.devuid,
                cfg.client_type().as_u8(),
                &cfg.app_ver,
            );
            let logid = compute_logid_raw(unix_secs, rand_u32);

            let mut suffix = Params::new();
            suffix
                .push("clienttype", cfg.client_type())
                .push("channel", cfg.channel())
                .push("version", &cfg.app_ver)
                .push("devuid", &cfg.devuid);
            if cfg.win64 {
                suffix.push("win64", 1);
            }
            suffix
                .push("rand", rand)
                .push("time", unix_secs)
                .push("rand2", rand2)
                .push("vip", sess.vip)
                .push("vip_level", sess.vip_level)
                .push("logid", logid);
            query.extend(suffix.into_vec());
        }
        SigningScheme::BnusdkRand2 => {
            let sess = session.ok_or(Error::MissingSessionState("SessionState"))?;
            let uid = sess.effective_uid();
            let has_app_id = query.iter().any(|(k, _)| k == "app_id");
            let rand = compute_desktop_rand(
                &sess.cookies.bduss,
                uid,
                &sess.sign_key,
                unix_secs,
                &cfg.devuid,
            );
            let rand2 = compute_desktop_rand2(
                &sess.cookies.bduss,
                uid,
                &sess.sign_key,
                unix_secs,
                &cfg.devuid,
                cfg.client_type().as_u8(),
                &cfg.app_ver,
            );
            let logid = compute_logid_raw(unix_secs, rand_u32);

            let mut suffix = Params::new();
            if !has_app_id {
                suffix.push("app_id", AppId::Personal);
            }
            suffix
                .push("clienttype", cfg.client_type())
                .push("version", &cfg.app_ver)
                .push("devuid", &cfg.devuid)
                .push("channel", cfg.channel())
                .push("rand", rand)
                .push("time", unix_secs)
                .push("rand2", rand2)
                .push("vip", sess.vip)
                .push("logid", logid);
            query.extend(suffix.into_vec());
        }
        SigningScheme::PcsKernelRand => {
            let sess = session.ok_or(Error::MissingSessionState("SessionState"))?;
            let mut suffix = Params::new();
            suffix
                .push("clienttype", cfg.client_type())
                .push("version", &cfg.kernel_ver)
                .push("time", unix_secs);
            if !sess.sign_key.is_empty() {
                let kernel_rand = compute_kernel_rand(
                    &sess.cookies.bduss,
                    sess.effective_uid(),
                    Some(sess.sign_key.as_str()),
                    unix_secs,
                    &cfg.devuid,
                );
                suffix.push("rand", kernel_rand);
            }
            suffix.push("devuid", &cfg.devuid);
            if let Some(ndut) = cfg.ndut_fmt.as_deref().filter(|s| !s.is_empty()) {
                suffix.push("ndut_fmt", ndut);
            }
            suffix.push("channel", 0).push("version_app", &cfg.app_ver);
            query.extend(suffix.into_vec());
        }
    }
    Ok(())
}
