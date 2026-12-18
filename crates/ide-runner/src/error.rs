use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RunnerError {
    #[error("failed to open PTY: {0}")]
    PtyOpen(String),

    #[error("failed to spawn shell '{shell}' in '{cwd}': {reason}")]
    SpawnShell {
        shell: String,
        cwd: PathBuf,
        reason: String,
    },

    #[error("failed to acquire PTY stream: {0}")]
    PtyStream(String),

    #[error("failed to write to terminal: {0}")]
    TerminalWrite(#[from] std::io::Error),

    #[error("failed to resize PTY: {0}")]
    PtyResize(String),

    #[error("build execution is not configured: {0}")]
    BuildConfig(String),
}
