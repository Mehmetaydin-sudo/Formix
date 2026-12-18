use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("profiles directory not found: {0}")]
    ProfilesDirNotFound(PathBuf),

    #[error("failed to read profiles directory '{path}': {source}")]
    ReadDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to read profile file '{path}': {source}")]
    ReadProfile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse TOML profile '{path}': {source}")]
    ParseProfile {
        path: PathBuf,
        #[source]
        source: Box<toml::de::Error>,
    },

    #[error("invalid profile '{path}': {reason}")]
    InvalidProfile { path: PathBuf, reason: String },
}
