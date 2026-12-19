use crate::error::CodegenError;
use crate::{CodeGenerator, GeneratedFile, GeneratedFiles, UiDocument};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Declarative TOML manifest describing an external CLI codegen plugin (`plugins/*.toml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodegenPluginManifest {
    pub target_id: String,
    pub display_name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Debug, Serialize)]
struct PluginRequest<'a> {
    form_name: &'a str,
    design: &'a UiDocument,
}

#[derive(Debug, Deserialize)]
struct PluginFileResponse {
    relative_path: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct PluginResponse {
    designer_file: PluginFileResponse,
    user_stub_file: PluginFileResponse,
}

/// External out-of-process `CodeGenerator` plugin adapter.
///
/// Protocol:
/// 1. Formix spawns `command [args...]` and writes JSON `{"form_name": "...", "design": {...}}` to `stdin`.
/// 2. The plugin prints JSON `{"designer_file": {"relative_path": "...", "content": "..."}, "user_stub_file": {...}}` to `stdout`.
///
/// This allows community targets (Flutter, Vue, SwiftUI, Tkinter, etc.) to be written in any language
/// without recompiling Formix.
pub struct CliPluginGenerator {
    manifest: CodegenPluginManifest,
}

impl CliPluginGenerator {
    pub fn new(manifest: CodegenPluginManifest) -> Self {
        Self { manifest }
    }

    pub fn from_toml_file(path: &Path) -> Result<Self, CodegenError> {
        let raw = fs::read_to_string(path).map_err(|source| CodegenError::WriteFile {
            path: path.to_path_buf(),
            source,
        })?;
        let manifest: CodegenPluginManifest =
            toml::from_str(&raw).map_err(|err| CodegenError::InvalidDesign {
                form: path.display().to_string(),
                reason: format!("invalid plugin manifest: {err}"),
            })?;
        Ok(Self::new(manifest))
    }

    pub fn manifest(&self) -> &CodegenPluginManifest {
        &self.manifest
    }
}

impl CodeGenerator for CliPluginGenerator {
    fn target_id(&self) -> &str {
        &self.manifest.target_id
    }

    fn display_name(&self) -> &str {
        &self.manifest.display_name
    }

    fn generate(&self, doc: &UiDocument, form_name: &str) -> Result<GeneratedFiles, CodegenError> {
        let payload = serde_json::to_string(&PluginRequest {
            form_name,
            design: doc,
        })
        .map_err(|err| CodegenError::InvalidDesign {
            form: form_name.to_string(),
            reason: format!("failed to serialize plugin payload: {err}"),
        })?;

        #[allow(unused_mut)]
        let mut cmd = Command::new(&self.manifest.command);
        cmd.args(&self.manifest.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }

        let mut child = cmd.spawn().map_err(|err| CodegenError::InvalidDesign {
            form: form_name.to_string(),
            reason: format!(
                "failed to launch codegen plugin '{}': {err}",
                self.manifest.command
            ),
        })?;

        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(payload.as_bytes());
        }

        let output = child
            .wait_with_output()
            .map_err(|err| CodegenError::InvalidDesign {
                form: form_name.to_string(),
                reason: format!("codegen plugin I/O error: {err}"),
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(CodegenError::InvalidDesign {
                form: form_name.to_string(),
                reason: format!(
                    "plugin '{}' exited with {}: {}",
                    self.manifest.target_id,
                    output.status,
                    stderr.trim()
                ),
            });
        }

        let parsed: PluginResponse =
            serde_json::from_slice(&output.stdout).map_err(|err| CodegenError::InvalidDesign {
                form: form_name.to_string(),
                reason: format!(
                    "plugin '{}' returned invalid JSON: {err}",
                    self.manifest.target_id
                ),
            })?;

        Ok(GeneratedFiles {
            designer_file: GeneratedFile {
                relative_path: PathBuf::from(parsed.designer_file.relative_path),
                content: parsed.designer_file.content,
            },
            user_stub_file: GeneratedFile {
                relative_path: PathBuf::from(parsed.user_stub_file.relative_path),
                content: parsed.user_stub_file.content,
            },
        })
    }
}

/// Discovers and parses all `*.toml` external codegen plugin manifests inside `dir`.
pub fn discover_cli_plugins(dir: &Path) -> Vec<CliPluginGenerator> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut plugins = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
        {
            if let Ok(plugin) = CliPluginGenerator::from_toml_file(&path) {
                plugins.push(plugin);
            }
        }
    }
    plugins
}
