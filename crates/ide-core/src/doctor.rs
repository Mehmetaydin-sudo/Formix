//! Toolchain Doctor — detects installed SDKs, compilers, LSP servers, and DAP debuggers
//! and reports actionable installation hints for missing tools.

use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolCategory {
    Core,
    CompilerSdk,
    LanguageServer,
    Debugger,
}

impl ToolCategory {
    pub const fn label_en(self) -> &'static str {
        match self {
            Self::Core => "Core",
            Self::CompilerSdk => "SDK & Compilers",
            Self::LanguageServer => "Language Servers (LSP)",
            Self::Debugger => "Debuggers (DAP)",
        }
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::Core => "Temel",
            Self::CompilerSdk => "SDK ve Derleyiciler",
            Self::LanguageServer => "Dil Sunucuları (LSP)",
            Self::Debugger => "Hata Ayıklayıcılar (DAP)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolchainCheck {
    pub id: String,
    pub name: String,
    pub category: ToolCategory,
    pub command: String,
    pub installed: bool,
    pub version: Option<String>,
    pub install_hint_en: String,
    pub install_hint_tr: String,
}

struct ToolSpec {
    id: &'static str,
    name: &'static str,
    category: ToolCategory,
    commands: &'static [&'static str],
    version_args: &'static [&'static str],
    hint_en: &'static str,
    hint_tr: &'static str,
}

const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        id: "git",
        name: "Git",
        category: ToolCategory::Core,
        commands: &["git"],
        version_args: &["--version"],
        hint_en: "Install Git from https://git-scm.com/downloads",
        hint_tr: "Git kurulumu: https://git-scm.com/downloads",
    },
    ToolSpec {
        id: "cargo",
        name: "Rust / Cargo",
        category: ToolCategory::CompilerSdk,
        commands: &["cargo"],
        version_args: &["--version"],
        hint_en: "Install via rustup: https://rustup.rs/",
        hint_tr: "rustup ile kurun: https://rustup.rs/",
    },
    ToolSpec {
        id: "dotnet",
        name: ".NET SDK (C# / Avalonia)",
        category: ToolCategory::CompilerSdk,
        commands: &["dotnet"],
        version_args: &["--version"],
        hint_en: "Install .NET 8+ SDK: https://dotnet.microsoft.com/download",
        hint_tr: ".NET 8+ SDK kurun: https://dotnet.microsoft.com/download",
    },
    ToolSpec {
        id: "cmake",
        name: "CMake (C++ / GTK4)",
        category: ToolCategory::CompilerSdk,
        commands: &["cmake"],
        version_args: &["--version"],
        hint_en: "Install CMake: https://cmake.org/download/",
        hint_tr: "CMake kurun: https://cmake.org/download/",
    },
    ToolSpec {
        id: "clangpp",
        name: "Clang++ (C/C++)",
        category: ToolCategory::CompilerSdk,
        commands: &["clang++", "g++"],
        version_args: &["--version"],
        hint_en: "Install LLVM Clang or GCC toolchain",
        hint_tr: "LLVM Clang veya GCC derleyici paketi kurun",
    },
    ToolSpec {
        id: "python",
        name: "Python (PySide6 / Web)",
        category: ToolCategory::CompilerSdk,
        commands: if cfg!(windows) {
            &["python", "python3"]
        } else {
            &["python3", "python"]
        },
        version_args: &["--version"],
        hint_en: "Install Python 3.10+ and `pip install PySide6`",
        hint_tr: "Python 3.10+ kurun ve `pip install PySide6` çalıştırın",
    },
    ToolSpec {
        id: "node",
        name: "Node.js / npm (React)",
        category: ToolCategory::CompilerSdk,
        commands: &["node"],
        version_args: &["--version"],
        hint_en: "Install Node.js LTS: https://nodejs.org/",
        hint_tr: "Node.js LTS kurun: https://nodejs.org/",
    },
    ToolSpec {
        id: "flutter",
        name: "Flutter / Dart SDK",
        category: ToolCategory::CompilerSdk,
        commands: if cfg!(windows) {
            &["flutter.bat", "flutter"]
        } else {
            &["flutter"]
        },
        version_args: &["--version"],
        hint_en: "Install Flutter SDK: https://docs.flutter.dev/get-started/install",
        hint_tr: "Flutter SDK kurun: https://docs.flutter.dev/get-started/install",
    },
    ToolSpec {
        id: "rust_analyzer",
        name: "rust-analyzer",
        category: ToolCategory::LanguageServer,
        commands: &["rust-analyzer"],
        version_args: &["--version"],
        hint_en: "Run: `rustup component add rust-analyzer`",
        hint_tr: "Çalıştırın: `rustup component add rust-analyzer`",
    },
    ToolSpec {
        id: "clangd",
        name: "clangd (C/C++ LSP)",
        category: ToolCategory::LanguageServer,
        commands: &["clangd"],
        version_args: &["--version"],
        hint_en: "Install LLVM/clangd package for C/C++ IntelliSense",
        hint_tr: "C/C++ tamamlama için LLVM/clangd paketini kurun",
    },
    ToolSpec {
        id: "csharp_ls",
        name: "csharp-ls (C# LSP)",
        category: ToolCategory::LanguageServer,
        commands: &["csharp-ls"],
        version_args: &["--version"],
        hint_en: "Run: `dotnet tool install -g csharp-ls`",
        hint_tr: "Çalıştırın: `dotnet tool install -g csharp-ls`",
    },
    ToolSpec {
        id: "pyright",
        name: "pyright-langserver (Python LSP)",
        category: ToolCategory::LanguageServer,
        commands: if cfg!(windows) {
            &["pyright-langserver.cmd", "pyright-langserver"]
        } else {
            &["pyright-langserver"]
        },
        version_args: &["--version"],
        hint_en: "Run: `npm i -g pyright` or `pip install pyright`",
        hint_tr: "Çalıştırın: `npm i -g pyright` veya `pip install pyright`",
    },
    ToolSpec {
        id: "lldb_dap",
        name: "lldb-dap (C/C++/Rust DAP)",
        category: ToolCategory::Debugger,
        commands: &["lldb-dap", "lldb-vscode"],
        version_args: &["--version"],
        hint_en: "Install LLVM with lldb-dap for native debugging",
        hint_tr: "Yerel hata ayıklama için LLVM lldb-dap kurun",
    },
    ToolSpec {
        id: "netcoredbg",
        name: "netcoredbg (C# DAP)",
        category: ToolCategory::Debugger,
        commands: &["netcoredbg"],
        version_args: &["--version"],
        hint_en: "Install Samsung netcoredbg from GitHub Releases",
        hint_tr: "Samsung netcoredbg aracını GitHub Releases üzerinden kurun",
    },
];

