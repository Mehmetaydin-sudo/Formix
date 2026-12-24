use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Stores 1-based line breakpoints (with optional conditions) per source file path.
#[derive(Debug, Default, Clone)]
pub struct BreakpointStore {
    by_key: HashMap<String, (PathBuf, BTreeSet<u32>)>,
    conditions: HashMap<(String, u32), String>,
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
            .entry(key.clone())
            .or_insert_with(|| (path.to_path_buf(), BTreeSet::new()));
        if entry.1.contains(&line_1) {
            entry.1.remove(&line_1);
            self.conditions.remove(&(key, line_1));
            false
        } else {
            entry.1.insert(line_1);
            true
        }
    }

    /// Sets or clears a conditional expression for a breakpoint (auto-creating it if absent).
    pub fn set_condition(&mut self, path: &Path, line_1: u32, condition: Option<String>) {
        let key = normalize_path_key(path);
        let entry = self
            .by_key
            .entry(key.clone())
            .or_insert_with(|| (path.to_path_buf(), BTreeSet::new()));
        entry.1.insert(line_1);
        match condition
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
        {
            Some(cond) => {
                self.conditions.insert((key, line_1), cond);
            }
            None => {
                self.conditions.remove(&(key, line_1));
            }
        }
    }

    pub fn condition(&self, path: &Path, line_1: u32) -> Option<&str> {
        let key = normalize_path_key(path);
        self.conditions.get(&(key, line_1)).map(String::as_str)
    }

    pub fn conditions_for(&self, path: &Path) -> HashMap<u32, String> {
        let key = normalize_path_key(path);
        self.conditions
            .iter()
            .filter_map(|((k, line), cond)| {
                if k == &key {
                    Some((*line, cond.clone()))
                } else {
                    None
                }
            })
            .collect()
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

        store.set_condition(p, 4, Some("count > 10".to_string()));
        assert_eq!(store.condition(p, 4), Some("count > 10"));
        assert_eq!(store.conditions_for(p).len(), 1);
        store.set_condition(p, 4, None);
        assert_eq!(store.condition(p, 4), None);
    }
}
