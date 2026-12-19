use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Stores 1-based line breakpoints per source file path (normalized cross-platform).
#[derive(Debug, Default, Clone)]
pub struct BreakpointStore {
    by_key: HashMap<String, (PathBuf, BTreeSet<u32>)>,
}

impl BreakpointStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Toggles a 1-based line breakpoint on `path`. Returns `true` if added, `false` if removed.
    pub fn toggle(&mut self, path: &Path, line_1: u32) -> bool {
        let key = normalize_path_key(path);
        let entry = self
            .by_key
            .entry(key)
            .or_insert_with(|| (path.to_path_buf(), BTreeSet::new()));
        if entry.1.contains(&line_1) {
            entry.1.remove(&line_1);
            false
        } else {
            entry.1.insert(line_1);
            true
        }
    }

    pub fn has(&self, path: &Path, line_1: u32) -> bool {
        let key = normalize_path_key(path);
        self.by_key
            .get(&key)
            .is_some_and(|(_, set)| set.contains(&line_1))
    }

    pub fn lines_for(&self, path: &Path) -> Vec<u32> {
        let key = normalize_path_key(path);
        self.by_key
            .get(&key)
            .map(|(_, set)| set.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn all_map(&self) -> HashMap<PathBuf, Vec<u32>> {
        self.by_key
            .values()
            .filter(|(_, set)| !set.is_empty())
            .map(|(path, set)| (path.clone(), set.iter().copied().collect()))
            .collect()
    }
}

fn normalize_path_key(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    #[cfg(target_os = "windows")]
    {
        raw.to_ascii_lowercase()
    }
    #[cfg(not(target_os = "windows"))]
    {
        raw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_and_queries_breakpoints_per_file() {
        let mut store = BreakpointStore::new();
        let p = Path::new("src/main.cpp");
        assert!(store.toggle(p, 10));
        assert!(store.toggle(p, 4));
        assert_eq!(store.lines_for(p), vec![4, 10]);
        assert!(store.has(p, 10));

        assert!(!store.toggle(p, 10));
        assert!(!store.has(p, 10));
        assert_eq!(store.lines_for(p), vec![4]);
    }
}
