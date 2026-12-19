use serde_json::Value;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/Mehmetaydin-sudo/Formix/releases?per_page=10";

/// Metadata for the latest available Formix GitHub Release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: String,
    pub asset_name: String,
    pub asset_download_url: String,
    pub checksums_url: Option<String>,
}

/// Platform-specific archive asset name published by `.github/workflows/release.yml`.
pub const fn platform_asset_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "formix-windows-x86_64.zip"
    }
    #[cfg(target_os = "macos")]
    {
        "formix-macos-arm64.tar.gz"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "formix-linux-x86_64.tar.gz"
    }
}

/// Parsed semantic version supporting optional pre-release tags (`alpha`, `beta`, `rc.1`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedVersion {
    major: u64,
    minor: u64,
    patch: u64,
    /// `None` means a stable release (higher precedence than any pre-release of the same triple).
    pre: Option<Vec<PrePart>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PrePart {
    Num(u64),
    Text(String),
}

impl Ord for PrePart {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.cmp(b),
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            // SemVer 2.0: numeric identifiers always have lower precedence than non-numeric.
            (Self::Num(_), Self::Text(_)) => std::cmp::Ordering::Less,
            (Self::Text(_), Self::Num(_)) => std::cmp::Ordering::Greater,
        }
    }
}

impl PartialOrd for PrePart {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ParsedVersion {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => std::cmp::Ordering::Equal,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (Some(_), None) => std::cmp::Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for ParsedVersion {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_version(raw: &str) -> Option<ParsedVersion> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let (core, pre_raw) = match trimmed.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (trimmed, None),
    };
    let mut nums = core.split('.');
    let major = nums.next()?.parse::<u64>().ok()?;
    let minor = nums.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = nums.next().unwrap_or("0").parse::<u64>().ok()?;
    let pre = pre_raw.map(|p| {
        p.split('.')
            .map(|seg| match seg.parse::<u64>() {
                Ok(n) => PrePart::Num(n),
                Err(_) => PrePart::Text(seg.to_ascii_lowercase()),
            })
            .collect()
    });
    Some(ParsedVersion {
        major,
        minor,
        patch,
        pre,
    })
}

/// Returns `true` when `candidate` is strictly newer than `current` under SemVer 2.0 rules.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_version(current), parse_version(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Parses GitHub `/releases` JSON array and picks the highest-version non-draft release
/// that includes an archive matching `target_asset` (e.g. `formix-windows-x86_64.zip`).
pub fn parse_latest_release_for_asset(json_str: &str, target_asset: &str) -> Option<ReleaseInfo> {
    let parsed: Value = serde_json::from_str(json_str).ok()?;
    let releases = parsed.as_array()?;

    let mut best: Option<(ParsedVersion, ReleaseInfo)> = None;

    for rel in releases {
        if rel.get("draft").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let Some(tag_name) = rel.get("tag_name").and_then(Value::as_str) else {
            continue;
        };
        let Some(version) = parse_version(tag_name) else {
            continue;
        };
        let html_url = rel
            .get("html_url")
            .and_then(Value::as_str)
            .unwrap_or("https://github.com/Mehmetaydin-sudo/Formix/releases")
            .to_string();
        let Some(assets) = rel.get("assets").and_then(Value::as_array) else {
            continue;
        };

        let mut asset_url: Option<String> = None;
        let mut checksums_url: Option<String> = None;
        for asset in assets {
            let name = asset.get("name").and_then(Value::as_str).unwrap_or("");
            let url = asset
                .get("browser_download_url")
                .and_then(Value::as_str)
                .unwrap_or("");
            if name.eq_ignore_ascii_case(target_asset) && !url.is_empty() {
                asset_url = Some(url.to_string());
            } else if name.eq_ignore_ascii_case("SHA256SUMS.txt") && !url.is_empty() {
                checksums_url = Some(url.to_string());
            }
        }

        let Some(download_url) = asset_url else {
            continue;
        };

        let info = ReleaseInfo {
            tag_name: tag_name.to_string(),
            html_url,
            asset_name: target_asset.to_string(),
            asset_download_url: download_url,
            checksums_url,
        };

        let replace = match &best {
            None => true,
            Some((best_ver, _)) => version > *best_ver,
        };
        if replace {
            best = Some((version, info));
        }
    }

    best.map(|(_, info)| info)
}

/// Extracts the expected 64-hex-character SHA-256 digest for `filename` from a `SHA256SUMS.txt` body.
pub fn extract_sha256_for_asset(sums_content: &str, filename: &str) -> Option<String> {
    for line in sums_content.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        let clean_name = name.trim_start_matches('*');
        if clean_name.eq_ignore_ascii_case(filename)
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_and_prerelease_versions_accurately() {
        assert!(is_newer_version("0.4.0-beta", "v1.0.0-rc.1"));
        assert!(is_newer_version("1.0.0-rc.1", "v1.0.0-rc.2"));
        assert!(is_newer_version("1.0.0-rc.1", "v1.0.0"));
        assert!(is_newer_version("1.0.0", "v1.0.1"));
        assert!(!is_newer_version("1.0.0-rc.1", "v1.0.0-rc.1"));
        assert!(!is_newer_version("1.0.0", "v1.0.0-rc.1"));
        assert!(!is_newer_version("1.0.0-rc.1", "v0.4.0-beta"));
    }

    #[test]
    fn parses_highest_release_with_matching_asset_and_checksum() {
        let sample = r#"[
          {
            "tag_name": "v1.0.0-rc.1",
            "draft": false,
            "html_url": "https://github.com/Mehmetaydin-sudo/Formix/releases/tag/v1.0.0-rc.1",
            "assets": [
              { "name": "formix-windows-x86_64.zip", "browser_download_url": "https://example.com/win-rc1.zip" },
              { "name": "SHA256SUMS.txt", "browser_download_url": "https://example.com/SHA256SUMS.txt" }
            ]
          },
          {
            "tag_name": "v1.0.0",
            "draft": false,
            "html_url": "https://github.com/Mehmetaydin-sudo/Formix/releases/tag/v1.0.0",
            "assets": [
              { "name": "formix-windows-x86_64.zip", "browser_download_url": "https://example.com/win-1.0.0.zip" },
              { "name": "SHA256SUMS.txt", "browser_download_url": "https://example.com/SHA256SUMS-1.0.0.txt" }
            ]
          }
        ]"#;

        let latest = parse_latest_release_for_asset(sample, "formix-windows-x86_64.zip")
            .expect("should select v1.0.0");
        assert_eq!(latest.tag_name, "v1.0.0");
        assert_eq!(
            latest.asset_download_url,
            "https://example.com/win-1.0.0.zip"
        );
        assert_eq!(
            latest.checksums_url.as_deref(),
            Some("https://example.com/SHA256SUMS-1.0.0.txt")
        );

        let sums = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  formix-windows-x86_64.zip\n";
        assert_eq!(
            extract_sha256_for_asset(sums, "formix-windows-x86_64.zip").as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
    }
}
