//! Release manifest (`latest.json`) types and version comparison helpers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The file name of a platform's executable in a release.
pub fn asset_name(platform: &str) -> String {
    let extension = if platform.starts_with("windows") { ".exe" } else { "" };
    format!("screen-launcher-{platform}{extension}")
}

pub fn manifest_url(base: &str) -> String {
    format!("{base}/latest/download/latest.json")
}

pub fn asset_url(base: &str, version: &str, name: &str) -> String {
    format!("{base}/download/v{version}/{name}")
}

/// The page of a release, for a player to download it by hand.
pub fn page_url(base: &str, version: &str) -> String {
    format!("{base}/tag/v{version}")
}

/// `latest.json`: the newest release and its executables, by platform.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Manifest {
    pub version: String,
    pub assets: BTreeMap<String, Asset>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub sha256: String,
}

/// Three numbers with dots between them, and nothing else.
fn parse_version(text: &str) -> Option<[u64; 3]> {
    let mut parts = text.split('.');
    let mut numbers = [0_u64; 3];
    for number in &mut numbers {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

/// Whether a version is one launchers can compare.
pub fn is_version(text: &str) -> bool {
    parse_version(text).is_some()
}

/// A version that can't be read is never newer, and nothing is newer than
/// one: the launcher stays where it is instead of guessing.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

/// A name with no folder in it, so the download can only land next to the
/// executable.
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_means_strictly_newer() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        for bad in ["", "1.2", "1.2.3.4", "v1.2.3", "1.2.x", "1.2.3-beta", "1..3", "+1.2.3", " 1.2.3"] {
            assert!(!is_newer(bad, "0.1.0"), "{bad:?} as the candidate");
            assert!(!is_newer("9.9.9", bad), "{bad:?} as the current version");
        }
    }

    #[test]
    fn addresses_follow_the_contract() {
        let base = "https://example.com/releases";
        assert_eq!(manifest_url(base), "https://example.com/releases/latest/download/latest.json");
        assert_eq!(
            asset_url(base, "0.2.0", "screen-launcher-linux-x64"),
            "https://example.com/releases/download/v0.2.0/screen-launcher-linux-x64"
        );
        assert_eq!(page_url(base, "0.2.0"), "https://example.com/releases/tag/v0.2.0");
    }

    #[test]
    fn asset_names_follow_the_contract() {
        assert_eq!(asset_name("windows-x64"), "screen-launcher-windows-x64.exe");
        assert_eq!(asset_name("linux-x64"), "screen-launcher-linux-x64");
        assert_eq!(asset_name("macos-arm64"), "screen-launcher-macos-arm64");
    }
}
