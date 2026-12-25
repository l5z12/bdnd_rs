//! Error types for protocol validation, cryptography, wire serialization, and API responses.

use thiserror::Error;

/// Crate-wide result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors produced by `bdnd-core`.
#[derive(Debug, Error)]
pub enum Error {
    /// Invalid remote path (must start with `/`, contain no NUL bytes).
    #[error("invalid remote path `{0}`: must be an absolute POSIX path starting with '/'")]
    InvalidRemotePath(String),

    /// Invalid lowercase 32-character hex MD5 string.
    #[error("invalid MD5 hex string `{0}`: expected 32 lowercase hex characters")]
    InvalidMd5(String),

    /// Invalid `pc_code` (expected 32 uppercase hex characters).
    #[error("invalid pc_code `{0}`: expected 32 uppercase hex characters")]
    InvalidPcCode(String),

    /// Base64 decoding failure (e.g. malformed `uinfo` payload).
    #[error("base64 decode error: {0}")]
    Base64(#[from] base64::DecodeError),

    /// Decrypted `sign_key` was not valid UTF-8/ASCII.
    #[error("decrypted sign_key is not valid UTF-8: {0}")]
    InvalidSignKeyUtf8(#[from] std::string::FromUtf8Error),

    /// Missing required session credential or token for the chosen [`crate::TransportProfile`].
    #[error("missing required session state `{0}`")]
    MissingSessionState(&'static str),

    /// Unsupported or invalid transit encryption parameters (`algorithm_mode` or `algorithm_bit`).
    #[error("invalid transit cipher configuration: mode={mode}, bits={bits}")]
    InvalidTransitCipher { mode: String, bits: u16 },

    /// Transit decryption slice alignment or block-padding error.
    #[error("transit decryption failed: {0}")]
    TransitDecrypt(String),

    /// JSON serialization or deserialization failure.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    /// URL construction failure.
    #[error("url parse error: {0}")]
    Url(#[from] url::ParseError),

    /// Baidu API returned a non-zero `errno` or `error_code`.
    #[error("baidu api error (code={code}): {message}")]
    Api { code: i64, message: String },

    /// HTTP transport error (enabled with the `client` feature).
    #[cfg(feature = "client")]
    #[error("http transport error: {0}")]
    Http(#[from] reqwest::Error),
}
