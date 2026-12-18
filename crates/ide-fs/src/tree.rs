use crate::error::FsError;
use std::fs;
use std::path::{Path, PathBuf};
use tracing::warn;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsNodeKind {
    Directory,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsNode {
    pub name: String,
    pub path: PathBuf,
    pub kind: FsNodeKind,
    pub children: Vec<FsNode>,
}

impl FsNode {
    pub fn is_dir(&self) -> bool {
        self.kind == FsNodeKind::Directory
    }

    pub fn is_file(&self) -> bool {
        self.kind == FsNodeKind::File
    }
}

#[derive(Debug, Clone)]
pub struct TreeOptions {
    pub max_depth: usize,
    pub show_hidden: bool,
    pub ignored_dirs: Vec<String>,
}

impl Default for TreeOptions {
    fn default() -> Self {
        Self {
            max_depth: 8,
            show_hidden: false,
            ignored_dirs: vec![
                ".git".to_string(),
                "target".to_string(),
                "node_modules".to_string(),
                "bin".to_string(),
                "obj".to_string(),
                ".vs".to_string(),
            ],
        }
    }
}

/// Scans `root` into an in-memory directory tree, sorting directories before files.
pub fn scan_directory(root: &Path, options: &TreeOptions) -> Result<FsNode, FsError> {
    if !root.exists() {
        return Err(FsError::NotFound(root.to_path_buf()));
    }
    if !root.is_dir() {
        return Err(FsError::NotADirectory(root.to_path_buf()));
    }

    scan_recursive(root, 0, options)
}

fn scan_recursive(path: &Path, depth: usize, options: &TreeOptions) -> Result<FsNode, FsError> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(ToString::to_string)
        .unwrap_or_else(|| path.display().to_string());

    let mut children = Vec::new();

    if depth < options.max_depth {
        let entries = match fs::read_dir(path) {
            Ok(rd) => rd,
            Err(err) if depth > 0 => {
                warn!("Skipping unreadable directory {:?}: {}", path, err);
                return Ok(FsNode {
                    name,
                    path: path.to_path_buf(),
                    kind: FsNodeKind::Directory,
                    children,
                });
            }
            Err(source) => {
                return Err(FsError::ReadDir {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };

        for entry_res in entries {
            let entry = match entry_res {
                Ok(e) => e,
                Err(err) => {
                    warn!("Skipping directory entry in {:?}: {}", path, err);
                    continue;
                }
            };

            let child_path = entry.path();
            let child_name = entry.file_name().to_string_lossy().to_string();

            if !options.show_hidden && child_name.starts_with('.') {
                continue;
            }

            let file_type = match entry.file_type() {
                Ok(ft) => ft,
                Err(err) => {
                    warn!(
                        "Skipping entry with unreadable type {:?}: {}",
                        child_path, err
                    );
                    continue;
                }
            };

            if file_type.is_dir() {
                if options
                    .ignored_dirs
                    .iter()
                    .any(|ignored| ignored.eq_ignore_ascii_case(&child_name))
                {
                    continue;
                }
                if let Ok(dir_node) = scan_recursive(&child_path, depth + 1, options) {
                    children.push(dir_node);
                }
            } else if file_type.is_file() {
                children.push(FsNode {
                    name: child_name,
                    path: child_path,
                    kind: FsNodeKind::File,
                    children: Vec::new(),
                });
            }
        }

        children.sort_by(|a, b| {
            let kind_ord = b.is_dir().cmp(&a.is_dir());
            if kind_ord != std::cmp::Ordering::Equal {
                kind_ord
            } else {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            }
        });
    }

    Ok(FsNode {
        name,
        path: path.to_path_buf(),
        kind: FsNodeKind::Directory,
        children,
    })
}
