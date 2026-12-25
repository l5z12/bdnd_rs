//! Error types for the high-level `bdnd` SDK.

use thiserror::Error;

/// Result alias for `bdnd`.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors returned by [`crate::Bdnd`] and its service facades.
#[derive(Debug, Error)]
pub enum Error {
    /// Underlying protocol or crypto error from `bdnd-core`.
    #[error(transparent)]
    Core(#[from] bdnd_core::Error),

    /// Filesystem or local I/O error.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// Non-success HTTP status returned by the server or CDN.
    #[error("http status {status} from {url}: {body}")]
    HttpStatus {
        status: u16,
        url: String,
        body: String,
    },

    /// Transport-level failure (DNS, TLS, timeout, connection reset, etc.).
    #[error("transport error: {0}")]
    Transport(String),

    /// Baidu API returned a non-zero `errno` or `error_code`.
    #[error("baidu api error on {endpoint} (code={code}): {message}")]
    Api {
        endpoint: String,
        code: i64,
        message: String,
    },

    /// Operation requires an authenticated session (`SessionState`), but none is loaded.
    #[error("not authenticated: run auth login or provide a session")]
    NotAuthenticated,

    /// Session store persistence error.
    #[error("session store error: {0}")]
    SessionStore(String),

    /// QR login channel expired before confirmation.
    #[error("QR login expired")]
    QrExpired,

    /// QR login was cancelled on the mobile app.
    #[error("QR login cancelled by user")]
    QrCancelled,

    /// Server-side async task completed with a failure code.
    #[error("async task {task_id} failed (code={code}): {message}")]
    TaskFailed {
        task_id: u64,
        code: i64,
        message: String,
    },

    /// Server-side async task did not finish within the configured timeout.
    #[error("async task {task_id} timed out after {elapsed_ms} ms")]
    TaskTimeout { task_id: u64, elapsed_ms: u64 },

    /// Upload or download transfer failure.
    #[error("transfer error: {0}")]
    Transfer(String),

    /// Checksum mismatch between expected and actual data.
    #[error("checksum mismatch for {label}: expected {expected}, got {actual}")]
    ChecksumMismatch {
        label: String,
        expected: String,
        actual: String,
    },

    /// Operation cancelled via [`crate::CancelToken`].
    #[error("operation cancelled")]
    Cancelled,

    /// Invalid SDK or builder configuration.
    #[error("configuration error: {0}")]
    Config(String),
}

impl Error {
    /// Returns `true` for errors that are typically transient (transport, 429, 5xx).
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Transport(_) => true,
            Self::HttpStatus { status, .. } => *status == 429 || (500..=599).contains(status),
            Self::Api { code, .. } => matches!(*code, -1 | 31034 | 31043 | 36000 | 36012),
            _ => false,
        }
    }

    /// Returns the Baidu API `errno`/`error_code` if this is an API error.
    pub fn api_code(&self) -> Option<i64> {
        match self {
            Self::Api { code, .. } => Some(*code),
            Self::Core(bdnd_core::Error::Api { code, .. }) => Some(*code),
            _ => None,
        }
    }

    /// Returns the HTTP status code if this is an [`Error::HttpStatus`].
    pub fn http_status(&self) -> Option<u16> {
        match self {
            Self::HttpStatus { status, .. } => Some(*status),
            _ => None,
        }
    }
}
