//! Automatic crash-recovery draft snapshots for unsaved code buffers and `.uidesign.json` forms.

use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A single unsaved file draft persisted on disk for automatic crash recovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoverySnapshot {
    pub original_path: PathBuf,
    pub content: String,
    pub saved_unix_secs: u64,
}

/// Manages atomic crash-recovery draft files inside `<config_dir>/recovery/`.
#[derive(Debug, Clone)]
pub struct RecoveryManager {
    dir: PathBuf,
}

impl RecoveryManager {
    pub fn default_location() -> Self {
        let base = crate::settings::AppSettings::default_config_path()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| std::env::temp_dir().join("formix"))
            .join("recovery");
        Self { dir: base }
    }

    pub fn in_dir(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn snapshot_file_for(&self, original_path: &Path) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        original_path
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase()
            .hash(&mut hasher);
        let key = hasher.finish();
        self.dir.join(format!("draft_{key:016x}.json"))
    }

    /// Atomically persists an unsaved buffer snapshot to the recovery directory.
    pub fn save_draft(&self, original_path: &Path, content: &str) -> std::io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let saved_unix_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let snap = RecoverySnapshot {
            original_path: original_path.to_path_buf(),
            content: content.to_string(),
            saved_unix_secs,
        };
        let target = self.snapshot_file_for(original_path);
        let tmp = target.with_extension("json.tmp");
        let serialized = serde_json::to_string(&snap).map_err(std::io::Error::other)?;
        fs::write(&tmp, serialized)?;
        let _ = fs::remove_file(&target);
        fs::rename(&tmp, &target)?;
        Ok(())
    }

    /// Removes the recovery draft for `original_path` (called when saved cleanly or closed).
    pub fn clear_draft(&self, original_path: &Path) {
        let target = self.snapshot_file_for(original_path);
        let _ = fs::remove_file(target);
    }

    /// Removes all pending recovery drafts (called on clean shutdown or after user dismisses).
    pub fn clear_all(&self) {
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) == Some("json") {
                    let _ = fs::remove_file(p);
                }
            }
        }
    }

    /// Lists all pending crash-recovery drafts found on startup, newest first.
    pub fn list_pending_drafts(&self) -> Vec<RecoverySnapshot> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&p) {
                if let Ok(snap) = serde_json::from_str::<RecoverySnapshot>(&raw) {
                    out.push(snap);
                }
            }
        }
        out.sort_by_key(|a| std::cmp::Reverse(a.saved_unix_secs));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_lists_and_clears_recovery_snapshots() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_recovery_test_{nanos}"));
        let mgr = RecoveryManager::in_dir(dir.clone());

        let file = PathBuf::from("workspace/MainForm.uidesign.json");
        mgr.save_draft(&file, "{\"unsaved\":true}")
            .expect("save draft");

        let pending = mgr.list_pending_drafts();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].original_path, file);
        assert_eq!(pending[0].content, "{\"unsaved\":true}");

        mgr.clear_draft(&file);
        assert!(mgr.list_pending_drafts().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
