use crate::error::FsError;
use crate::tree::TreeOptions;
use regex::RegexBuilder;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_SEARCHABLE_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// Indexed file entry used by Quick Open (`Ctrl+P`) and workspace search (`Ctrl+Shift+F`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedFile {
    pub path: PathBuf,
    pub relative: String,
}

#[derive(Debug, Clone)]
pub struct SearchOptions {
    pub case_sensitive: bool,
    pub use_regex: bool,
    pub max_results: usize,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            case_sensitive: false,
            use_regex: false,
            max_results: 400,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    pub path: PathBuf,
    pub relative_path: String,
    /// 1-based line number for display & jumping.
    pub line_number: usize,
    /// 0-based byte column of the match within the line.
    pub column: usize,
    pub line_preview: String,
}

/// Walks `root` while respecting `TreeOptions` ignore rules (`.git`, `target`, `bin`, `obj`, `node_modules`)
/// and returns a sorted flat list of workspace files.
pub fn index_workspace_files(root: &Path, options: &TreeOptions) -> Vec<IndexedFile> {
    let mut files = Vec::new();
    collect_files_recursive(root, root, 0, options, &mut files);
    files.sort_by(|a, b| {
        a.relative
            .to_ascii_lowercase()
            .cmp(&b.relative.to_ascii_lowercase())
    });
    files
}

fn collect_files_recursive(
    root: &Path,
    dir: &Path,
    depth: usize,
    options: &TreeOptions,
    out: &mut Vec<IndexedFile>,
) {
    if depth > options.max_depth {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !options.show_hidden && name.starts_with('.') {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if ft.is_dir() {
            if options
                .ignored_dirs
                .iter()
                .any(|ignored| ignored.eq_ignore_ascii_case(&name))
            {
                continue;
            }
            collect_files_recursive(root, &path, depth + 1, options, out);
        } else if ft.is_file() {
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(IndexedFile { path, relative });
        }
    }
}

/// Fast case-insensitive subsequence fuzzy scorer (higher score = stronger match).
/// Returns `None` if `query` characters do not appear in order inside `candidate`.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<i32> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let c_lower = candidate.to_ascii_lowercase();
    let q_chars: Vec<char> = q.chars().collect();
    let c_chars: Vec<char> = c_lower.chars().collect();

    let mut qi = 0usize;
    let mut score = 0i32;
    let mut prev_match_idx: Option<usize> = None;

    for (ci, &ch) in c_chars.iter().enumerate() {
        if qi < q_chars.len() && ch == q_chars[qi] {
            score += 10;
            if let Some(prev) = prev_match_idx {
                if ci == prev + 1 {
                    score += 15; // consecutive match bonus
                }
            }
            if ci == 0
                || matches!(
                    c_chars.get(ci.saturating_sub(1)),
                    Some('/' | '_' | '-' | ' ' | '.')
                )
            {
                score += 12; // word / path-segment boundary bonus
            }
            prev_match_idx = Some(ci);
            qi += 1;
        }
    }

    if qi == q_chars.len() {
        // Slightly prefer shorter, tighter candidate strings.
        score -= (c_chars.len() as i32) / 4;
        Some(score)
    } else {
        None
    }
}

/// Searches all non-ignored text files under `root` using either plain text or Regex matching.
pub fn search_workspace(
    root: &Path,
    query: &str,
    search_opts: &SearchOptions,
    tree_opts: &TreeOptions,
) -> Result<Vec<SearchMatch>, FsError> {
    if query.is_empty() {
        return Ok(Vec::new());
    }

    let regex_opt = if search_opts.use_regex {
        let re = RegexBuilder::new(query)
            .case_insensitive(!search_opts.case_sensitive)
            .build()?;
        Some(re)
    } else {
        None
    };

    let needle_lower = if !search_opts.use_regex && !search_opts.case_sensitive {
        query.to_ascii_lowercase()
    } else {
        String::new()
    };

    let files = index_workspace_files(root, tree_opts);
    let mut matches = Vec::new();
    let max_results = search_opts.max_results.max(1);

    for file in files {
        if matches.len() >= max_results {
            break;
        }
        let Ok(meta) = fs::metadata(&file.path) else {
            continue;
        };
        if meta.len() > MAX_SEARCHABLE_FILE_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(&file.path) else {
            continue;
        };
        // Skip binary files containing NUL bytes in the leading sample.
        let sample_len = bytes.len().min(512);
        if bytes[..sample_len].contains(&0) {
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };

        for (idx, line) in text.lines().enumerate() {
            let found_col = if let Some(re) = &regex_opt {
                re.find(line).map(|m| m.start())
            } else if search_opts.case_sensitive {
                line.find(query)
            } else {
                line.to_ascii_lowercase().find(&needle_lower)
            };

            if let Some(col) = found_col {
                let preview = line.trim().chars().take(160).collect::<String>();
                matches.push(SearchMatch {
                    path: file.path.clone(),
                    relative_path: file.relative.clone(),
                    line_number: idx + 1,
                    column: col,
                    line_preview: preview,
                });
                if matches.len() >= max_results {
                    break;
                }
            }
        }
    }

    Ok(matches)
}

