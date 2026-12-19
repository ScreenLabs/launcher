//! Keeping the launcher itself up to date.
//!
//! Every launcher release carries a `latest.json` saying which version it is
//! and the sha256 of each platform's executable. The launcher reads the one of
//! the newest release, and when that is ahead of itself downloads its own
//! platform's file and puts it where the running executable is.

use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::http::{self, DownloadError};

/// The version of the executable that is running.
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where the releases are. Launchers already in players' hands look here, so
/// this address and the ones built from it are a contract.
pub const RELEASES_URL: &str = "https://github.com/ScreenLabs/launcher/releases";

/// Takes updates from another address. Development builds only.
pub const UPDATE_URL_ENV: &str = "SCREEN_UPDATE_URL";

/// Where this build takes updates from, if it updates itself at all. A
/// development build does not, unless [`UPDATE_URL_ENV`] points somewhere.
pub fn source() -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var(UPDATE_URL_ENV).ok().filter(|url| !url.is_empty()).map(|url| url.trim_end_matches('/').to_string())
    } else {
        Some(RELEASES_URL.to_string())
    }
}

/// The name releases use for the system this executable was built for.
pub fn platform() -> Option<&'static str> {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("windows-x64")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("linux-x64")
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("macos-arm64")
    } else {
        None
    }
}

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

#[derive(thiserror::Error, Debug)]
pub enum UpdateError {
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("o arquivo de versão do launcher está errado: {0}")]
    BadManifest(&'static str),
    #[error("o launcher novo veio corrompido (sha256 {actual}, esperado {expected})")]
    HashMismatch { expected: String, actual: String },
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
}

/// What [`check`] found out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    UpToDate,
    /// There is a newer version, but no executable of it for this system.
    NoBuild { version: String },
    Asset { version: String, name: String, sha256: String },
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
fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':'])
}

/// Reads `latest.json` and says whether it is ahead of `current`.
pub async fn check(
    client: &reqwest::Client,
    base: &str,
    current: &str,
    platform: Option<&str>,
) -> Result<Found, UpdateError> {
    let url = manifest_url(base);
    let text = http::get_text(client, &url).await?;
    let manifest: Manifest = serde_json::from_str(&text).map_err(|source| DownloadError::Json { url, source })?;

    if !is_version(&manifest.version) {
        return Err(UpdateError::BadManifest("a versão não são três números"));
    }
    if !is_newer(&manifest.version, current) {
        return Ok(Found::UpToDate);
    }
    let Some(asset) = platform.and_then(|platform| manifest.assets.get(platform)) else {
        return Ok(Found::NoBuild { version: manifest.version });
    };
    if !is_plain_name(&asset.name) {
        return Err(UpdateError::BadManifest("o nome do executável precisa ser só um nome de arquivo"));
    }
    if asset.sha256.len() != 64 || !asset.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(UpdateError::BadManifest("o sha256 precisa ter 64 dígitos hexadecimais"));
    }
    Ok(Found::Asset { version: manifest.version, name: asset.name.clone(), sha256: asset.sha256.clone() })
}

/// How an attempt to update ended, when it did not fail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    UpToDate,
    /// The new executable is in place; the next start runs it.
    Installed { version: String },
    /// There is a newer version, but it could not be put in place here. The
    /// player can take it from `page`.
    Manual { version: String, page: String },
}

/// `path` with `suffix` after its whole name: `launcher.exe` gives `launcher.exe.new`.
fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Puts `new` where `exe` is. The executable that was there stays next to
/// it as `<exe>.old`: a running program can be renamed but not removed. If
/// the new one can't take the place, the old one gets its name back, so
/// there is always a whole executable under `exe`. `new` has to be runnable
/// already: this only renames.
pub fn swap(exe: &Path, new: &Path) -> io::Result<()> {
    let old = sibling(exe, ".old");
    match std::fs::remove_file(&old) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {},
    }
    std::fs::rename(exe, &old)?;
    if let Err(error) = std::fs::rename(new, exe) {
        if let Err(undo) = std::fs::rename(&old, exe) {
            log::error!("não consegui devolver {} ao lugar: {undo}", exe.display());
        }
        return Err(error);
    }
    Ok(())
}

