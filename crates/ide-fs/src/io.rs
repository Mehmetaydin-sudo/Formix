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

/// Renames or moves a file or directory on disk.
pub fn rename_entry(from: &Path, to: &Path) -> Result<(), FsError> {
    if !from.exists() {
        return Err(FsError::NotFound(from.to_path_buf()));
    }
    fs::rename(from, to).map_err(|source| FsError::WriteFile {
        path: to.to_path_buf(),
        source,
    })
}

/// Deletes a file or directory recursively.
pub fn delete_entry(path: &Path) -> Result<(), FsError> {
    if !path.exists() {
        return Err(FsError::NotFound(path.to_path_buf()));
    }
    if path.is_dir() {
        fs::remove_dir_all(path).map_err(|source| FsError::WriteFile {
            path: path.to_path_buf(),
            source,
        })
    } else {
        fs::remove_file(path).map_err(|source| FsError::WriteFile {
            path: path.to_path_buf(),
            source,
        })
    }
}

/// Duplicates a file next to the original using `<stem>_copy.<ext>` (incrementing if taken).
pub fn duplicate_file(path: &Path) -> Result<std::path::PathBuf, FsError> {
    if !path.exists() || !path.is_file() {
        return Err(FsError::NotFound(path.to_path_buf()));
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();

    let mut candidate = parent.join(format!("{stem}_copy{ext}"));
    let mut counter = 2usize;
    while candidate.exists() {
        candidate = parent.join(format!("{stem}_copy_{counter}{ext}"));
        counter += 1;
    }
    fs::copy(path, &candidate).map_err(|source| FsError::WriteFile {
        path: candidate.clone(),
        source,
    })?;
    Ok(candidate)
}