/// Summary of a workspace-wide Find & Replace operation (`Ctrl+Shift+H`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceReplaceReport {
    pub files_modified: usize,
    pub total_replacements: usize,
    pub modified_paths: Vec<PathBuf>,
}

/// Performs plain-text or regex Find & Replace across all non-ignored UTF-8 workspace files.
pub fn replace_in_workspace(
    root: &Path,
    query: &str,
    replacement: &str,
    search_opts: &SearchOptions,
    tree_opts: &TreeOptions,
) -> Result<WorkspaceReplaceReport, FsError> {
    if query.is_empty() {
        return Ok(WorkspaceReplaceReport::default());
    }
    let pattern = if search_opts.use_regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    let re = RegexBuilder::new(&pattern)
        .case_insensitive(!search_opts.case_sensitive)
        .build()?;

    let files = index_workspace_files(root, tree_opts);
    let mut report = WorkspaceReplaceReport::default();

    for file in files {
        let Ok(meta) = fs::metadata(&file.path) else {
            continue;
        };
        if meta.len() > MAX_SEARCHABLE_FILE_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(&file.path) else {
            continue;
        };
        let sample_len = bytes.len().min(512);
        if bytes[..sample_len].contains(&0) {
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };

        let count = re.find_iter(&text).count();
        if count == 0 {
            continue;
        }
        let updated = if search_opts.use_regex {
            re.replace_all(&text, replacement).into_owned()
        } else {
            re.replace_all(&text, regex::NoExpand(replacement))
                .into_owned()
        };
        fs::write(&file.path, updated).map_err(|source| FsError::WriteFile {
            path: file.path.clone(),
            source,
        })?;
        report.files_modified += 1;
        report.total_replacements += count;
        report.modified_paths.push(file.path);
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::write_string_to_file;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_search_{prefix}_{nanos}"));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn searches_plain_text_regex_and_respects_ignore_rules() {
        let root = unique_temp_dir("ws");
        write_string_to_file(
            &root.join("src/main.rs"),
            "fn compute_total(x: i32) -> i32 {\n    let HelloWorld = x + 1;\n    HelloWorld\n}\n",
        )
        .expect("write src");
        write_string_to_file(&root.join("target/debug/junk.txt"), "HelloWorld ignored\n")
            .expect("write ignored target");
        write_string_to_file(
            &root.join("node_modules/pkg/index.js"),
            "HelloWorld ignored\n",
        )
        .expect("write ignored node_modules");

        // Case-insensitive plain text search ignores `target` & `node_modules`
        let plain = search_workspace(
            &root,
            "helloworld",
            &SearchOptions {
                case_sensitive: false,
                use_regex: false,
                max_results: 50,
            },
            &TreeOptions::default(),
        )
        .expect("plain search");
        assert_eq!(plain.len(), 2);
        assert_eq!(plain[0].relative_path, "src/main.rs");
        assert_eq!(plain[0].line_number, 2);

        // Case-sensitive miss
        let sensitive = search_workspace(
            &root,
            "helloworld",
            &SearchOptions {
                case_sensitive: true,
                use_regex: false,
                max_results: 50,
            },
            &TreeOptions::default(),
        )
        .expect("sensitive search");
        assert!(sensitive.is_empty());

        // Regex search
        let rx = search_workspace(
            &root,
            r"fn\s+compute_\w+",
            &SearchOptions {
                case_sensitive: false,
                use_regex: true,
                max_results: 50,
            },
            &TreeOptions::default(),
        )
        .expect("regex search");
        assert_eq!(rx.len(), 1);
        assert_eq!(rx[0].line_number, 1);

        // Fuzzy score sanity
        assert!(fuzzy_score("mrs", "src/main.rs").is_some());
        assert!(fuzzy_score("zzz", "src/main.rs").is_none());

        let _ = fs::remove_dir_all(&root);
    }
}
