//! High-level domain service facades exposed by [`crate::Bdnd`].

pub mod auth;
pub mod cloud_dl;
pub mod fs;
pub mod recycle;
pub mod share;
pub mod tickets;
pub mod transfer;

pub use auth::{AuthService, QrLoginSession, QrPollStatus};
pub use cloud_dl::CloudDlService;
pub use fs::{
    FileOpOptions, FsService, ListOptions, MetaOptions, SearchOptions, WalkEntry, WalkOptions,
};
pub use recycle::RecycleService;
pub use share::{ParsedShareLink, ShareService, parse_share_link};
pub use tickets::TicketsService;
pub use transfer::{DownloadOptions, DownloadReport, TransferService, UploadOptions, UploadReport};

use crate::error::{Error, Result};
use crate::policy::CancelToken;
use std::time::Duration;

/// Polling behavior for server-side async tasks and QR login loops.
#[derive(Debug, Clone)]
pub struct PollOptions {
    /// Delay between polls.
    pub interval: Duration,
    /// Optional overall timeout.
    pub timeout: Option<Duration>,
    /// Optional cooperative cancellation token.
    pub cancel: Option<CancelToken>,
}

impl Default for PollOptions {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(2),
            timeout: Some(Duration::from_secs(120)),
            cancel: None,
        }
    }
}

/// Convert a non-zero Baidu `errno`/`error_code` into [`Error::Api`].
pub(crate) fn check_errno(endpoint: &str, code: i64, message: impl Into<String>) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(Error::Api {
            endpoint: endpoint.to_owned(),
            code,
            message: message.into(),
        })
    }
}
