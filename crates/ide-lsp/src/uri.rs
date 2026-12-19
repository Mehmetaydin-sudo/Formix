use std::path::{Path, PathBuf};

/// Converts a local filesystem path into a standards-compliant `file:///` URI.
pub fn path_to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let normalized = if raw.starts_with("//?/") {
        raw.trim_start_matches("//?/").to_string()
    } else {
        raw
    };

    let encoded = percent_encode_path(&normalized);
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

/// Converts a `file:///` URI returned by an LSP server back to a native `PathBuf`.
pub fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let decoded = percent_decode(rest);

    // Strip leading '/' before a Windows drive prefix like `/C:/foo/bar.c`.
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        Some(PathBuf::from(&decoded[1..]))
    } else {
        Some(PathBuf::from(decoded))
    }
}

fn percent_encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        let keep =
            byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~' | b':');
        if keep {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_windows_and_unix_paths_to_and_from_uris() {
        let win_uri = path_to_file_uri(Path::new(r"C:\Users\dev\My Project\main.c"));
        assert_eq!(win_uri, "file:///C:/Users/dev/My%20Project/main.c");
        let win_back = file_uri_to_path(&win_uri).expect("decode windows uri");
        assert_eq!(win_back, PathBuf::from("C:/Users/dev/My Project/main.c"));

        let unix_uri = path_to_file_uri(Path::new("/home/arch/formix/src/main.cpp"));
        assert_eq!(unix_uri, "file:///home/arch/formix/src/main.cpp");
        let unix_back = file_uri_to_path(&unix_uri).expect("decode unix uri");
        assert_eq!(unix_back, PathBuf::from("/home/arch/formix/src/main.cpp"));

        // RFC 8089 `file://localhost/...` form
        let localhost_win =
            file_uri_to_path("file://localhost/C:/Users/dev/app.cs").expect("localhost win");
        assert_eq!(localhost_win, PathBuf::from("C:/Users/dev/app.cs"));
        let localhost_unix =
            file_uri_to_path("file://localhost/home/arch/app.c").expect("localhost unix");
        assert_eq!(localhost_unix, PathBuf::from("/home/arch/app.c"));
    }
}
