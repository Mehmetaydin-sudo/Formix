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

/// Inspects `project_dir` for project-level build systems (`.csproj` or `CMakeLists.txt`) and
/// returns the ordered `(label, ResolvedCommand)` steps for Build (F7) or Build & Run (F5).
/// Returns `Ok(None)` when no project manifest is present so callers fall back to single-file profile commands.
pub fn detect_project_steps(
    project_dir: &Path,
    also_run: bool,
) -> Result<Option<Vec<(String, ResolvedCommand)>>, RunnerError> {
    // 1. .NET / C# project (`.csproj` in workspace root)
    if has_file_with_extension(project_dir, "csproj") {
        let dir_str = normalize_dir_display(project_dir);
        let steps = if also_run {
            vec![(
                "Çalıştır (.NET)".to_string(),
                ResolvedCommand {
                    program: "dotnet".to_string(),
                    args: vec!["run".to_string(), "--project".to_string(), dir_str],
                },
            )]
        } else {
            vec![(
                "Derle (.NET)".to_string(),
                ResolvedCommand {
                    program: "dotnet".to_string(),
                    args: vec!["build".to_string(), dir_str],
                },
            )]
        };
        return Ok(Some(steps));
    }

    // 2. CMake C/C++ project (`CMakeLists.txt` in workspace root)
    let cmake_path = project_dir.join("CMakeLists.txt");
    if cmake_path.is_file() {
        let mut steps = vec![
            (
                "CMake Configure".to_string(),
                ResolvedCommand {
                    program: "cmake".to_string(),
                    args: vec!["-B".to_string(), "build".to_string()],
                },
            ),
            (
                "CMake Build".to_string(),
                ResolvedCommand {
                    program: "cmake".to_string(),
                    args: vec!["--build".to_string(), "build".to_string()],
                },
            ),
        ];

        if also_run {
            if let Some(exe_name) = parse_cmake_executable_name(&cmake_path) {
                let exe_file = format!("{exe_name}{}", default_exe_ext());
                // Multi-config generators (MSVC on Windows) may output to `build/Debug/<exe>`.
                let direct_path = project_dir.join("build").join(&exe_file);
                let debug_path = project_dir.join("build").join("Debug").join(&exe_file);
                let chosen = if debug_path.exists() && !direct_path.exists() {
                    debug_path
                } else {
                    direct_path
                };
                steps.push((
                    format!("Çalıştır ({exe_name})"),
                    ResolvedCommand {
                        program: chosen.to_string_lossy().into_owned(),
                        args: Vec::new(),
                    },
                ));
            }
        }

        return Ok(Some(steps));
    }

    // 3. Python desktop/script project (`main.py` alongside `requirements.txt` or `MainForm.uidesign.json`)
    let main_py = project_dir.join("main.py");
    if main_py.is_file()
        && (project_dir.join("requirements.txt").is_file()
            || project_dir.join("MainForm.uidesign.json").is_file())
    {
        #[cfg(target_os = "windows")]
        let py_exe = "python";
        #[cfg(not(target_os = "windows"))]
        let py_exe = "python3";

        let main_str = main_py.to_string_lossy().into_owned();
        let steps = if also_run {
            vec![(
                "Çalıştır (Python)".to_string(),
                ResolvedCommand {
                    program: py_exe.to_string(),
                    args: vec![main_str],
                },
            )]
        } else {
            vec![(
                "Sözdizimi Kontrolü (Python)".to_string(),
                ResolvedCommand {
                    program: py_exe.to_string(),
                    args: vec!["-m".to_string(), "py_compile".to_string(), main_str],
                },
            )]
        };
        return Ok(Some(steps));
    }

    // 4. Rust / Cargo project (`Cargo.toml` in workspace root)
    if project_dir.join("Cargo.toml").is_file() {
        let steps = if also_run {
            vec![(
                "Çalıştır (Cargo)".to_string(),
                ResolvedCommand {
                    program: "cargo".to_string(),
                    args: vec!["run".to_string()],
                },
            )]
        } else {
            vec![(
                "Derle (Cargo)".to_string(),
                ResolvedCommand {
                    program: "cargo".to_string(),
                    args: vec!["build".to_string()],
                },
            )]
        };
        return Ok(Some(steps));
    }

    // 5. React / Vite / Node web project (`package.json` in workspace root)
    if project_dir.join("package.json").is_file() {
        let npm_exe = if cfg!(windows) { "npm.cmd" } else { "npm" };
        let steps = if also_run {
            vec![(
                "Dev Server (npm run dev)".to_string(),
                ResolvedCommand {
                    program: npm_exe.to_string(),
                    args: vec!["run".to_string(), "dev".to_string()],
                },
            )]
        } else {
            vec![(
                "Derle (npm run build)".to_string(),
                ResolvedCommand {
                    program: npm_exe.to_string(),
                    args: vec!["run".to_string(), "build".to_string()],
                },
            )]
        };
        return Ok(Some(steps));
    }

    // 6. Flutter / Dart project (`pubspec.yaml` in workspace root)
    if project_dir.join("pubspec.yaml").is_file() {
        let flutter_exe = if cfg!(windows) {
            "flutter.bat"
        } else {
            "flutter"
        };
        let steps = if also_run {
            vec![(
                "Çalıştır (Flutter)".to_string(),
                ResolvedCommand {
                    program: flutter_exe.to_string(),
                    args: vec!["run".to_string()],
                },
            )]
        } else {
            vec![(
                "Analiz (Flutter)".to_string(),
                ResolvedCommand {
                    program: flutter_exe.to_string(),
                    args: vec!["analyze".to_string()],
                },
            )]
        };
        return Ok(Some(steps));
    }

    // 7. Static HTML5 / Web project (`index.html` or `main_form.html`)
    if project_dir.join("index.html").is_file() || has_file_with_extension(project_dir, "html") {
        let py_exe = if cfg!(windows) { "python" } else { "python3" };
        let steps = if also_run {
            vec![(
                "Web Önizleme Sunucusu (http://localhost:8080)".to_string(),
                ResolvedCommand {
                    program: py_exe.to_string(),
                    args: vec![
                        "-m".to_string(),
                        "http.server".to_string(),
                        "8080".to_string(),
                    ],
                },
            )]
        } else {
            vec![(
                "Web Dosya Kontrolü".to_string(),
                ResolvedCommand {
                    program: py_exe.to_string(),
                    args: vec![
                        "-c".to_string(),
                        "import glob; print('HTML files:', glob.glob('*.html'))".to_string(),
                    ],
                },
            )]
        };
        return Ok(Some(steps));
    }

    Ok(None)
}