/// A downloaded file is not a program until the system is told so.
fn make_executable(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Removes what an earlier update left next to the executable. Meant for
/// the start of the program, when the `.old` one is no longer running.
pub fn cleanup(exe: &Path) {
    for suffix in [".old", ".new", ".new.part"] {
        let _ = std::fs::remove_file(sibling(exe, suffix));
    }
}

/// Downloads the executable at `url` to next to `exe`, and swaps it in only
/// if its sha256 is the one expected.
pub async fn install(client: &reqwest::Client, url: &str, sha256: &str, exe: &Path) -> Result<(), UpdateError> {
    let new = sibling(exe, ".new");
    let io_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source| UpdateError::Io { path, source }
    };

    http::download(client, url, &new, None).await.map_err(|error| match error {
        // A disk that refuses the file is not a network problem: the player
        // can still take the update by hand.
        DownloadError::Io { path, source } => UpdateError::Io { path, source },
        other => UpdateError::Download(other),
    })?;

    let checked = http::sha256_file(&new).map_err(io_error(&new)).and_then(|actual| {
        if actual.eq_ignore_ascii_case(sha256) {
            Ok(())
        } else {
            Err(UpdateError::HashMismatch { expected: sha256.to_string(), actual })
        }
    });
    let swapped = checked
        // On the disk for real before it takes the executable's name: a
        // power cut right after the swap must not leave an empty file there.
        .and_then(|()| std::fs::OpenOptions::new().write(true).open(&new).and_then(|file| file.sync_all()).map_err(io_error(&new)))
        .and_then(|()| make_executable(&new).map_err(io_error(&new)))
        .and_then(|()| swap(exe, &new).map_err(io_error(exe)));
    if swapped.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    swapped
}

