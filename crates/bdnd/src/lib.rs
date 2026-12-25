//! # `bdnd` — Customizable High-Level Baidu Netdisk SDK
//!
//! Built directly on top of [`bdnd_core`], `bdnd` adds pluggable traits for every operational
//! layer plus ergonomic domain services:
//!
//! - **Transport ([`transport`]):** Swap the default [`ReqwestTransport`] for a custom HTTP stack
//!   or deterministic mock.
//! - **Middleware ([`middleware`]):** Compose [`Interceptor`] hooks for headers, query parameters,
//!   redacted `tracing` logs, or custom request/response inspection.
//! - **Policies ([`policy`]):** Configure [`RetryPolicy`], [`RateLimiter`] (requests/sec and
//!   bytes/sec), [`Clock`], and cooperative [`CancelToken`].
//! - **Persistence ([`store`]):** Persist device identity & session state via [`SessionStore`]
//!   ([`JsonFileSessionStore`] or [`MemorySessionStore`]).
//! - **Transfers ([`observer`], [`services::transfer`]):** Track progress via
//!   [`TransferObserver`], customize mirror/edge ordering via [`UrlSelector`] / [`ServerSelector`],
//!   and resume interrupted transfers via [`TransferCheckpointer`].
//!
//! ## Domain Services
//!
//! - [`Bdnd::auth`] — QR login, cookie/passport bootstrap, refresh, whoami, logout.
//! - [`Bdnd::fs`] — list/list_all, walk, stat, metas, search/search_all, mkdir/mkdir_all,
//!   copy, move, rename, delete, quota, diff/diff_all.
//! - [`Bdnd::transfer`] — rapid + chunked resumable uploads and multi-range encrypted downloads.
//! - [`Bdnd::share`], [`Bdnd::recycle`], [`Bdnd::cloud_dl`], [`Bdnd::tickets`].

pub mod client;
pub mod error;
pub mod middleware;
pub mod observer;
pub mod policy;
pub mod services;
pub mod store;
pub mod transport;

pub use bdnd_core;
pub use client::{Bdnd, BdndBuilder, TransferDefaults};
pub use error::{Error, Result};
pub use middleware::{
    FnAfterInterceptor, FnBeforeInterceptor, HeaderInterceptor, Interceptor, QueryParamInterceptor,
    RequestContext, ResponseContext, TracingInterceptor,
};
pub use observer::{
    DefaultServerSelector, DownloadCheckpoint, FnObserver, JsonFileCheckpointer, NoopCheckpointer,
    NoopObserver, RankUrlSelector, SelectedUrl, ServerSelector, TransferCheckpointer,
    TransferEvent, TransferObserver, UploadCheckpoint, UrlSelector, observer_fn,
};
pub use policy::{
    CancelToken, Clock, ExponentialBackoff, FixedClock, FnRetryPolicy, NoRateLimit, NoRetry,
    RateLimiter, RetryPolicy, SystemClock, TokenBucket,
};
pub use services::{
    AuthService, CloudDlService, DownloadOptions, DownloadReport, FileOpOptions, FsService,
    ListOptions, MetaOptions, ParsedShareLink, PollOptions, QrLoginSession, QrPollStatus,
    RecycleService, SearchOptions, ShareService, TicketsService, TransferService, UploadOptions,
    UploadReport, WalkEntry, WalkOptions, parse_share_link,
};
pub use store::{
    JsonFileSessionStore, MemorySessionStore, SessionStore, StoredProfile, generate_random_devuid,
};
#[cfg(feature = "reqwest-transport")]
pub use transport::{ReqwestTransport, ReqwestTransportBuilder};
pub use transport::{Transport, TransportResponse};