/// Auto-detects project test runner commands (`cargo test`, `dotnet test`, `pytest`, `flutter test`,
/// `npm test`, or `ctest`) for the current workspace.
pub fn detect_test_steps(project_dir: &Path) -> Option<Vec<(String, ResolvedCommand)>> {
    if project_dir.join("Cargo.toml").is_file() {
        return Some(vec![(
            "Test (Cargo)".to_string(),
            ResolvedCommand {
                program: "cargo".to_string(),
                args: vec!["test".to_string()],
            },
        )]);
    }
    if has_file_with_extension(project_dir, "csproj") {
        return Some(vec![(
            "Test (.NET)".to_string(),
            ResolvedCommand {
                program: "dotnet".to_string(),
                args: vec!["test".to_string()],
            },
        )]);
    }
    if project_dir.join("pubspec.yaml").is_file() {
        let flutter_exe = if cfg!(windows) {
            "flutter.bat"
        } else {
            "flutter"
        };
        return Some(vec![(
            "Test (Flutter)".to_string(),
            ResolvedCommand {
                program: flutter_exe.to_string(),
                args: vec!["test".to_string()],
            },
        )]);
    }
    if project_dir.join("package.json").is_file() {
        let npm_exe = if cfg!(windows) { "npm.cmd" } else { "npm" };
        return Some(vec![(
            "Test (npm)".to_string(),
            ResolvedCommand {
                program: npm_exe.to_string(),
                args: vec!["test".to_string()],
            },
        )]);
    }
    if project_dir.join("CMakeLists.txt").is_file() {
        return Some(vec![(
            "Test (CTest)".to_string(),
            ResolvedCommand {
                program: "ctest".to_string(),
                args: vec![
                    "--test-dir".to_string(),
                    "build".to_string(),
                    "--output-on-failure".to_string(),
                ],
            },
        )]);
    }
    if project_dir.join("pyproject.toml").is_file()
        || project_dir.join("requirements.txt").is_file()
        || has_file_with_extension(project_dir, "py")
    {
        let py_exe = if cfg!(windows) { "python" } else { "python3" };
        return Some(vec![(
            "Test (pytest)".to_string(),
            ResolvedCommand {
                program: py_exe.to_string(),
                args: vec!["-m".to_string(), "pytest".to_string()],
            },
        )]);
    }
    None
}

fn has_file_with_extension(dir: &Path, ext: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        let p = e.path();
        p.is_file()
            && p.extension()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case(ext))
    })
}

