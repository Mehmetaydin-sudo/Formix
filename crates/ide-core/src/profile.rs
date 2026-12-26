use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use tracing::warn;

/// Supports both a shell command string (e.g. `"dotnet build"`)
/// and an explicit argv list (e.g. `["dotnet", "build"]`) in TOML profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CommandSpec {
    Shell(String),
    Args(Vec<String>),
}

impl CommandSpec {
    pub fn as_display_string(&self) -> String {
        match self {
            Self::Shell(s) => s.clone(),
            Self::Args(parts) => parts.join(" "),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Shell(s) => s.trim().is_empty(),
            Self::Args(parts) => parts.is_empty(),
        }
    }
}

/// Data-driven language definition loaded from `profiles/*.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageProfile {
    pub name: String,
    pub extensions: Vec<String>,
    #[serde(default)]
    pub treesitter_grammar: Option<String>,
    pub lsp_command: String,
    #[serde(default)]
    pub lsp_args: Vec<String>,
    #[serde(default)]
    pub dap_command: Option<String>,
    #[serde(default)]
    pub dap_args: Vec<String>,
    pub build_command: CommandSpec,
    pub run_command: CommandSpec,
    #[serde(default)]
    pub supports_designer: bool,
    #[serde(default = "default_codegen_target")]
    pub codegen_target: String,
}

fn default_codegen_target() -> String {
    "none".to_string()
}

impl LanguageProfile {
    pub fn from_toml_str(content: &str, source_path: &Path) -> Result<Self, CoreError> {
        let mut profile: Self =
            toml::from_str(content).map_err(|source| CoreError::ParseProfile {
                path: source_path.to_path_buf(),
                source: Box::new(source),
            })?;

        if profile.name.trim().is_empty() {
            return Err(CoreError::InvalidProfile {
                path: source_path.to_path_buf(),
                reason: "field 'name' must not be empty".to_string(),
            });
        }

        if profile.extensions.is_empty() {
            return Err(CoreError::InvalidProfile {
                path: source_path.to_path_buf(),
                reason: "field 'extensions' must contain at least one extension".to_string(),
            });
        }

        profile.extensions = profile
            .extensions
            .into_iter()
            .map(|ext| normalize_extension(&ext))
            .filter(|ext| !ext.is_empty())
            .collect();

        if profile.extensions.is_empty() {
            return Err(CoreError::InvalidProfile {
                path: source_path.to_path_buf(),
                reason: "field 'extensions' did not contain valid extensions".to_string(),
            });
        }

        Ok(profile)
    }

    pub fn from_file(path: &Path) -> Result<Self, CoreError> {
        let content = fs::read_to_string(path).map_err(|source| CoreError::ReadProfile {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_toml_str(&content, path)
    }
}

/// Normalizes a file extension to lowercase with a leading dot (e.g. `"CPP"` -> `".cpp"`).
pub fn normalize_extension(ext: &str) -> String {
    let trimmed = ext.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with('.') {
        trimmed
    } else {
        format!(".{trimmed}")
    }
}

/// Non-fatal issue encountered while loading one profile file from a directory.
#[derive(Debug, Clone)]
pub struct ProfileLoadWarning {
    pub path: PathBuf,
    pub message: String,
}

/// Runtime registry of all language profiles discovered from `profiles/*.toml`.
#[derive(Debug, Clone, Default)]
pub struct ProfileRegistry {
    profiles: Vec<LanguageProfile>,
    ext_index: HashMap<String, usize>,
    warnings: Vec<ProfileLoadWarning>,
}

impl ProfileRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads all `.toml` files from `dir` in deterministic filename order.
    /// Individual malformed profiles are recorded as warnings instead of aborting startup.
    pub fn load_from_dir(dir: &Path) -> Result<Self, CoreError> {
        if !dir.exists() || !dir.is_dir() {
            return Err(CoreError::ProfilesDirNotFound(dir.to_path_buf()));
        }

        let entries = fs::read_dir(dir).map_err(|source| CoreError::ReadDir {
            path: dir.to_path_buf(),
            source,
        })?;

        let mut toml_files = Vec::new();
        for entry_res in entries {
            let entry = entry_res.map_err(|source| CoreError::ReadDir {
                path: dir.to_path_buf(),
                source,
            })?;
            let path = entry.path();
            let is_toml = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("toml"));
            if path.is_file() && is_toml {
                toml_files.push(path);
            }
        }

        toml_files.sort();

        let mut registry = Self::new();
        for file_path in toml_files {
            match LanguageProfile::from_file(&file_path) {
                Ok(profile) => registry.register(profile),
                Err(err) => {
                    warn!("Skipping invalid language profile {:?}: {}", file_path, err);
                    registry.warnings.push(ProfileLoadWarning {
                        path: file_path,
                        message: err.to_string(),
                    });
                }
            }
        }

        Ok(registry)
    }

    pub fn register(&mut self, profile: LanguageProfile) {
        let idx = self.profiles.len();
        for ext in &profile.extensions {
            let normalized = normalize_extension(ext);
            if !normalized.is_empty() {
                self.ext_index.insert(normalized, idx);
            }
        }
        self.profiles.push(profile);
    }

    pub fn profiles(&self) -> &[LanguageProfile] {
        &self.profiles
    }