/// Probes all known toolchains synchronously (call from a background thread in GUI).
pub fn run_toolchain_doctor() -> Vec<ToolchainCheck> {
    TOOL_SPECS
        .iter()
        .map(|spec| {
            let mut found_cmd = spec.commands[0].to_string();
            let mut installed = false;
            let mut version = None;

            for &cmd_name in spec.commands {
                if let Some(ver) = probe_command_version(cmd_name, spec.version_args) {
                    found_cmd = cmd_name.to_string();
                    installed = true;
                    version = Some(ver);
                    break;
                }
            }

            ToolchainCheck {
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                category: spec.category,
                command: found_cmd,
                installed,
                version,
                install_hint_en: spec.hint_en.to_string(),
                install_hint_tr: spec.hint_tr.to_string(),
            }
        })
        .collect()
}

/// Extracts the first non-empty trimmed version line from command stdout/stderr.
pub fn parse_first_version_line(stdout: &str, stderr: &str) -> Option<String> {
    for src in [stdout, stderr] {
        for line in src.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                let compact = if trimmed.chars().count() > 80 {
                    let prefix: String = trimmed.chars().take(77).collect();
                    format!("{prefix}...")
                } else {
                    trimmed.to_string()
                };
                return Some(compact);
            }
        }
    }
    None
}

fn probe_command_version(program: &str, args: &[&str]) -> Option<String> {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let output = cmd.output().ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        parse_first_version_line(&stdout, &stderr).or_else(|| Some("installed".to_string()))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_version_lines_and_runs_doctor_without_panicking() {
        assert_eq!(
            parse_first_version_line("\ncargo 1.85.0 (abcd)\nextra", ""),
            Some("cargo 1.85.0 (abcd)".to_string())
        );
        assert_eq!(
            parse_first_version_line("", "tool v2.1\n"),
            Some("tool v2.1".to_string())
        );
        let checks = run_toolchain_doctor();
        assert!(checks.len() >= 10);
        // Rust/Cargo is guaranteed installed in the environment running `cargo test`.
        assert!(checks.iter().any(|c| c.id == "cargo" && c.installed));

        // Long multi-byte UTF-8 version output must truncate cleanly without panicking
        let long_tr = format!("{} — Türkçe sürüm bilgisi 1.0", "ğ".repeat(70));
        let truncated = parse_first_version_line(&long_tr, "").expect("truncated");
        assert!(truncated.ends_with("..."));
        assert_eq!(truncated.chars().count(), 80);
    }
}
