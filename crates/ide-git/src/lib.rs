pub mod error;

pub use error::GitError;

use std::path::Path;
use tokio::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitFileStatus {
    Modified,
    Added,
    Deleted,
    Renamed,
    Copied,
    Untracked,
    Conflicted,
}

impl GitFileStatus {
    pub const fn short_code(self) -> &'static str {
        match self {
            Self::Modified => "M",
            Self::Added => "A",
            Self::Deleted => "D",
            Self::Renamed => "R",
            Self::Copied => "C",
            Self::Untracked => "U",
            Self::Conflicted => "!",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitFileEntry {
    pub path: String,
    pub status: GitFileStatus,
    pub staged: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitStatus {
    pub branch: String,
    pub ahead: usize,
    pub behind: usize,
    pub staged: Vec<GitFileEntry>,
    pub unstaged: Vec<GitFileEntry>,
    pub untracked: Vec<GitFileEntry>,
}

impl GitStatus {
    pub fn total_changes(&self) -> usize {
        self.staged.len() + self.unstaged.len() + self.untracked.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Meta,
    Header,
    Context,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitDiff {
    pub file_path: String,
    pub staged: bool,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitBranch {
    pub name: String,
    pub is_current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCommitSummary {
    pub short_hash: String,
    pub full_hash: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

fn git_command(repo_dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(repo_dir);
    // Ensure non-ASCII (e.g. Turkish) filenames are emitted verbatim instead of octal-escaped.
    cmd.args(["-c", "core.quotepath=false"]);
    // Keep output deterministic and prevent interactive terminal prompts from hanging background tasks.
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.env("LC_ALL", "C");
    #[cfg(target_os = "windows")]
    {
        // CREATE_NO_WINDOW prevents brief console flashes on Windows GUI builds.
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

/// Safely resolves a repo-relative path, rejecting absolute paths or `..` traversal segments.
fn resolve_repo_relative_path(
    repo_dir: &Path,
    file_path: &str,
) -> Result<std::path::PathBuf, GitError> {
    let rel = Path::new(file_path);
    if rel.is_absolute()
        || rel.components().any(|c| {
            matches!(
                c,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            )
        })
    {
        return Err(GitError::CommandFailed {
            command: "git path check".to_string(),
            stderr: format!("Geçersiz veya depo dışı dosya yolu reddedildi: '{file_path}'"),
        });
    }
    Ok(repo_dir.join(rel))
}

async fn run_git(repo_dir: &Path, args: &[&str]) -> Result<String, GitError> {
    let output = git_command(repo_dir)
        .args(args)
        .output()
        .await
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                GitError::GitNotInstalled
            } else {
                GitError::Io(e)
            }
        })?;

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if output.status.success() {
        return Ok(stdout);
    }

    let lower = stderr.to_ascii_lowercase();
    if lower.contains("not a git repository") {
        return Err(GitError::NotARepository);
    }

    Err(GitError::CommandFailed {
        command: format!("git {}", args.join(" ")),
        stderr: if stderr.is_empty() {
            stdout.trim().to_string()
        } else {
            stderr
        },
    })
}

/// Initializes a new git repository inside `repo_dir`.
pub async fn init(repo_dir: &Path) -> Result<(), GitError> {
    let _ = run_git(repo_dir, &["init"]).await?;
    Ok(())
}

/// Queries branch, ahead/behind, staged, unstaged, and untracked entries via porcelain v2.
pub async fn status(repo_dir: &Path) -> Result<GitStatus, GitError> {
    let out = run_git(repo_dir, &["status", "--porcelain=v2", "--branch"]).await?;
    Ok(parse_porcelain_v2_status(&out))
}

/// Pure parser for `git status --porcelain=v2 --branch`.
pub fn parse_porcelain_v2_status(output: &str) -> GitStatus {
    let mut status = GitStatus {
        branch: "(detached)".to_string(),
        ..Default::default()
    };

    for raw_line in output.lines() {
        let line = raw_line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("# branch.head ") {
            status.branch = if rest == "(detached)" {
                "(detached)".to_string()
            } else {
                rest.to_string()
            };
        } else if let Some(rest) = line.strip_prefix("# branch.ab ") {
            for part in rest.split_whitespace() {
                if let Some(a) = part.strip_prefix('+') {
                    status.ahead = a.parse().unwrap_or(0);
                } else if let Some(b) = part.strip_prefix('-') {
                    status.behind = b.parse().unwrap_or(0);
                }
            }
        } else if let Some(rest) = line.strip_prefix("1 ") {
            // Format: 1 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <path>
            let parts: Vec<&str> = rest.splitn(8, ' ').collect();
            if parts.len() == 8 {
                let xy = parts[0];
                let path = parts[7].to_string();
                push_xy_entries(&mut status, xy, path);
            }
        } else if let Some(rest) = line.strip_prefix("2 ") {
            // Format: 2 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <X><score> <path>\t<origPath>
            let parts: Vec<&str> = rest.splitn(9, ' ').collect();
            if parts.len() == 9 {
                let xy = parts[0];
                let path_field = parts[8];
                let path = path_field
                    .split('\t')
                    .next()
                    .unwrap_or(path_field)
                    .to_string();
                push_xy_entries(&mut status, xy, path);
            }
        } else if let Some(rest) = line.strip_prefix("u ") {
            // Unmerged entry: u <XY> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>
            let parts: Vec<&str> = rest.splitn(10, ' ').collect();
            if parts.len() == 10 {
                status.unstaged.push(GitFileEntry {
                    path: parts[9].to_string(),
                    status: GitFileStatus::Conflicted,
                    staged: false,
                });
            }
        } else if let Some(path) = line.strip_prefix("? ") {
            status.untracked.push(GitFileEntry {
                path: path.to_string(),
                status: GitFileStatus::Untracked,
                staged: false,
            });
        }
    }

    status
}

fn push_xy_entries(status: &mut GitStatus, xy: &str, path: String) {
    let mut chars = xy.chars();
    let x = chars.next().unwrap_or('.');
    let y = chars.next().unwrap_or('.');

    if let Some(st) = char_to_status(x) {
        status.staged.push(GitFileEntry {
            path: path.clone(),
            status: st,
            staged: true,
        });
    }
    if let Some(st) = char_to_status(y) {
        status.unstaged.push(GitFileEntry {
            path,
            status: st,
            staged: false,
        });
    }
}

fn char_to_status(ch: char) -> Option<GitFileStatus> {
    match ch {
        'M' => Some(GitFileStatus::Modified),
        'A' => Some(GitFileStatus::Added),
        'D' => Some(GitFileStatus::Deleted),
        'R' => Some(GitFileStatus::Renamed),
        'C' => Some(GitFileStatus::Copied),
        'U' => Some(GitFileStatus::Conflicted),
        _ => None,
    }
}

/// Computes a line-by-line colored diff for a tracked or untracked file.
pub async fn diff(
    repo_dir: &Path,
    file_path: &str,
    staged: bool,
    is_untracked: bool,
) -> Result<GitDiff, GitError> {
    if is_untracked && !staged {
        let full = resolve_repo_relative_path(repo_dir, file_path)?;
        let content = tokio::task::spawn_blocking(move || std::fs::read_to_string(&full))
            .await
            .map_err(|err| GitError::Io(std::io::Error::other(err)))??;
        let mut lines = vec![
            DiffLine {
                kind: DiffLineKind::Meta,
                text: format!("diff --git a/{file_path} b/{file_path} (untracked)"),
            },
            DiffLine {
                kind: DiffLineKind::Header,
                text: "@@ -0,0 +1 @@ (Yeni dosya)".to_string(),
            },
        ];
        for line in content.lines() {
            lines.push(DiffLine {
                kind: DiffLineKind::Added,
                text: format!("+{line}"),
            });
        }
        return Ok(GitDiff {
            file_path: file_path.to_string(),
            staged: false,
            lines,
        });
    }

    let raw = if staged {
        run_git(
            repo_dir,
            &["diff", "--no-color", "--cached", "--", file_path],
        )
        .await?
    } else {
        run_git(repo_dir, &["diff", "--no-color", "--", file_path]).await?
    };

    Ok(GitDiff {
        file_path: file_path.to_string(),
        staged,
        lines: parse_unified_diff(&raw),
    })
}

pub fn parse_unified_diff(raw: &str) -> Vec<DiffLine> {
    raw.lines()
        .map(|l| {
            let text = l.trim_end_matches('\r').to_string();
            let kind = if text.starts_with("@@") {
                DiffLineKind::Header
            } else if text.starts_with("diff ")
                || text.starts_with("index ")
                || text.starts_with("--- ")
                || text.starts_with("+++ ")
                || text.starts_with("new file")
                || text.starts_with("deleted file")
            {
                DiffLineKind::Meta
            } else if text.starts_with('+') {
                DiffLineKind::Added
            } else if text.starts_with('-') {
                DiffLineKind::Removed
            } else {
                DiffLineKind::Context
            };
            DiffLine { kind, text }
        })
        .collect()
}

pub async fn stage(repo_dir: &Path, file_path: &str) -> Result<(), GitError> {
    let _ = run_git(repo_dir, &["add", "--", file_path]).await?;
    Ok(())
}

pub async fn stage_all(repo_dir: &Path) -> Result<(), GitError> {
    let _ = run_git(repo_dir, &["add", "-A"]).await?;
    Ok(())
}

pub async fn unstage(repo_dir: &Path, file_path: &str) -> Result<(), GitError> {
    // Try `git reset HEAD -- <file>`, falling back to `git rm --cached` on repos with no commits yet.
    match run_git(repo_dir, &["reset", "HEAD", "--", file_path]).await {
        Ok(_) => Ok(()),
        Err(GitError::CommandFailed { .. }) => {
            let _ = run_git(repo_dir, &["rm", "--cached", "--", file_path]).await?;
            Ok(())
        }
        Err(err) => Err(err),
    }
}

pub async fn discard(repo_dir: &Path, file_path: &str, is_untracked: bool) -> Result<(), GitError> {
    if is_untracked {
        let full = resolve_repo_relative_path(repo_dir, file_path)?;
        tokio::task::spawn_blocking(move || -> std::io::Result<()> {
            if full.is_file() {
                std::fs::remove_file(&full)?;
            }
            Ok(())
        })
        .await
        .map_err(|err| GitError::Io(std::io::Error::other(err)))??;
        return Ok(());
    }
    let _ = run_git(repo_dir, &["checkout", "--", file_path]).await?;
    Ok(())
}

pub async fn commit(repo_dir: &Path, message: &str) -> Result<String, GitError> {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return Err(GitError::CommandFailed {
            command: "git commit".to_string(),
            stderr: "Commit mesajı boş olamaz.".to_string(),
        });
    }
    run_git(repo_dir, &["commit", "-m", trimmed]).await
}

pub async fn push(repo_dir: &Path) -> Result<String, GitError> {
    run_git(repo_dir, &["push"]).await
}

pub async fn pull(repo_dir: &Path) -> Result<String, GitError> {
    run_git(repo_dir, &["pull"]).await
}

pub async fn list_branches(repo_dir: &Path) -> Result<Vec<GitBranch>, GitError> {
    let out = run_git(repo_dir, &["branch", "--format=%(HEAD) %(refname:short)"]).await?;
    let mut branches = Vec::new();
    for line in out.lines() {
        let trimmed = line.trim_end_matches('\r');
        if let Some(name) = trimmed.strip_prefix("* ") {
            branches.push(GitBranch {
                name: name.trim().to_string(),
                is_current: true,
            });
        } else if let Some(name) = trimmed.strip_prefix("  ") {
            let clean = name.trim();
            if !clean.is_empty() {
                branches.push(GitBranch {
                    name: clean.to_string(),
                    is_current: false,
                });
            }
        }
    }
    Ok(branches)
}

pub async fn checkout(repo_dir: &Path, branch: &str) -> Result<(), GitError> {
    let _ = run_git(repo_dir, &["checkout", branch]).await?;
    Ok(())
}

/// Creates and checks out a new local branch (`git checkout -b <branch>`).
pub async fn create_branch(repo_dir: &Path, branch: &str) -> Result<(), GitError> {
    let clean = branch.trim();
    if clean.is_empty() || clean.contains(char::is_whitespace) || clean.starts_with('-') {
        return Err(GitError::CommandFailed {
            command: "git checkout -b".to_string(),
            stderr: format!("Geçersiz dal adı / Invalid branch name: '{branch}'"),
        });
    }
    let _ = run_git(repo_dir, &["checkout", "-b", clean]).await?;
    Ok(())
}

/// Stashes tracked and untracked working-tree changes (`git stash push -u`).
pub async fn stash_push(repo_dir: &Path, message: Option<&str>) -> Result<String, GitError> {
    match message.map(str::trim).filter(|m| !m.is_empty()) {
        Some(msg) => run_git(repo_dir, &["stash", "push", "-u", "-m", msg]).await,
        None => run_git(repo_dir, &["stash", "push", "-u"]).await,
    }
}

/// Pops the latest stash entry back onto the working tree (`git stash pop`).
pub async fn stash_pop(repo_dir: &Path) -> Result<String, GitError> {
    run_git(repo_dir, &["stash", "pop"]).await
}

/// Returns line-by-line authorship summary (`git blame --date=short`) for a repo-relative file.
pub async fn blame_file(repo_dir: &Path, file_path: &str) -> Result<String, GitError> {
    let _ = resolve_repo_relative_path(repo_dir, file_path)?;
    run_git(repo_dir, &["blame", "--date=short", "--", file_path]).await
}

/// Per-line change marker rendered in the code editor's Git gutter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GutterDiffKind {
    Added,
    Modified,
    Deleted,
}

/// Parses `git diff -U0` unified diff hunks into a map of 1-based line numbers -> `GutterDiffKind`.
pub fn parse_unified_diff_gutter(
    diff_text: &str,
) -> std::collections::HashMap<usize, GutterDiffKind> {
    let mut markers = std::collections::HashMap::new();
    for line in diff_text.lines() {
        if !line.starts_with("@@ ") {
            continue;
        }
        // Format: @@ -old_start[,old_count] +new_start[,new_count] @@
        let mut parts = line.split_whitespace();
        let _at = parts.next();
        let Some(old_part) = parts.next() else {
            continue;
        };
        let Some(new_part) = parts.next() else {
            continue;
        };
        let old_count = parse_hunk_count(old_part.trim_start_matches('-'));
        let (new_start, new_count) = parse_hunk_range(new_part.trim_start_matches('+'));
        if new_count == 0 {
            markers.insert(new_start.max(1), GutterDiffKind::Deleted);
        } else {
            let kind = if old_count == 0 {
                GutterDiffKind::Added
            } else {
                GutterDiffKind::Modified
            };
            for ln in new_start..(new_start + new_count) {
                markers.insert(ln, kind);
            }
        }
    }
    markers
}

fn parse_hunk_count(spec: &str) -> usize {
    match spec.split_once(',') {
        Some((_, cnt)) => cnt.parse::<usize>().unwrap_or(1),
        None => 1,
    }
}

fn parse_hunk_range(spec: &str) -> (usize, usize) {
    match spec.split_once(',') {
        Some((start, cnt)) => (
            start.parse::<usize>().unwrap_or(1),
            cnt.parse::<usize>().unwrap_or(1),
        ),
        None => (spec.parse::<usize>().unwrap_or(1), 1),
    }
}

/// Computes per-line Git gutter markers (`git diff -U0 HEAD -- <file>`) for an open editor file.
pub async fn file_gutter_diff(
    repo_dir: &Path,
    file_path: &str,
) -> Result<std::collections::HashMap<usize, GutterDiffKind>, GitError> {
    let _ = resolve_repo_relative_path(repo_dir, file_path)?;
    let output = run_git(repo_dir, &["diff", "-U0", "--", file_path]).await?;
    Ok(parse_unified_diff_gutter(&output))
}

/// Returns up to `limit` recent commits from `git log`.
pub async fn log(repo_dir: &Path, limit: usize) -> Result<Vec<GitCommitSummary>, GitError> {
    let n = limit.clamp(1, 200).to_string();
    let out = match run_git(
        repo_dir,
        &[
            "log",
            "-n",
            &n,
            "--date=short",
            "--pretty=format:%h%x1f%H%x1f%an%x1f%ad%x1f%s",
        ],
    )
    .await
    {
        Ok(s) => s,
        // Empty repo with zero commits returns empty history cleanly.
        Err(GitError::CommandFailed { stderr, .. })
            if stderr.contains("does not have any commits") =>
        {
            return Ok(Vec::new());
        }
        Err(e) => return Err(e),
    };
    Ok(parse_git_log_output(&out))
}

/// Pure parser for `\x1f`-delimited `git log` lines.
pub fn parse_git_log_output(raw: &str) -> Vec<GitCommitSummary> {
    raw.lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.trim_end_matches('\r').split('\x1f').collect();
            if parts.len() < 5 {
                return None;
            }
            Some(GitCommitSummary {
                short_hash: parts[0].to_string(),
                full_hash: parts[1].to_string(),
                author: parts[2].to_string(),
                date: parts[3].to_string(),
                subject: parts[4..].join(" "),
            })
        })
        .collect()
}

/// Returns the colored unified diff for a specific commit hash (`git show --no-color <hash>`).
pub async fn show_commit_diff(repo_dir: &Path, hash: &str) -> Result<GitDiff, GitError> {
    let clean = hash.trim();
    if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(GitError::CommandFailed {
            command: "git show".to_string(),
            stderr: format!("Invalid commit hash: '{hash}'"),
        });
    }
    let raw = run_git(repo_dir, &["show", "--no-color", clean]).await?;
    Ok(GitDiff {
        file_path: format!("commit {clean}"),
        staged: false,
        lines: parse_unified_diff(&raw),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_git_{prefix}_{nanos}"));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn parses_porcelain_v2_branch_ahead_behind_and_entries() {
        let sample = "\
# branch.oid 0123456789abcdef
# branch.head main
# branch.upstream origin/main
# branch.ab +2 -1
1 M. N... 100644 100644 100644 abc def src/main.rs
1 .M N... 100644 100644 100644 abc def Cargo.toml
1 MM N... 100644 100644 100644 abc def README.md
? notes.txt
";
        let st = parse_porcelain_v2_status(sample);
        assert_eq!(st.branch, "main");
        assert_eq!(st.ahead, 2);
        assert_eq!(st.behind, 1);
        assert_eq!(st.staged.len(), 2);
        assert_eq!(st.unstaged.len(), 2);
        assert_eq!(st.untracked.len(), 1);
        assert_eq!(st.untracked[0].path, "notes.txt");
    }

    #[tokio::test]
    async fn runs_full_init_status_stage_diff_commit_workflow_in_temp_repo() {
        let repo = unique_temp_dir("workflow");

        init(&repo).await.expect("git init");
        // Configure repo-local git identity so commits work cleanly even on CI runners.
        let _ = run_git(&repo, &["config", "user.name", "Formix Test"]).await;
        let _ = run_git(&repo, &["config", "user.email", "test@formix.local"]).await;

        let file = repo.join("hello.txt");
        std::fs::write(&file, "line one\nline two\n").expect("write file");

        let st1 = status(&repo).await.expect("status untracked");
        assert_eq!(st1.untracked.len(), 1);
        assert_eq!(st1.untracked[0].path, "hello.txt");

        let untracked_diff = diff(&repo, "hello.txt", false, true)
            .await
            .expect("untracked diff");
        assert!(untracked_diff
            .lines
            .iter()
            .any(|l| l.kind == DiffLineKind::Added && l.text.contains("+line one")));

        stage(&repo, "hello.txt").await.expect("stage");
        let st2 = status(&repo).await.expect("status staged");
        assert_eq!(st2.staged.len(), 1);
        assert!(st2.untracked.is_empty());

        let staged_diff = diff(&repo, "hello.txt", true, false)
            .await
            .expect("staged diff");
        assert!(staged_diff
            .lines
            .iter()
            .any(|l| l.kind == DiffLineKind::Added && l.text == "+line two"));

        let commit_out = commit(&repo, "feat: add hello").await.expect("commit");
        assert!(!commit_out.is_empty());

        let st3 = status(&repo).await.expect("status clean");
        assert_eq!(st3.total_changes(), 0);

        // Modify file and test unstaged diff + discard.
        std::fs::write(&file, "line one\nline two updated\n").expect("modify file");
        let st4 = status(&repo).await.expect("status modified");
        assert_eq!(st4.unstaged.len(), 1);

        let mod_diff = diff(&repo, "hello.txt", false, false)
            .await
            .expect("unstaged diff");
        assert!(mod_diff
            .lines
            .iter()
            .any(|l| l.kind == DiffLineKind::Removed && l.text == "-line two"));
        assert!(mod_diff
            .lines
            .iter()
            .any(|l| l.kind == DiffLineKind::Added && l.text == "+line two updated"));

        discard(&repo, "hello.txt", false).await.expect("discard");
        let st5 = status(&repo).await.expect("status after discard");
        assert_eq!(st5.total_changes(), 0);

        let branches = list_branches(&repo).await.expect("list branches");
        assert!(branches.iter().any(|b| b.is_current));

        // Verify Turkish filename handling (core.quotepath=false) and path traversal protection.
        let tr_file = repo.join("örnek_dosya.txt");
        std::fs::write(&tr_file, "merhaba\n").expect("write turkish file");
        let st_tr = status(&repo).await.expect("status turkish");
        assert!(
            st_tr.untracked.iter().any(|e| e.path == "örnek_dosya.txt"),
            "expected unquoted Turkish filename, got: {:?}",
            st_tr.untracked
        );
        assert!(discard(&repo, "../outside.txt", true).await.is_err());

        // Test create_branch, blame_file, and stash_push/pop
        create_branch(&repo, "feature/v12")
            .await
            .expect("create branch");
        let st_br = status(&repo).await.expect("status on new branch");
        assert_eq!(st_br.branch, "feature/v12");

        let blame = blame_file(&repo, "hello.txt").await.expect("blame file");
        assert!(blame.contains("Formix Test"));

        // Verify commit log & commit diff
        let commits = log(&repo, 10).await.expect("git log");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].subject, "feat: add hello");
        let commit_diff = show_commit_diff(&repo, &commits[0].short_hash)
            .await
            .expect("show commit diff");
        assert!(commit_diff
            .lines
            .iter()
            .any(|l| l.kind == DiffLineKind::Added && l.text.contains("line one")));
        assert!(show_commit_diff(&repo, "--exec=bad").await.is_err());

        std::fs::write(repo.join("hello.txt"), "stashed edit\n").expect("write stash edit");
        let _ = stash_push(&repo, Some("wip")).await.expect("stash push");
        let st_clean = status(&repo).await.expect("status after stash");
        assert_eq!(st_clean.unstaged.len(), 0);
        let _ = stash_pop(&repo).await.expect("stash pop");
        let st_restored = status(&repo).await.expect("status after stash pop");
        assert_eq!(st_restored.unstaged.len(), 1);

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn parses_unified_diff_into_gutter_markers() {
        let diff = "\
@@ -0,0 +1,2 @@
+line1
+line2
@@ -5,1 +7,1 @@
-old
+new
@@ -10,2 +12,0 @@
-del1
-del2
";
        let markers = parse_unified_diff_gutter(diff);
        assert_eq!(markers.get(&1), Some(&GutterDiffKind::Added));
        assert_eq!(markers.get(&2), Some(&GutterDiffKind::Added));
        assert_eq!(markers.get(&7), Some(&GutterDiffKind::Modified));
        assert_eq!(markers.get(&12), Some(&GutterDiffKind::Deleted));
    }

    #[test]
    fn parses_porcelain_v2_renames_conflicts_deletes_and_detached_head() {
        let sample = "\
# branch.head (detached)
1 A. N... 000000 100644 100644 000 aaa src/new.rs
1 .D N... 100644 100644 000000 aaa bbb src/old.rs
2 R. N... 100644 100644 100644 aaa bbb R100 src/renamed.rs\tsrc/orig.rs
u UU N... 100644 100644 100644 100644 aaa bbb ccc src/conflict.rs
";
        let st = parse_porcelain_v2_status(sample);
        assert_eq!(st.branch, "(detached)");
        assert_eq!(st.staged.len(), 2);
        assert_eq!(st.staged[0].status, GitFileStatus::Added);
        assert_eq!(st.staged[1].status, GitFileStatus::Renamed);
        assert_eq!(st.staged[1].path, "src/renamed.rs");
        assert_eq!(st.unstaged.len(), 2);
        assert_eq!(st.unstaged[0].status, GitFileStatus::Deleted);
        assert_eq!(st.unstaged[1].status, GitFileStatus::Conflicted);
        assert_eq!(st.total_changes(), 4);
        assert_eq!(GitFileStatus::Conflicted.short_code(), "!");
    }

    #[test]
    fn rejects_invalid_branch_names_and_traversal_paths() {
        let rt = tokio::runtime::Runtime::new().expect("rt");
        let root = Path::new(".");
        assert!(rt.block_on(create_branch(root, "")).is_err());
        assert!(rt.block_on(create_branch(root, "bad branch")).is_err());
        assert!(rt.block_on(create_branch(root, "--orphan")).is_err());

        assert!(resolve_repo_relative_path(root, "../secret.txt").is_err());
        assert!(resolve_repo_relative_path(root, "/etc/passwd").is_err());
        assert!(resolve_repo_relative_path(root, "src/main.rs").is_ok());

        // Single-line hunk without comma count and empty diff
        assert!(parse_unified_diff_gutter("").is_empty());
        let single = parse_unified_diff_gutter("@@ -0,0 +5 @@\n+added\n");
        assert_eq!(single.get(&5), Some(&GutterDiffKind::Added));
    }
}