    pub fn warnings(&self) -> &[ProfileLoadWarning] {
        &self.warnings
    }

    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    pub fn find_by_extension(&self, ext: &str) -> Option<&LanguageProfile> {
        let normalized = normalize_extension(ext);
        self.ext_index
            .get(&normalized)
            .and_then(|&idx| self.profiles.get(idx))
    }

    pub fn find_for_path(&self, path: &Path) -> Option<&LanguageProfile> {
        let ext = path.extension()?.to_str()?;
        self.find_by_extension(ext)
    }

    pub fn find_by_name(&self, name: &str) -> Option<&LanguageProfile> {
        self.profiles
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_{prefix}_{nanos}"));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn parses_valid_profile_and_normalizes_extensions() {
        let raw = r#"
name = "C++"
extensions = ["CPP", ".hpp", ".cc"]
lsp_command = "clangd"
lsp_args = ["--background-index"]
build_command = "g++ -std=c++20 {file} -o {output}"
run_command = "{output}"
supports_designer = true
codegen_target = "cpp-gtk4"
"#;
        let profile = LanguageProfile::from_toml_str(raw, Path::new("cpp.toml"))
            .expect("valid TOML should parse");

        assert_eq!(profile.name, "C++");
        assert_eq!(profile.extensions, vec![".cpp", ".hpp", ".cc"]);
        assert_eq!(profile.lsp_command, "clangd");
        assert_eq!(profile.lsp_args, vec!["--background-index"]);
        assert!(profile.supports_designer);
        assert_eq!(profile.codegen_target, "cpp-gtk4");
    }

    #[test]
    fn loads_directory_resolves_paths_and_records_bad_files_as_warnings() {
        let dir = unique_temp_dir("profiles_test");
        let c_path = dir.join("c.toml");
        let cs_path = dir.join("csharp.toml");
        let bad_path = dir.join("broken.toml");

        fs::write(
            &c_path,
            r#"
name = "C"
extensions = [".c", ".h"]
lsp_command = "clangd"
lsp_args = []
build_command = "gcc {file} -o {output}"
run_command = "{output}"
supports_designer = false
codegen_target = "none"
"#,
        )
        .expect("write c.toml");

        fs::write(
            &cs_path,
            r#"
name = "C#"
extensions = [".cs", ".csproj"]
lsp_command = "csharp-ls"
lsp_args = []
build_command = ["dotnet", "build"]
run_command = ["dotnet", "run"]
supports_designer = true
codegen_target = "csharp-avalonia"
"#,
        )
        .expect("write csharp.toml");

        fs::write(&bad_path, "this is = [not valid toml").expect("write broken.toml");

        let registry = ProfileRegistry::load_from_dir(&dir).expect("load_from_dir should succeed");
        assert_eq!(registry.len(), 2);
        assert_eq!(registry.warnings().len(), 1);

        let c_profile = registry
            .find_for_path(Path::new("src/main.c"))
            .expect("should resolve .c");
        assert_eq!(c_profile.name, "C");
        assert!(!c_profile.supports_designer);

        let cs_profile = registry
            .find_for_path(Path::new("Forms/MainForm.CS"))
            .expect("should resolve .CS case-insensitively");
        assert_eq!(cs_profile.name, "C#");
        assert_eq!(cs_profile.build_command.as_display_string(), "dotnet build");
        assert!(cs_profile.supports_designer);
        assert_eq!(cs_profile.codegen_target, "csharp-avalonia");

        assert!(registry.find_for_path(Path::new("README.md")).is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn loads_workspace_default_profiles_without_warnings() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let workspace_profiles = manifest_dir.join("..").join("..").join("profiles");
        let registry = ProfileRegistry::load_from_dir(&workspace_profiles)
            .expect("workspace profiles/ directory should load");

        assert!(registry.warnings().is_empty());
        assert_eq!(registry.len(), 10);
        let dart = registry
            .find_for_path(Path::new("lib/main.dart"))
            .expect("Flutter Dart profile");
        assert_eq!(dart.codegen_target, "flutter_dart");
        let svelte = registry
            .find_for_path(Path::new("src/App.svelte"))
            .expect("Svelte profile");
        assert_eq!(svelte.codegen_target, "svelte_tailwind");
        let c = registry
            .find_for_path(Path::new("main.c"))
            .expect("C profile");
        assert_eq!(c.treesitter_grammar.as_deref(), Some("c"));

        let cpp = registry
            .find_for_path(Path::new("main.cpp"))
            .expect("C++ profile");
        assert_eq!(cpp.treesitter_grammar.as_deref(), Some("cpp"));

        let cs = registry
            .find_for_path(Path::new("Program.cs"))
            .expect("C# profile");
        assert_eq!(cs.treesitter_grammar.as_deref(), Some("csharp"));

        let py = registry
            .find_for_path(Path::new("main.py"))
            .expect("Python profile");
        assert_eq!(py.treesitter_grammar.as_deref(), Some("python"));
        assert_eq!(py.codegen_target, "python_pyside6");

        let rs = registry
            .find_for_path(Path::new("main.rs"))
            .expect("Rust profile");
        assert_eq!(rs.treesitter_grammar.as_deref(), Some("rust"));
        assert_eq!(rs.codegen_target, "rust_egui");
    }
}
