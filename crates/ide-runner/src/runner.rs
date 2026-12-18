use crate::error::RunnerError;
use ide_core::LanguageProfile;
use std::path::{Path, PathBuf};

/// Resolved command invocation prepared from a `LanguageProfile` (expanded in Phase 2).
#[derive(Debug, Clone)]
pub struct BuildTaskSpec {
    pub language_name: String,
    pub working_dir: PathBuf,
    pub command_display: String,
}

impl BuildTaskSpec {
    pub fn from_profile(profile: &LanguageProfile, working_dir: &Path) -> Result<Self, RunnerError> {
        if profile.build_command.is_empty() {
            return Err(RunnerError::BuildConfig(format!(
                "language '{}' has an empty build_command",
                profile.name
            )));
        }
        Ok(Self {
            language_name: profile.name.clone(),
            working_dir: working_dir.to_path_buf(),
            command_display: profile.build_command.as_display_string(),
        })
    }
}
