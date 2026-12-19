pub mod error;
pub mod io;
pub mod search;
pub mod tree;
pub mod watcher;

pub use error::FsError;
pub use io::{create_directory, create_file, read_file_to_string, write_string_to_file};
pub use search::{
    fuzzy_score, index_workspace_files, search_workspace, IndexedFile, SearchMatch, SearchOptions,
};
pub use tree::{scan_directory, FsNode, FsNodeKind, TreeOptions};
pub use watcher::{FsWatchEvent, WorkspaceWatcher};

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_fs_{prefix}_{nanos}"));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn scans_tree_orders_dirs_first_and_skips_ignored() {
        let root = unique_temp_dir("tree");
        write_string_to_file(&root.join("zeta.c"), "int main() { return 0; }\n").expect("write");
        write_string_to_file(&root.join("alpha.h"), "#pragma once\n").expect("write");
        write_string_to_file(&root.join("src/main.cpp"), "int main() {}\n").expect("write");
        write_string_to_file(&root.join("target/debug/out"), "ignored").expect("write");
        write_string_to_file(&root.join(".hidden"), "ignored").expect("write");

        let tree = scan_directory(&root, &TreeOptions::default()).expect("scan");
        assert!(tree.is_dir());

        let names: Vec<&str> = tree.children.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, vec!["src", "alpha.h", "zeta.c"]);
        assert!(tree.children[0].is_dir());
        assert_eq!(tree.children[0].children.len(), 1);
        assert_eq!(tree.children[0].children[0].name, "main.cpp");

        let read_back = read_file_to_string(&root.join("zeta.c")).expect("read");
        assert_eq!(read_back, "int main() { return 0; }\n");

        let _ = fs::remove_dir_all(&root);
    }
}
