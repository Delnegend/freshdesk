use std::path::PathBuf;
use thiserror::Error;

/// Result type using [`FreshdeskError`] by default.
pub type Result<T, E = FreshdeskError> = std::result::Result<T, E>;

/// Errors from Freshdesk requests, authentication, and configuration.
#[derive(Debug, Error)]
pub enum FreshdeskError {
    /// An HTTP transport error.
    #[error("HTTP request error: {0}")]
    Http(#[from] reqwest::Error),

    /// A JSON encoding or decoding error.
    #[error("JSON serialization/deserialization error: {0}")]
    Json(#[from] serde_json::Error),

    /// A filesystem or other I/O error.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// An invalid server URL.
    #[error("URL parse error: {0}")]
    UrlParse(#[from] url::ParseError),

    /// An unsuccessful response from the Freshdesk API.
    #[error("API error (status {status}): {message} (code: {code:?})")]
    Api {
        /// HTTP status code returned by the API.
        status: u16,
        /// Optional API-specific error code.
        code: Option<String>,
        /// Error message returned by the API.
        message: String,
        /// Optional structured validation errors.
        errors: Option<Vec<serde_json::Value>>,
    },

    /// The API rate limit was reached.
    #[error("Rate limited: retry after {retry_after_seconds:?} seconds")]
    RateLimited {
        /// Delay requested by the server before retrying, in seconds.
        retry_after_seconds: Option<u64>,
    },

    /// Authentication credentials are missing or invalid.
    #[error("Authentication required: {0}")]
    Authentication(String),

    /// The client configuration is invalid.
    #[error("Configuration error: {0}")]
    Configuration(String),

    /// A session file could not be read or interpreted.
    #[error("Session file error at {path}: {message}")]
    SessionFile {
        /// Path to the affected session file.
        path: PathBuf,
        /// Description of the session file error.
        message: String,
    },

    /// The external login helper failed.
    #[error("Login helper error: {0}")]
    LoginHelper(String),
}
