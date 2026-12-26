pub mod error;
pub mod io;
pub mod search;
pub mod tree;
pub mod watcher;

pub use error::FsError;
pub use io::{
    create_directory, create_file, delete_entry, duplicate_file, read_file_to_string, rename_entry,
    write_string_to_file,
};
pub use search::{
    fuzzy_score, index_workspace_files, replace_in_workspace, search_workspace, IndexedFile,
    SearchMatch, SearchOptions, WorkspaceReplaceReport,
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

    #[test]
    fn io_normalizes_crlf_and_create_file_preserves_existing_content() {
        let root = unique_temp_dir("io");
        let file = root.join("nested/dir/hello.txt");
        write_string_to_file(&file, "a\r\nb\r\nc").expect("write crlf");
        assert_eq!(read_file_to_string(&file).expect("read"), "a\nb\nc");

        // create_file must not overwrite existing file
        create_file(&file).expect("create_file idempotent");
        assert_eq!(read_file_to_string(&file).expect("read after"), "a\nb\nc");

        let fresh = root.join("another/empty.txt");
        create_file(&fresh).expect("create fresh");
        assert_eq!(read_file_to_string(&fresh).expect("read fresh"), "");

        let dir = root.join("deep/sub/folder");
        create_directory(&dir).expect("create_directory");
        assert!(dir.is_dir());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn scan_directory_handles_errors_hidden_and_max_depth() {
        let root = unique_temp_dir("opts");
        let missing = root.join("does_not_exist");
        assert!(matches!(
            scan_directory(&missing, &TreeOptions::default()),
            Err(FsError::NotFound(_))
        ));

        let single_file = root.join("plain.txt");
        write_string_to_file(&single_file, "hi").expect("write");
        assert!(matches!(
            scan_directory(&single_file, &TreeOptions::default()),
            Err(FsError::NotADirectory(_))
        ));

        write_string_to_file(&root.join(".env"), "SECRET=1").expect("write hidden");
        write_string_to_file(&root.join("a/b/c/deep.rs"), "fn f() {}").expect("write deep");

        let with_hidden = scan_directory(
            &root,
            &TreeOptions {
                show_hidden: true,
                max_depth: 1,
                ..TreeOptions::default()
            },
        )
        .expect("scan hidden");
        assert!(with_hidden.children.iter().any(|n| n.name == ".env"));
        let dir_a = with_hidden
            .children
            .iter()
            .find(|n| n.name == "a")
            .expect("dir a");
        // max_depth=1 scans root (depth 0) and stops before descending into `a` (depth 1)
        assert!(dir_a.children.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn search_skips_binary_enforces_max_results_and_ranks_fuzzy_matches() {
        let root = unique_temp_dir("search_edge");
        fs::write(root.join("blob.bin"), b"\x00\x01needle\x02").expect("write bin");
        write_string_to_file(&root.join("one.txt"), "needle 1\nneedle 2\nneedle 3\n")
            .expect("write text");

        // Empty query returns empty vec immediately
        let empty = search_workspace(
            &root,
            "",
            &SearchOptions::default(),
            &TreeOptions::default(),
        )
        .expect("empty query");
        assert!(empty.is_empty());

        // Invalid regex returns error
        assert!(search_workspace(
            &root,
            "[unclosed",
            &SearchOptions {
                use_regex: true,
                ..SearchOptions::default()
            },
            &TreeOptions::default(),
        )
        .is_err());

        // Binary skipped + max_results respected
        let capped = search_workspace(
            &root,
            "needle",
            &SearchOptions {
                max_results: 2,
                ..SearchOptions::default()
            },
            &TreeOptions::default(),
        )
        .expect("capped search");
        assert_eq!(capped.len(), 2);
        assert!(capped.iter().all(|m| m.relative_path == "one.txt"));

        // Consecutive/boundary fuzzy match outranks scattered match
        let tight = fuzzy_score("main", "src/main.rs").expect("tight");
        let scattered = fuzzy_score("main", "src/my_app_info_node.rs").expect("scattered");
        assert!(tight > scattered);

        // Workspace replace + rename/duplicate/delete CRUD
        let rep = replace_in_workspace(
            &root,
            "needle",
            "pin",
            &SearchOptions::default(),
            &TreeOptions::default(),
        )
        .expect("workspace replace");
        assert_eq!(rep.files_modified, 1);
        assert_eq!(rep.total_replacements, 3);
        assert!(read_file_to_string(&root.join("one.txt"))
            .expect("read")
            .contains("pin 1"));

        let copy_path = duplicate_file(&root.join("one.txt")).expect("duplicate");
        assert!(copy_path.is_file());
        let renamed = root.join("two.txt");
        rename_entry(&copy_path, &renamed).expect("rename");
        assert!(renamed.is_file());
        delete_entry(&renamed).expect("delete");
        assert!(!renamed.exists());

        let _ = fs::remove_dir_all(&root);
    }
}
