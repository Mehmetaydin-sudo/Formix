use crate::error::FsError;
use crossbeam_channel::{unbounded, Receiver};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use tracing::warn;

#[derive(Debug, Clone)]
pub struct FsWatchEvent {
    pub paths: Vec<PathBuf>,
}

/// Non-blocking workspace file watcher backed by `notify`.
pub struct WorkspaceWatcher {
    _watcher: RecommendedWatcher,
    rx: Receiver<FsWatchEvent>,
}

impl WorkspaceWatcher {
    pub fn new(root: &Path) -> Result<Self, FsError> {
        let (tx, rx) = unbounded();
        let mut watcher =
            notify::recommended_watcher(move |res: Result<Event, notify::Error>| match res {
                Ok(event) => {
                    if !event.paths.is_empty() {
                        let _ = tx.send(FsWatchEvent { paths: event.paths });
                    }
                }
                Err(err) => {
                    warn!("File watcher reported an error: {}", err);
                }
            })?;

        watcher.watch(root, RecursiveMode::Recursive)?;

        Ok(Self {
            _watcher: watcher,
            rx,
        })
    }

    pub fn receiver(&self) -> &Receiver<FsWatchEvent> {
        &self.rx
    }
}
