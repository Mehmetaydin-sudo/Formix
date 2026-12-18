use ide_core::LanguageProfile;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LspError {
    #[error("language server command is empty for '{0}'")]
    MissingServerCommand(String),

    #[error("language server not started")]
    NotStarted,

    #[error("I/O error communicating with language server: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON-RPC serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspServerConfig {
    pub language_name: String,
    pub command: String,
    pub args: Vec<String>,
    pub workspace_root: PathBuf,
}

impl LspServerConfig {
    pub fn from_profile(
        profile: &LanguageProfile,
        workspace_root: PathBuf,
    ) -> Result<Self, LspError> {
        if profile.lsp_command.trim().is_empty() {
            return Err(LspError::MissingServerCommand(profile.name.clone()));
        }
        Ok(Self {
            language_name: profile.name.clone(),
            command: profile.lsp_command.clone(),
            args: profile.lsp_args.clone(),
            workspace_root,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Information,
    Hint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub file: PathBuf,
    pub line: u32,
    pub column: u32,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletionItem {
    pub label: String,
    pub detail: Option<String>,
    pub insert_text: Option<String>,
}

/// Phase 2 JSON-RPC stdio client handle (initialized in Phase 2).
#[derive(Debug)]
pub struct LspClient {
    config: LspServerConfig,
    running: bool,
}

impl LspClient {
    pub fn new(config: LspServerConfig) -> Self {
        Self {
            config,
            running: false,
        }
    }

    pub fn config(&self) -> &LspServerConfig {
        &self.config
    }

    pub fn is_running(&self) -> bool {
        self.running
    }
}