fn parse_cmake_executable_name(cmake_path: &Path) -> Option<String> {
    let content = std::fs::read_to_string(cmake_path).ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if let Some(rest_idx) = lower.find("add_executable(") {
            let after = &trimmed[rest_idx + "add_executable(".len()..];
            let target = after
                .split(|c: char| c.is_whitespace() || c == ')')
                .find(|s| !s.is_empty())?;
            return Some(target.to_string());
        }
    }
    None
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

    #[test]
    fn detects_csproj_and_cmake_project_build_steps() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);

        let cs_dir = std::env::temp_dir().join(format!("formix_runner_cs_{nanos}"));
        let _ = std::fs::create_dir_all(&cs_dir);
        std::fs::write(cs_dir.join("Demo.csproj"), "<Project />").expect("write csproj");

        let cs_build = detect_project_steps(&cs_dir, false)
            .expect("detect")
            .expect("some cs build");
        assert_eq!(cs_build.len(), 1);
        assert_eq!(cs_build[0].1.program, "dotnet");
        assert_eq!(cs_build[0].1.args[0], "build");

        let cs_run = detect_project_steps(&cs_dir, true)
            .expect("detect")
            .expect("some cs run");
        assert_eq!(cs_run[0].1.args[0], "run");
        let _ = std::fs::remove_dir_all(&cs_dir);

        let cmake_dir = std::env::temp_dir().join(format!("formix_runner_cmake_{nanos}"));
        let _ = std::fs::create_dir_all(&cmake_dir);
        std::fs::write(
            cmake_dir.join("CMakeLists.txt"),
            "project(Demo)\nadd_executable(my_app main.cpp)\n",
        )
        .expect("write cmake");

        let cmake_build = detect_project_steps(&cmake_dir, false)
            .expect("detect")
            .expect("some cmake build");
        assert_eq!(cmake_build.len(), 2);
        assert_eq!(cmake_build[0].1.program, "cmake");
        assert_eq!(cmake_build[0].1.args, vec!["-B", "build"]);
        assert_eq!(cmake_build[1].1.args, vec!["--build", "build"]);

        let cmake_run = detect_project_steps(&cmake_dir, true)
            .expect("detect")
            .expect("some cmake run");
        assert_eq!(cmake_run.len(), 3);
        assert!(cmake_run[2].1.program.contains("my_app"));
        let _ = std::fs::remove_dir_all(&cmake_dir);

        let py_dir = std::env::temp_dir().join(format!("formix_runner_py_{nanos}"));
        let _ = std::fs::create_dir_all(&py_dir);
        std::fs::write(py_dir.join("requirements.txt"), "PySide6>=6.7\n").expect("write req");
        std::fs::write(py_dir.join("main.py"), "print('hi')\n").expect("write main.py");
        let py_run = detect_project_steps(&py_dir, true)
            .expect("detect py")
            .expect("some py run");
        assert!(py_run[0].1.program == "python" || py_run[0].1.program == "python3");
        assert!(py_run[0].1.args[0].ends_with("main.py"));
        let _ = std::fs::remove_dir_all(&py_dir);

        let rs_dir = std::env::temp_dir().join(format!("formix_runner_rs_{nanos}"));
        let _ = std::fs::create_dir_all(&rs_dir);
        std::fs::write(rs_dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n")
            .expect("write Cargo.toml");
        let rs_build = detect_project_steps(&rs_dir, false)
            .expect("detect rust build")
            .expect("some rust build");
        assert_eq!(rs_build[0].1.program, "cargo");
        assert_eq!(rs_build[0].1.args, vec!["build"]);
        let rs_run = detect_project_steps(&rs_dir, true)
            .expect("detect rust run")
            .expect("some rust run");
        assert_eq!(rs_run[0].1.program, "cargo");
        assert_eq!(rs_run[0].1.args, vec!["run"]);
        let _ = std::fs::remove_dir_all(&rs_dir);

        let react_dir = std::env::temp_dir().join(format!("formix_runner_react_{nanos}"));
        let _ = std::fs::create_dir_all(&react_dir);
        std::fs::write(react_dir.join("package.json"), "{}").expect("write package.json");
        let react_run = detect_project_steps(&react_dir, true)
            .expect("detect react")
            .expect("some react");
        assert!(react_run[0].1.program.starts_with("npm"));
        assert_eq!(react_run[0].1.args, vec!["run", "dev"]);
        let _ = std::fs::remove_dir_all(&react_dir);

        let flutter_dir = std::env::temp_dir().join(format!("formix_runner_flutter_{nanos}"));
        let _ = std::fs::create_dir_all(&flutter_dir);
        std::fs::write(flutter_dir.join("pubspec.yaml"), "name: demo\n").expect("write pubspec");
        let fl_run = detect_project_steps(&flutter_dir, true)
            .expect("detect flutter")
            .expect("some flutter");
        assert!(fl_run[0].1.program.starts_with("flutter"));
        assert_eq!(fl_run[0].1.args, vec!["run"]);
        let _ = std::fs::remove_dir_all(&flutter_dir);

        let web_dir = std::env::temp_dir().join(format!("formix_runner_web_{nanos}"));
        let _ = std::fs::create_dir_all(&web_dir);
        std::fs::write(web_dir.join("index.html"), "<html></html>").expect("write index.html");
        let web_run = detect_project_steps(&web_dir, true)
            .expect("detect web")
            .expect("some web");
        assert!(web_run[0].1.args.contains(&"http.server".to_string()));
        let _ = std::fs::remove_dir_all(&web_dir);
    }
}
