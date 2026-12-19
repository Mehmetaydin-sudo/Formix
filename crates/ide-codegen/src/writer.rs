use crate::error::CodegenError;
use crate::GeneratedFiles;
use std::fs;
use std::path::{Path, PathBuf};

/// Summary returned after persisting generated code files to disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteReport {
    pub designer_path: PathBuf,
    pub user_stub_path: PathBuf,
    /// `true` if the user stub was freshly created; `false` if an existing user file was preserved.
    pub user_stub_created: bool,
}

/// Persists `GeneratedFiles` safely:
/// - `designer_file` is always written/overwritten.
/// - `user_stub_file` is ONLY created if it does not already exist on disk, protecting user logic.
pub fn write_generated_files(
    output_dir: &Path,
    files: &GeneratedFiles,
) -> Result<WriteReport, CodegenError> {
    let designer_path = output_dir.join(&files.designer_file.relative_path);
    write_with_parents(&designer_path, &files.designer_file.content)?;

    let user_stub_path = output_dir.join(&files.user_stub_file.relative_path);
    let user_stub_created = if !user_stub_path.exists() {
        write_with_parents(&user_stub_path, &files.user_stub_file.content)?;
        true
    } else {
        false
    };

    Ok(WriteReport {
        designer_path,
        user_stub_path,
        user_stub_created,
    })
}

fn write_with_parents(path: &Path, content: &str) -> Result<(), CodegenError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent).map_err(|source| CodegenError::CreateDir {
                path: parent.to_path_buf(),
                source,
            })?;
        }
    }
    fs::write(path, content).map_err(|source| CodegenError::WriteFile {
        path: path.to_path_buf(),
        source,
    })
}
