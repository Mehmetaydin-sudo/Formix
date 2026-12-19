use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_RECENT_WORKSPACES: usize = 10;

fn default_left_width() -> f32 {
    250.0
}
fn default_bottom_height() -> f32 {
    210.0
}
fn default_right_width() -> f32 {
    270.0
}
fn default_true() -> bool {
    true
}

/// Persistent panel geometry restored across Formix restarts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutState {
    #[serde(default = "default_left_width")]
    pub left_panel_width: f32,
    #[serde(default = "default_bottom_height")]
    pub bottom_panel_height: f32,
    #[serde(default = "default_right_width")]
    pub right_panel_width: f32,
    #[serde(default = "default_true")]
    pub show_bottom_panel: bool,
    #[serde(default = "default_true")]
    pub show_right_panel: bool,
}

impl Default for LayoutState {
    fn default() -> Self {
        Self {
            left_panel_width: default_left_width(),
            bottom_panel_height: default_bottom_height(),
            right_panel_width: default_right_width(),
            show_bottom_panel: true,
            show_right_panel: true,
        }
    }
}

impl LayoutState {
    pub fn sanitize(&mut self) {
        self.left_panel_width = self.left_panel_width.clamp(180.0, 520.0);
        self.bottom_panel_height = self.bottom_panel_height.clamp(120.0, 480.0);
        self.right_panel_width = self.right_panel_width.clamp(210.0, 520.0);
    }
}

/// Persistent workspace history and layout state stored in
/// `~/.config/formix/state.toml` (Linux/macOS) or `%APPDATA%\formix\state.toml` (Windows).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AppState {
    #[serde(default)]
    pub recent_workspaces: Vec<PathBuf>,
    #[serde(default)]
    pub last_workspace: Option<PathBuf>,
    #[serde(default)]
    pub layout: LayoutState,
}

