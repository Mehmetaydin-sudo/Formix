use thiserror::Error;

#[derive(Debug, Error)]
pub enum DapError {
    #[error("no debug adapter configured for language '{0}'")]
    MissingAdapterCommand(String),

    #[error("debug adapter '{command}' is unavailable: {reason}")]
    AdapterUnavailable { command: String, reason: String },

    #[error("invalid DAP header: {0}")]
    InvalidHeader(String),

    #[error("invalid UTF-8 in DAP payload: {0}")]
    InvalidUtf8(#[from] std::string::FromUtf8Error),

    #[error("I/O error communicating with debug adapter: {0}")]
    Io(#[from] std::io::Error),

    #[error("DAP JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}
