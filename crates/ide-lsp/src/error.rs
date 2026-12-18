use thiserror::Error;

#[derive(Debug, Error)]
pub enum LspError {
    #[error("language server command is empty for '{0}'")]
    MissingServerCommand(String),

    #[error("language server '{command}' is unavailable: {reason}")]
    ServerUnavailable { command: String, reason: String },

    #[error("language server not started")]
    NotStarted,

    #[error("invalid JSON-RPC header: {0}")]
    InvalidHeader(String),

    #[error("invalid UTF-8 in JSON-RPC payload: {0}")]
    InvalidUtf8(#[from] std::string::FromUtf8Error),

    #[error("I/O error communicating with language server: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON-RPC serialization error: {0}")]
    Json(#[from] serde_json::Error),
}
