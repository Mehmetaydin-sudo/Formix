use crate::error::FsError;
use std::fs;
use std::path::Path;

/// Reads a UTF-8 file cleanly, normalizing CRLF line endings to LF for internal editing.
pub fn read_file_to_string(path: &Path) -> Result<String, FsError> {
    let raw = fs::read_to_string(path).map_err(|source| FsError::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(raw.replace("\r\n", "\n"))
}

/// Writes UTF-8 text to disk, creating missing parent directories automatically.
pub fn write_string_to_file(path: &Path, content: &str) -> Result<(), FsError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent).map_err(|source| FsError::CreateDir {
                path: parent.to_path_buf(),
                source,
            })?;
        }
    }
    fs::write(path, content).map_err(|source| FsError::WriteFile {
        path: path.to_path_buf(),
        source,
    })
}

/// Creates a new empty file (and missing parent directories) if it does not already exist.
pub fn create_file(path: &Path) -> Result<(), FsError> {
    if !path.exists() {
        write_string_to_file(path, "")?;
    }
    Ok(())
}

/// Creates a directory recursively.
pub fn create_directory(path: &Path) -> Result<(), FsError> {
    fs::create_dir_all(path).map_err(|source| FsError::CreateDir {
        path: path.to_path_buf(),
        source,
    })
}