impl AppState {
    pub fn default_state_path() -> Option<PathBuf> {
        #[cfg(target_os = "windows")]
        {
            std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .map(|dir| dir.join("formix").join("state.toml"))
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
                return Some(PathBuf::from(xdg).join("formix").join("state.toml"));
            }
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|dir| dir.join(".config").join("formix").join("state.toml"))
        }
    }

    pub fn sanitize(&mut self) {
        self.layout.sanitize();
        // Deduplicate while preserving MRU order and cap at MAX_RECENT_WORKSPACES.
        let mut deduped: Vec<PathBuf> =
            Vec::with_capacity(self.recent_workspaces.len().min(MAX_RECENT_WORKSPACES));
        for p in &self.recent_workspaces {
            if !deduped.iter().any(|existing| paths_equal(existing, p)) {
                deduped.push(p.clone());
                if deduped.len() >= MAX_RECENT_WORKSPACES {
                    break;
                }
            }
        }
        self.recent_workspaces = deduped;
    }

    /// Drops directories that no longer exist on disk from `recent_workspaces` and `last_workspace`.
    pub fn prune_missing(&mut self) {
        self.recent_workspaces.retain(|p| p.is_dir());
        if let Some(last) = &self.last_workspace {
            if !last.is_dir() {
                self.last_workspace = self.recent_workspaces.first().cloned();
            }
        }
    }

    /// Records `workspace` as the most recently used project (deduplicated, max 10 entries).
    pub fn record_workspace(&mut self, workspace: PathBuf) {
        self.recent_workspaces
            .retain(|existing| !paths_equal(existing, &workspace));
        self.recent_workspaces.insert(0, workspace.clone());
        self.recent_workspaces.truncate(MAX_RECENT_WORKSPACES);
        self.last_workspace = Some(workspace);
    }

    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|err| format!("Durum dosyası okunamadı ({}): {err}", path.display()))?;
        let mut state: Self = toml::from_str(&raw)
            .map_err(|err| format!("Durum dosyası ayrıştırılamadı ({}): {err}", path.display()))?;
        state.sanitize();
        Ok(state)
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                format!("Durum klasörü oluşturulamadı ({}): {err}", parent.display())
            })?;
        }
        let mut clean = self.clone();
        clean.sanitize();
        let serialized = toml::to_string_pretty(&clean)
            .map_err(|err| format!("Durum serileştirilemedi: {err}"))?;
        fs::write(path, serialized)
            .map_err(|err| format!("Durum dosyası yazılamadı ({}): {err}", path.display()))
    }

    pub fn load_from_path_or_default(path: &Path) -> Self {
        if !path.is_file() {
            return Self::default();
        }
        let mut st = Self::load_from_path(path).unwrap_or_default();
        st.prune_missing();
        st
    }

    pub fn load_or_default() -> Self {
        let Some(path) = Self::default_state_path() else {
            return Self::default();
        };
        Self::load_from_path_or_default(&path)
    }

    pub fn save(&self) -> Result<PathBuf, String> {
        let path = Self::default_state_path()
            .ok_or_else(|| "Standart kullanıcı durum klasörü bulunamadı.".to_string())?;
        self.save_to_path(&path)?;
        Ok(path)
    }
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    }
    #[cfg(not(target_os = "windows"))]
    {
        a == b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn enforces_max_10_recent_deduplication_layout_and_toml_roundtrip() {
        let mut state = AppState::default();
        for i in 0..12 {
            state.record_workspace(PathBuf::from(format!("/projects/app_{i}")));
        }
        assert_eq!(state.recent_workspaces.len(), MAX_RECENT_WORKSPACES);
        assert_eq!(
            state.recent_workspaces[0],
            PathBuf::from("/projects/app_11")
        );
        assert_eq!(
            state.last_workspace,
            Some(PathBuf::from("/projects/app_11"))
        );

        // Re-recording an existing entry moves it to front without duplicates.
        state.record_workspace(PathBuf::from("/projects/app_5"));
        assert_eq!(state.recent_workspaces.len(), MAX_RECENT_WORKSPACES);
        assert_eq!(state.recent_workspaces[0], PathBuf::from("/projects/app_5"));
        assert_eq!(
            state
                .recent_workspaces
                .iter()
                .filter(|p| p.as_path() == Path::new("/projects/app_5"))
                .count(),
            1
        );

        state.layout.left_panel_width = 310.0;
        state.layout.bottom_panel_height = 240.0;
        state.layout.right_panel_width = 295.0;
        state.layout.show_bottom_panel = false;

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_state_test_{nanos}"));
        let state_file = dir.join("state.toml");

        state.save_to_path(&state_file).expect("save state");
        let loaded = AppState::load_from_path(&state_file).expect("load state");
        assert_eq!(loaded, state);

        // Verify prune_missing removes nonexistent paths while preserving real ones.
        let mut pruned = loaded;
        pruned.record_workspace(dir.clone());
        pruned.prune_missing();
        assert_eq!(pruned.recent_workspaces, vec![dir.clone()]);
        assert_eq!(pruned.last_workspace, Some(dir.clone()));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn recovers_gracefully_from_empty_or_corrupt_state_file() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_state_edge_{nanos}"));
        let _ = fs::create_dir_all(&dir);

        let missing = dir.join("missing_state.toml");
        assert_eq!(
            AppState::load_from_path_or_default(&missing),
            AppState::default()
        );

        let empty = dir.join("empty_state.toml");
        fs::write(&empty, "   \n").expect("write empty state");
        assert_eq!(
            AppState::load_from_path_or_default(&empty),
            AppState::default()
        );

        let corrupt = dir.join("corrupt_state.toml");
        fs::write(&corrupt, "recent_workspaces = 99999\n[layout\nbroken")
            .expect("write corrupt state");
        assert!(AppState::load_from_path(&corrupt).is_err());
        assert_eq!(
            AppState::load_from_path_or_default(&corrupt),
            AppState::default()
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