/// The whole update: look for a newer version and put it in place.
pub async fn run(
    client: &reqwest::Client,
    base: &str,
    current: &str,
    platform: Option<&str>,
    exe: &Path,
) -> Result<Outcome, UpdateError> {
    let (version, name, sha256) = match check(client, base, current, platform).await? {
        Found::UpToDate => return Ok(Outcome::UpToDate),
        Found::NoBuild { version } => return Ok(Outcome::Manual { page: page_url(base, &version), version }),
        Found::Asset { version, name, sha256 } => (version, name, sha256),
    };
    match install(client, &asset_url(base, &version, &name), &sha256, exe).await {
        Ok(()) => Ok(Outcome::Installed { version }),
        Err(UpdateError::Io { path, source }) => {
            log::warn!("não consegui trocar o executável ({}: {source}); a versão {version} fica para baixar à mão", path.display());
            Ok(Outcome::Manual { page: page_url(base, &version), version })
        },
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{self, test_server::*};

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn manifest(version: &str, name: &str, sha256: &str) -> Vec<u8> {
        ok(serde_json::json!({ "version": version, "assets": { "linux-x64": { "name": name, "sha256": sha256 } } })
            .to_string()
            .as_bytes())
    }

    async fn serving(manifest: Vec<u8>) -> String {
        serve_paths(vec![("/latest/download/latest.json", manifest)]).await
    }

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
        assert_eq!(RELEASES_URL, "https://github.com/ScreenLabs/launcher/releases");
    }

    #[test]
    fn asset_names_follow_the_contract() {
        assert_eq!(asset_name("windows-x64"), "screen-launcher-windows-x64.exe");
        assert_eq!(asset_name("linux-x64"), "screen-launcher-linux-x64");
        assert_eq!(asset_name("macos-arm64"), "screen-launcher-macos-arm64");
    }

    #[tokio::test]
    async fn check_finds_the_build_for_this_platform() {
        let base = serving(manifest("0.2.0", "screen-launcher-linux-x64", HASH)).await;

        let found = check(&http::client(), &base, "0.1.0", Some("linux-x64")).await.unwrap();

        assert_eq!(
            found,
            Found::Asset { version: "0.2.0".into(), name: "screen-launcher-linux-x64".into(), sha256: HASH.into() }
        );
    }

    #[tokio::test]
    async fn check_is_up_to_date_for_same_or_older() {
        for published in ["0.1.0", "0.0.9"] {
            let base = serving(manifest(published, "screen-launcher-linux-x64", HASH)).await;
            let found = check(&http::client(), &base, "0.1.0", Some("linux-x64")).await.unwrap();
            assert_eq!(found, Found::UpToDate, "{published}");
        }
    }

    #[tokio::test]
    async fn check_reports_a_newer_version_without_a_build() {
        let base = serving(manifest("0.2.0", "screen-launcher-linux-x64", HASH)).await;
        for platform in [None, Some("windows-x64")] {
            let found = check(&http::client(), &base, "0.1.0", platform).await.unwrap();
            assert_eq!(found, Found::NoBuild { version: "0.2.0".into() }, "{platform:?}");
        }
    }

    #[tokio::test]
    async fn check_refuses_a_bad_manifest() {
        let bad = [
            manifest("0.2.0", "../x", HASH),
            manifest("0.2.0", "a/b", HASH),
            manifest("0.2.0", "c:\\x", HASH),
            manifest("0.2.0", "", HASH),
            manifest("0.2.0", ".hidden", HASH),
            manifest("0.2.0", "screen-launcher-linux-x64", "0123456789"),
            manifest("0.2.0", "screen-launcher-linux-x64", &"z".repeat(64)),
            manifest("0.2.x", "screen-launcher-linux-x64", HASH),
        ];
        for (index, manifest) in bad.into_iter().enumerate() {
            let base = serving(manifest).await;
            let result = check(&http::client(), &base, "0.1.0", Some("linux-x64")).await;
            assert!(matches!(result, Err(UpdateError::BadManifest(_))), "manifest {index}: {result:?}");
        }

        let base = serving(ok(b"<html>oops</html>")).await;
        let result = check(&http::client(), &base, "0.1.0", Some("linux-x64")).await;
        assert!(matches!(result, Err(UpdateError::Download(_))), "{result:?}");
    }

    #[tokio::test]
    async fn check_fails_quietly_on_404() {
        let base = serve_paths(vec![]).await;
        let result = check(&http::client(), &base, "0.1.0", Some("linux-x64")).await;
        assert!(matches!(result, Err(UpdateError::Download(http::DownloadError::Status { status, .. })) if status == 404), "{result:?}");
    }

    #[test]
    fn sha256_of_a_file() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("hello");
        std::fs::write(&path, b"hello").unwrap();
        assert_eq!(
            http::sha256_file(&path).unwrap(),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn a_development_build_does_not_update_itself_unless_asked() {
        // Tests are development builds, and nothing here sets the variable.
        assert_eq!(source(), None);
    }
}

#[cfg(test)]
mod install_tests {
    use super::*;
    use crate::http::{self, test_server::*};

    const ASSET: &str = "screen-launcher-linux-x64";
    const NEW_BUILD: &[u8] = b"new build";
    const NEW_BUILD_SHA256: &str = "b0a2e35f3f1a9e35a8d5d8d0d5e3a3c1d0f6b2e4c9a7f1e2d3c4b5a697887766";

    fn sha256_of(bytes: &[u8]) -> String {
        use sha2::Digest;
        hex::encode(sha2::Sha256::digest(bytes))
    }

    /// A folder with an "executable" whose content is `old`.
    fn installed() -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let exe = temp.path().join("launcher.exe");
        std::fs::write(&exe, b"old").unwrap();
        (temp, exe)
    }

    fn read(path: &Path) -> String {
        String::from_utf8(std::fs::read(path).unwrap()).unwrap()
    }

    /// Serves a release `0.2.0` whose executable answers with `asset`.
    async fn release(sha256: &str, asset: Vec<u8>) -> String {
        let manifest = serde_json::json!({ "version": "0.2.0", "assets": { "linux-x64": { "name": ASSET, "sha256": sha256 } } });
        serve_paths(vec![
            ("/latest/download/latest.json", ok(manifest.to_string().as_bytes())),
            ("/download/v0.2.0/screen-launcher-linux-x64", asset),
        ])
        .await
    }

    #[test]
    fn swap_puts_the_new_file_in_place_and_keeps_the_old_aside() {
        let (_temp, exe) = installed();
        let new = sibling(&exe, ".new");
        std::fs::write(&new, b"new").unwrap();

        swap(&exe, &new).unwrap();

        assert_eq!(read(&exe), "new");
        assert_eq!(read(&sibling(&exe, ".old")), "old");
        assert!(!new.exists());
    }

    #[test]
    fn swap_replaces_a_stale_old_file() {
        let (_temp, exe) = installed();
        let new = sibling(&exe, ".new");
        std::fs::write(&new, b"new").unwrap();
        std::fs::write(sibling(&exe, ".old"), b"older").unwrap();

        swap(&exe, &new).unwrap();

        assert_eq!(read(&exe), "new");
        assert_eq!(read(&sibling(&exe, ".old")), "old");
    }

    #[test]
    fn a_failed_swap_puts_the_old_executable_back() {
        let (_temp, exe) = installed();
        let missing = sibling(&exe, ".new");

        assert!(swap(&exe, &missing).is_err());

        assert_eq!(read(&exe), "old");
        assert!(!sibling(&exe, ".old").exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn the_installed_executable_can_be_run() {
        use std::os::unix::fs::PermissionsExt;
        let (_temp, exe) = installed();
        let base = release(&sha256_of(NEW_BUILD), ok(NEW_BUILD)).await;

        run(&http::client(), &base, "0.1.0", Some("linux-x64"), &exe).await.unwrap();

        assert_eq!(std::fs::metadata(&exe).unwrap().permissions().mode() & 0o777, 0o755);
    }

    #[test]
    fn cleanup_removes_what_an_update_left_behind() {
        let (_temp, exe) = installed();
        std::fs::write(sibling(&exe, ".old"), b"older").unwrap();
        std::fs::write(sibling(&exe, ".new"), b"half").unwrap();

        cleanup(&exe);
        cleanup(&exe);

        assert!(!sibling(&exe, ".old").exists());
        assert!(!sibling(&exe, ".new").exists());
        assert_eq!(read(&exe), "old");
    }

    #[test]
    fn the_wrong_hash_really_is_wrong() {
        assert_ne!(NEW_BUILD_SHA256, sha256_of(NEW_BUILD), "the constant is a wrong hash on purpose");
    }

    #[tokio::test]
    async fn run_installs_the_newer_build() {
        let (_temp, exe) = installed();
        let base = release(&sha256_of(NEW_BUILD), ok(NEW_BUILD)).await;

        let outcome = run(&http::client(), &base, "0.1.0", Some("linux-x64"), &exe).await.unwrap();

        assert_eq!(outcome, Outcome::Installed { version: "0.2.0".into() });
        assert_eq!(read(&exe), "new build");
        assert_eq!(read(&sibling(&exe, ".old")), "old");
        assert!(!sibling(&exe, ".new").exists());
    }

    #[tokio::test]
    async fn a_wrong_hash_leaves_the_executable_alone() {
        let (_temp, exe) = installed();
        let base = release(NEW_BUILD_SHA256, ok(NEW_BUILD)).await;

        let result = run(&http::client(), &base, "0.1.0", Some("linux-x64"), &exe).await;

        assert!(matches!(result, Err(UpdateError::HashMismatch { .. })), "{result:?}");
        assert_eq!(read(&exe), "old");
        assert!(!sibling(&exe, ".new").exists());
        assert!(!sibling(&exe, ".old").exists());
    }

    #[tokio::test]
    async fn a_cut_download_leaves_the_executable_alone() {
        let (_temp, exe) = installed();
        let cut = b"HTTP/1.1 200 OK\r\nContent-Length: 5000\r\nConnection: close\r\n\r\nnew".to_vec();
        let base = release(&sha256_of(NEW_BUILD), cut).await;

        let result = run(&http::client(), &base, "0.1.0", Some("linux-x64"), &exe).await;

        assert!(matches!(result, Err(UpdateError::Download(_))), "{result:?}");
        assert_eq!(read(&exe), "old");
        assert!(!sibling(&exe, ".new").exists());
    }

    #[tokio::test]
    async fn a_missing_executable_in_the_release_is_an_error() {
        let (_temp, exe) = installed();
        let base = release(&sha256_of(NEW_BUILD), NOT_FOUND.to_vec()).await;

        let result = run(&http::client(), &base, "0.1.0", Some("linux-x64"), &exe).await;

        assert!(matches!(result, Err(UpdateError::Download(_))), "{result:?}");
        assert_eq!(read(&exe), "old");
    }

    #[tokio::test]
    async fn a_folder_that_cannot_be_written_asks_for_a_manual_download() {
        let temp = tempfile::tempdir().unwrap();
        // A file where the folder should be: nothing can be written "inside" it.
        let blocker = temp.path().join("not-a-folder");
        std::fs::write(&blocker, b"").unwrap();
        let exe = blocker.join("launcher.exe");
        let base = release(&sha256_of(NEW_BUILD), ok(NEW_BUILD)).await;

        let outcome = run(&http::client(), &base, "0.1.0", Some("linux-x64"), &exe).await.unwrap();

        assert_eq!(outcome, Outcome::Manual { version: "0.2.0".into(), page: page_url(&base, "0.2.0") });
    }

    #[tokio::test]
    async fn no_build_for_the_platform_asks_for_a_manual_download() {
        let (_temp, exe) = installed();
        let base = release(&sha256_of(NEW_BUILD), ok(NEW_BUILD)).await;

        let outcome = run(&http::client(), &base, "0.1.0", None, &exe).await.unwrap();

        assert_eq!(outcome, Outcome::Manual { version: "0.2.0".into(), page: page_url(&base, "0.2.0") });
        assert_eq!(read(&exe), "old");
    }

    #[tokio::test]
    async fn run_is_quiet_when_there_is_nothing_newer() {
        let (_temp, exe) = installed();
        let base = release(&sha256_of(NEW_BUILD), ok(NEW_BUILD)).await;

        let outcome = run(&http::client(), &base, "0.2.0", Some("linux-x64"), &exe).await.unwrap();

        assert_eq!(outcome, Outcome::UpToDate);
        assert_eq!(read(&exe), "old");
        assert!(!sibling(&exe, ".old").exists());
    }
}
