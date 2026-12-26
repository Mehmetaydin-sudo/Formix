//! Project-level `.formix.toml` workspace configuration for teams.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const WORKSPACE_CONFIG_FILE: &str = ".formix.toml";

/// Optional team-shared configuration committed inside a project root as `.formix.toml`.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    #[serde(default)]
    pub default_target: Option<String>,
    #[serde(default)]
    pub output_dir: Option<PathBuf>,
    #[serde(default)]
    pub grid_size: Option<f32>,
    #[serde(default)]
    pub snap_to_grid: Option<bool>,
    #[serde(default)]
    pub auto_codegen_on_save: Option<bool>,
    #[serde(default)]
    pub tab_width: Option<usize>,
    #[serde(default)]
    pub plugins_dir: Option<PathBuf>,
}

impl WorkspaceConfig {
    /// Loads `<workspace_root>/.formix.toml` if present and valid; returns `None` if absent.
    pub fn load_from_workspace(workspace_root: &Path) -> Option<Self> {
        let path = workspace_root.join(WORKSPACE_CONFIG_FILE);
        let raw = fs::read_to_string(path).ok()?;
        let mut cfg: Self = toml::from_str(&raw).ok()?;
        if let Some(g) = cfg.grid_size.as_mut() {
            *g = g.clamp(4.0, 64.0);
        }
        if let Some(tw) = cfg.tab_width.as_mut() {
            *tw = (*tw).clamp(1, 8);
        }
        Some(cfg)
    }

    /// Saves this configuration to `<workspace_root>/.formix.toml`.
    pub fn save_to_workspace(&self, workspace_root: &Path) -> Result<PathBuf, String> {
        let path = workspace_root.join(WORKSPACE_CONFIG_FILE);
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, text).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn round_trips_workspace_formix_toml_and_clamps_values() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_wscfg_{nanos}"));
        fs::create_dir_all(&dir).expect("mkdir");

        assert!(WorkspaceConfig::load_from_workspace(&dir).is_none());

        let cfg = WorkspaceConfig {
            default_target: Some("rust_iced".to_string()),
            output_dir: Some(PathBuf::from("src")),
            grid_size: Some(200.0), // clamped to 64.0
            snap_to_grid: Some(true),
            auto_codegen_on_save: Some(true),
            tab_width: Some(2),
            plugins_dir: Some(PathBuf::from("plugins")),
        };
        cfg.save_to_workspace(&dir).expect("save");
        let loaded = WorkspaceConfig::load_from_workspace(&dir).expect("load");
        assert_eq!(loaded.default_target.as_deref(), Some("rust_iced"));
        assert_eq!(loaded.grid_size, Some(64.0));
        assert_eq!(loaded.tab_width, Some(2));

        let _ = fs::remove_dir_all(&dir);
    }
}
