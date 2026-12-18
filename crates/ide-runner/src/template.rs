use crate::error::RunnerError;
use ide_core::CommandSpec;
use std::path::{Path, PathBuf};

/// Dynamic placeholder context injected into profile `build_command` / `run_command` templates.
#[derive(Debug, Clone)]
pub struct CommandContext {
    pub file: Option<PathBuf>,
    pub project_dir: PathBuf,
    pub exe_ext: String,
}

impl CommandContext {
    pub fn new(project_dir: PathBuf, file: Option<PathBuf>) -> Self {
        Self {
            file,
            project_dir,
            exe_ext: default_exe_ext().to_string(),
        }
    }

    pub fn with_exe_ext(mut self, exe_ext: impl Into<String>) -> Self {
        self.exe_ext = exe_ext.into();
        self
    }
}

/// Returns `".exe"` on Windows and `""` on Unix/Linux targets.
pub const fn default_exe_ext() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        ".exe"
    }
    #[cfg(not(target_os = "windows"))]
    {
        ""
    }
}

/// Resolved executable program + argv list ready to pass directly to `tokio::process::Command`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCommand {
    pub program: String,
    pub args: Vec<String>,
}

impl ResolvedCommand {
    pub fn display_line(&self) -> String {
        let mut parts = Vec::with_capacity(self.args.len() + 1);
        parts.push(quote_if_needed(&self.program));
        for arg in &self.args {
            parts.push(quote_if_needed(arg));
        }
        parts.join(" ")
    }
}

/// Resolves a `CommandSpec` by tokenizing the template first (preserving quotes) and then
/// substituting `{file}`, `{file_stem}`, `{project_dir}`, `{exe_ext}`, and `{output}` cleanly
/// so filesystem paths with spaces never split across multiple arguments.
pub fn resolve_command_spec(
    spec: &CommandSpec,
    ctx: &CommandContext,
) -> Result<ResolvedCommand, RunnerError> {
    let raw_tokens = match spec {
        CommandSpec::Shell(line) => tokenize_template(line),
        CommandSpec::Args(list) => list.clone(),
    };

    if raw_tokens.is_empty() {
        return Err(RunnerError::BuildConfig(
            "command template is empty".to_string(),
        ));
    }

    let mut resolved_tokens = Vec::with_capacity(raw_tokens.len());
    for token in raw_tokens {
        let expanded = expand_placeholders(&token, ctx)?;
        if !expanded.is_empty() {
            resolved_tokens.push(expanded);
        }
    }

    let mut iter = resolved_tokens.into_iter();
    let program = iter.next().ok_or_else(|| {
        RunnerError::BuildConfig("command template resolved to an empty program".to_string())
    })?;
    let args: Vec<String> = iter.collect();

    Ok(ResolvedCommand { program, args })
}

fn expand_placeholders(token: &str, ctx: &CommandContext) -> Result<String, RunnerError> {
    let needs_file =
        token.contains("{file}") || token.contains("{file_stem}") || token.contains("{output}");

    let (file_str, stem_str) = if needs_file {
        let path = ctx.file.as_deref().ok_or_else(|| {
            RunnerError::BuildConfig(
                "command requires an active saved file ({file} / {file_stem})".to_string(),
            )
        })?;
        let file_s = path.to_string_lossy().into_owned();
        let stem_s = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                RunnerError::BuildConfig(format!(
                    "cannot determine file stem for '{}'",
                    path.display()
                ))
            })?
            .to_string();
        (file_s, stem_s)
    } else {
        (String::new(), String::new())
    };

    let project_str = normalize_dir_display(&ctx.project_dir);
    let default_output = if needs_file {
        ctx.project_dir
            .join(format!("{stem_str}{}", ctx.exe_ext))
            .to_string_lossy()
            .into_owned()
    } else {
        String::new()
    };

    let mut result = token.replace("{project_dir}", &project_str);
    result = result.replace("{exe_ext}", &ctx.exe_ext);
    if needs_file {
        result = result.replace("{file}", &file_str);
        result = result.replace("{file_stem}", &stem_str);
        result = result.replace("{output}", &default_output);
    }

    // Normalize `{project_dir}/{file_stem}{exe_ext}` path separators cleanly on Windows.
    if token.contains("{project_dir}/") {
        let path = PathBuf::from(&result);
        result = path.to_string_lossy().into_owned();
    }

    Ok(result)
}

fn normalize_dir_display(dir: &Path) -> String {
    let s = dir.to_string_lossy();
    let trimmed = s.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        s.into_owned()
    } else {
        trimmed.to_string()
    }
}

fn tokenize_template(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;

    for ch in input.chars() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            c if c.is_whitespace() && !in_single && !in_double => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn quote_if_needed(s: &str) -> String {
    if s.contains(' ') {
        format!("\"{s}\"")
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_c_placeholders_for_windows_and_linux_and_preserves_spaces() {
        let spec = CommandSpec::Shell(
            "gcc -Wall {file} -o {project_dir}/{file_stem}{exe_ext}".to_string(),
        );

        let win_ctx = CommandContext::new(
            PathBuf::from(r"C:\Users\dev\My Project"),
            Some(PathBuf::from(r"C:\Users\dev\My Project\hello.c")),
        )
        .with_exe_ext(".exe");

        let resolved_win = resolve_command_spec(&spec, &win_ctx).expect("resolve win");
        assert_eq!(resolved_win.program, "gcc");
        assert_eq!(resolved_win.args[0], "-Wall");
        assert_eq!(resolved_win.args[1], r"C:\Users\dev\My Project\hello.c");
        assert_eq!(resolved_win.args[2], "-o");
        assert!(resolved_win.args[3].ends_with("hello.exe"));
        assert!(resolved_win.args[3].contains("My Project"));

        let linux_ctx = CommandContext::new(
            PathBuf::from("/home/arch/demo"),
            Some(PathBuf::from("/home/arch/demo/hello.c")),
        )
        .with_exe_ext("");
        let resolved_linux = resolve_command_spec(&spec, &linux_ctx).expect("resolve linux");
        assert_eq!(resolved_linux.args[1], "/home/arch/demo/hello.c");
        assert!(resolved_linux.args[3].ends_with("hello"));
        assert!(!resolved_linux.args[3].ends_with(".exe"));
    }

    #[test]
    fn resolves_dotnet_project_dir_without_requiring_active_file() {
        let spec = CommandSpec::Shell("dotnet build {project_dir}".to_string());
        let ctx = CommandContext::new(PathBuf::from("/workspace/App"), None);
        let resolved = resolve_command_spec(&spec, &ctx).expect("resolve dotnet");
        assert_eq!(resolved.program, "dotnet");
        assert_eq!(resolved.args, vec!["build", "/workspace/App"]);
    }

    #[test]
    fn errors_cleanly_when_file_placeholder_has_no_active_file() {
        let spec = CommandSpec::Shell("gcc {file} -o {project_dir}/{file_stem}{exe_ext}".into());
        let ctx = CommandContext::new(PathBuf::from("/workspace"), None);
        assert!(resolve_command_spec(&spec, &ctx).is_err());
    }
}
