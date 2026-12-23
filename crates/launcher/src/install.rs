//! Puts a Minecraft version on disk: game jar, libraries, assets and Java.

use std::{
    io,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use futures_util::StreamExt;
use schema::{
    assets_index::AssetsIndex,
    java_runtime_component::{JavaRuntimeComponentFile, JavaRuntimeComponentManifest},
    java_runtimes::{JAVA_RUNTIMES_URL, JavaRuntimes},
    version::MinecraftVersion,
};
use tokio::sync::Semaphore;

use crate::{
    dirs::Dirs,
    http::{self, DownloadError},
    reuse::{self, Others},
    rules::RuleContext,
};

const ASSETS_URL: &str = "https://resources.download.minecraft.net";
/// Connections at once, whatever is being downloaded. More than this gains
/// little and risks being turned away by Mojang's servers.
const PARALLEL_DOWNLOADS: usize = 16;
/// Files being worked on at once in each group, copies and unpacking included.
const PARALLEL_FILES: usize = 32;
/// How long to wait before each new try of a download that failed.
const RETRY_AFTER: [Duration; 3] = [Duration::from_millis(500), Duration::from_secs(2), Duration::from_secs(5)];
const LABEL: &str = "Baixando o jogo";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgressUpdate {
    pub label: &'static str,
    pub done: u64,
    pub total: u64,
}

pub type Progress = Arc<dyn Fn(ProgressUpdate) + Send + Sync>;

pub fn no_progress() -> Progress {
    Arc::new(|_| {})
}

#[derive(Clone, Debug)]
pub struct GameFiles {
    pub java: PathBuf,
    pub classpath: Vec<PathBuf>,
    /// The folder every library is in.
    pub libraries_dir: PathBuf,
    pub assets_root: PathBuf,
    pub asset_index: String,
    pub natives_dir: PathBuf,
}

#[derive(thiserror::Error, Debug)]
pub enum InstallError {
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("a Mojang não oferece o Java '{component}' para este sistema ({platform})")]
    NoJava { component: String, platform: &'static str },
    #[error("o Java configurado não existe: {0}")]
    JavaNotFound(PathBuf),
    #[error("caminho inválido vindo dos metadados: {0}")]
    UnsafePath(String),
}

/// Joins a path that came from downloaded metadata onto `base`, refusing
/// anything that could land outside `base`, or that Windows would open under
/// another name. The same on every system: an instance may go to another one.
pub fn safe_join(base: &Path, relative: &str) -> Option<PathBuf> {
    if relative.is_empty() {
        return None;
    }
    let mut joined = base.to_path_buf();
    for segment in relative.split('/') {
        let plain = !segment.is_empty() && segment != "." && segment != ".." && !segment.contains(['\\', ':']) && !is_renamed_by_windows(segment);
        if !plain || !matches!(Path::new(segment).components().next(), Some(Component::Normal(_))) {
            return None;
        }
        joined.push(segment);
    }
    Some(joined)
}

/// Whether Windows takes this name for another: it drops dots and spaces at
/// the end, and some names are devices, whatever the extension.
fn is_renamed_by_windows(name: &str) -> bool {
    if name.ends_with(['.', ' ']) {
        return true;
    }
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str()) {
        return true;
    }
    let port = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
    port.is_some_and(|number| ["1", "2", "3", "4", "5", "6", "7", "8", "9", "\u{b9}", "\u{b2}", "\u{b3}"].contains(&number))
}

/// Name Mojang uses for this machine in its Java runtime list.
pub fn runtime_platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "windows-x64",
        ("windows", "x86") => "windows-x86",
        ("windows", "aarch64") => "windows-arm64",
        ("macos", "aarch64") => "mac-os-arm64",
        ("macos", _) => "mac-os",
        ("linux", "x86") => "linux-i386",
        _ => "linux",
    }
}

/// Where the `java` executable sits inside a Mojang runtime for `platform`.
pub fn java_binary_in(runtime: &Path, platform: &str) -> PathBuf {
    if platform.starts_with("windows") {
        // javaw is java without a console window.
        runtime.join("bin").join("javaw.exe")
    } else if platform.starts_with("mac-os") {
        runtime.join("jre.bundle").join("Contents").join("Home").join("bin").join("java")
    } else {
        runtime.join("bin").join("java")
    }
}

/// One file to have on disk.
#[derive(Clone, Debug)]
pub(crate) struct Fetch {
    pub url: String,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub executable: bool,
    /// The same file compressed with LZMA, where there is one.
    pub packed: Option<String>,
    /// Where other launchers would have it.
    pub copies: Vec<PathBuf>,
}

/// True when `dest` can be trusted as it is. A file of the expected size is
/// accepted without hashing: every download was hashed when it arrived, and
/// hashing a few thousand assets on each launch would cost seconds.
pub(crate) fn already_present(fetch: &Fetch) -> bool {
    match (fetch.size, std::fs::metadata(&fetch.dest)) {
        (Some(size), Ok(metadata)) => metadata.is_file() && metadata.len() == size,
        _ => false,
    }
}

/// The downloads of one preparation. Its groups of files (the game, the
/// assets, Java) run at the same time, share the limit of connections and
/// are counted together.
pub(crate) struct Downloads<'a> {
    client: &'a reqwest::Client,
    label: &'static str,
    progress: &'a Progress,
    connections: Arc<Semaphore>,
    /// Files done and files missing, of every group so far. Told while
    /// locked, so what is shown never goes back.
    counted: Mutex<(u64, u64)>,
}

impl<'a> Downloads<'a> {
    pub(crate) fn new(client: &'a reqwest::Client, label: &'static str, progress: &'a Progress) -> Self {
        Downloads { client, label, progress, connections: Arc::new(Semaphore::new(PARALLEL_DOWNLOADS)), counted: Mutex::default() }
    }

    fn count(&self, done: u64, missing: u64) {
        let mut counted = self.counted.lock().unwrap();
        counted.0 += done;
        counted.1 += missing;
        (self.progress)(ProgressUpdate { label: self.label, done: counted.0, total: counted.1 });
    }

    pub(crate) async fn run(&self, fetches: Vec<Fetch>) -> Result<(), InstallError> {
        let missing: Vec<Fetch> = fetches.into_iter().filter(|fetch| !already_present(fetch)).collect();
        if missing.is_empty() {
            return Ok(());
        }
        self.count(0, missing.len() as u64);

        // Each download owns what it needs, so the whole thing can move between threads.
        let downloads = missing.into_iter().map(|fetch| {
            let (client, connections) = (self.client.clone(), Arc::clone(&self.connections));
            async move { fetch_one(&client, &connections, fetch).await }
        });
        let mut downloads = futures_util::stream::iter(downloads).buffer_unordered(PARALLEL_FILES);
        while let Some(result) = downloads.next().await {
            result?;
            self.count(1, 0);
        }
        Ok(())
    }
}

/// Copies the file from another launcher or, when none has it, downloads
/// it, asking again when the network has a bad moment.
async fn fetch_one(client: &reqwest::Client, connections: &Semaphore, fetch: Fetch) -> Result<(), InstallError> {
    if !copied(&fetch).await {
        let _connection = connections.acquire().await.expect("nobody closes it");
        let mut waits = RETRY_AFTER.iter();
        while let Err(error) = fetch_remote(client, &fetch).await {
            match waits.next() {
                Some(wait) if error.may_pass() => {
                    log::warn!("vou tentar de novo: {error}");
                    tokio::time::sleep(*wait).await;
                },
                _ => return Err(error.into()),
            }
        }
    }
    if fetch.executable {
        make_executable(&fetch.dest).map_err(|source| InstallError::Io { path: fetch.dest.clone(), source })?;
    }
    Ok(())
}

async fn copied(fetch: &Fetch) -> bool {
    let Some(sha1) = fetch.sha1.clone().filter(|_| !fetch.copies.is_empty()) else {
        return false;
    };
    let (copies, dest) = (fetch.copies.clone(), fetch.dest.clone());
    tokio::task::spawn_blocking(move || reuse::copy_first(&copies, &sha1, &dest)).await.unwrap_or(false)
}

async fn fetch_remote(client: &reqwest::Client, fetch: &Fetch) -> Result<(), DownloadError> {
    let sha1 = match &fetch.sha1 {
        Some(sha1) => Some(sha1.clone()),
        // Maven repositories keep the hash in a file next to the jar.
        None => match http::get_text(client, &format!("{}.sha1", fetch.url)).await {
            Ok(text) => text.split_whitespace().next().map(str::to_string),
            Err(_) if fetch.dest.is_file() => return Ok(()),
            Err(error) => return Err(error),
        },
    };
    if let (Some(packed), Some(sha1)) = (&fetch.packed, &sha1)
        && unpacked(http::get_bytes(client, packed).await?, sha1.clone(), fetch.dest.clone()).await
    {
        return Ok(());
    }
    http::download(client, &fetch.url, &fetch.dest, sha1.as_deref()).await
}

/// Puts the content of an LZMA file in `dest`. False when it is not what
/// `sha1` says: the plain file is then downloaded.
async fn unpacked(packed: Vec<u8>, sha1: String, dest: PathBuf) -> bool {
    let unpack = move || {
        let mut bytes = Vec::new();
        lzma_rs::lzma_decompress(&mut packed.as_slice(), &mut bytes).is_ok()
            && http::sha1_bytes(&bytes).eq_ignore_ascii_case(&sha1)
            && reuse::put(&bytes, &dest).is_ok()
    };
    tokio::task::spawn_blocking(unpack).await.unwrap_or(false)
}

#[cfg(unix)]
fn make_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> io::Result<()> {
    Ok(())
}

fn unsafe_path(relative: &str) -> InstallError {
    InstallError::UnsafePath(relative.to_string())
}

/// Gets whatever is missing for `version`, from other launchers on this
/// machine or from the network, and says where everything is.
pub async fn install_game(
    client: &reqwest::Client,
    dirs: &Dirs,
    version: &MinecraftVersion,
    java_override: Option<&Path>,
    progress: &Progress,
) -> Result<GameFiles, InstallError> {
    let io_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source| InstallError::Io { path, source }
    };

    let others = Others::on_this_machine();
    let downloads = Downloads::new(client, LABEL, progress);

    // Game jar and libraries.
    let client_jar = dirs.versions().join(version.id.as_str()).join(format!("{}.jar", version.id));
    let mut fetches = vec![Fetch {
        url: version.downloads.client.url.to_string(),
        dest: client_jar.clone(),
        sha1: Some(version.downloads.client.sha1.to_string()),
        size: Some(version.downloads.client.size as u64),
        executable: false,
        packed: None,
        copies: others.client(version.id.as_str()),
    }];
    let mut classpath = Vec::new();
    for artifact in RuleContext::default().collect_artifacts(&version.libraries) {
        let dest = safe_join(&dirs.libraries(), &artifact.path).ok_or_else(|| unsafe_path(&artifact.path))?;
        classpath.push(dest.clone());
        fetches.push(Fetch {
            url: artifact.url.to_string(),
            dest,
            sha1: artifact.sha1.map(|sha1| sha1.to_string()),
            size: artifact.size.map(u64::from),
            executable: false,
            packed: None,
            copies: others.library(&artifact.path),
        });
    }
    classpath.push(client_jar);

    let java = async {
        match java_override {
            Some(java) if java.is_file() => Ok(java.to_path_buf()),
            Some(java) => Err(InstallError::JavaNotFound(java.to_path_buf())),
            None => {
                let component = version.java_version.as_ref().map_or("jre-legacy", |java| java.component.as_str());
                install_java(&downloads, dirs, &others, component).await
            },
        }
    };
    let ((), (), java) = tokio::try_join!(downloads.run(fetches), install_assets(&downloads, dirs, &others, version), java)?;

    let natives_dir = dirs.root.join("natives").join(version.id.as_str());
    std::fs::create_dir_all(&natives_dir).map_err(io_error(&natives_dir))?;

    Ok(GameFiles { java, classpath, libraries_dir: dirs.libraries(), assets_root: dirs.assets(), asset_index: version.asset_index.id.to_string(), natives_dir })
}

/// The game's sounds and textures.
async fn install_assets(downloads: &Downloads<'_>, dirs: &Dirs, others: &Others, version: &MinecraftVersion) -> Result<(), InstallError> {
    let assets_root = dirs.assets();
    let index_path = assets_root.join("indexes").join(format!("{}.json", version.asset_index.id));
    http::download(downloads.client, &version.asset_index.url, &index_path, Some(&version.asset_index.sha1)).await?;
    let index_text = std::fs::read_to_string(&index_path).map_err(|source| InstallError::Io { path: index_path.clone(), source })?;
    let index: AssetsIndex = serde_json::from_str(&index_text)
        .map_err(|source| DownloadError::Json { url: version.asset_index.url.to_string(), source })?;

    let mut seen = std::collections::HashSet::new();
    let mut fetches = Vec::new();
    for object in index.objects.values() {
        let hash = object.hash.as_str();
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(unsafe_path(hash));
        }
        if seen.insert(object.hash) {
            fetches.push(Fetch {
                url: format!("{ASSETS_URL}/{}/{hash}", &hash[..2]),
                dest: assets_root.join("objects").join(&hash[..2]).join(hash),
                sha1: Some(hash.to_string()),
                size: Some(object.size as u64),
                executable: false,
                packed: None,
                copies: others.asset(hash),
            });
        }
    }
    downloads.run(fetches).await
}

/// Installs the Java runtime Mojang ships for `component` and returns its
/// `java` executable.
async fn install_java(downloads: &Downloads<'_>, dirs: &Dirs, others: &Others, component: &str) -> Result<PathBuf, InstallError> {
    let client = downloads.client;
    let platform = runtime_platform();
    let no_java = || InstallError::NoJava { component: component.to_string(), platform };

    let runtimes: JavaRuntimes =
        http::get_json_cached(client, JAVA_RUNTIMES_URL, &dirs.meta().join("java-runtimes.json")).await?;
    let link = runtimes
        .platforms
        .get(&ustr::Ustr::from(platform))
        .and_then(|platform| platform.components.get(&ustr::Ustr::from(component)))
        .and_then(|builds| builds.first())
        .map(|build| &build.manifest)
        .ok_or_else(no_java)?;

    let root = dirs.runtimes().join(component);
    let java = java_binary_in(&root, platform);
    // The marker holds the hash of the file list that was fully installed.
    let marker = root.join(".complete");
    if java.is_file() && std::fs::read_to_string(&marker).is_ok_and(|done| done.trim() == link.sha1.as_str()) {
        return Ok(java);
    }

    let manifest_path = dirs.meta().join("java").join(format!("{component}-{platform}.json"));
    http::download(client, &link.url, &manifest_path, Some(&link.sha1)).await?;
    let io_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source| InstallError::Io { path, source }
    };
    let manifest_text = std::fs::read_to_string(&manifest_path).map_err(io_error(&manifest_path))?;
    let manifest: JavaRuntimeComponentManifest = serde_json::from_str(&manifest_text)
        .map_err(|source| DownloadError::Json { url: link.url.to_string(), source })?;

    let mut fetches = Vec::new();
    let mut links = Vec::new();
    for (relative, file) in &manifest.files {
        let relative = relative.to_string_lossy();
        let dest = safe_join(&root, &relative).ok_or_else(|| unsafe_path(&relative))?;
        match file {
            JavaRuntimeComponentFile::Directory => std::fs::create_dir_all(&dest).map_err(io_error(&dest))?,
            JavaRuntimeComponentFile::File { executable, downloads: file } => fetches.push(Fetch {
                url: file.raw.url.to_string(),
                dest,
                sha1: Some(file.raw.sha1.to_string()),
                size: Some(file.raw.size as u64),
                executable: *executable,
                packed: file.lzma.as_ref().map(|packed| packed.url.to_string()),
                copies: others.java(component, platform, &relative),
            }),
            JavaRuntimeComponentFile::Link { target } => links.push((dest, target.clone())),
        }
    }
    downloads.run(fetches).await?;

    for (link_path, target) in links {
        make_link(&link_path, &target).map_err(io_error(&link_path))?;
    }

    std::fs::write(&marker, link.sha1.as_str()).map_err(io_error(&marker))?;
    if !java.is_file() {
        return Err(no_java());
    }
    Ok(java)
}

#[cfg(unix)]
fn make_link(link: &Path, target: &Path) -> io::Result<()> {
    if let Some(parent) = link.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let _ = std::fs::remove_file(link);
    std::os::unix::fs::symlink(target, link)
}

/// Windows runtimes have no links in their file list.
#[cfg(not(unix))]
fn make_link(_link: &Path, _target: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::http::test_server::{ok, serve};

    #[test]
    fn runtime_platform_is_known() {
        let known = ["windows-x64", "windows-x86", "windows-arm64", "linux", "linux-i386", "mac-os", "mac-os-arm64"];
        assert!(known.contains(&runtime_platform()), "{}", runtime_platform());
    }

    #[test]
    fn java_binary_path_per_os() {
        let root = Path::new("rt");
        assert_eq!(java_binary_in(root, "windows-x64"), root.join("bin").join("javaw.exe"));
        assert_eq!(java_binary_in(root, "linux"), root.join("bin").join("java"));
        assert_eq!(
            java_binary_in(root, "mac-os-arm64"),
            root.join("jre.bundle").join("Contents").join("Home").join("bin").join("java")
        );
    }

    #[test]
    fn safe_join_accepts_normal_paths() {
        let base = Path::new("base");
                assert_eq!(safe_join(base, "org/ow2/asm/asm.jar"), Some(base.join("org").join("ow2").join("asm").join("asm.jar")));
        for good in [".fabric/x", "a..b", "console.txt", "com10", "config/auxiliar.toml", "nulo", "Meu mundo/level.dat"] {
            assert!(safe_join(base, good).is_some(), "{good:?}");
        }
    }

    #[test]
    fn safe_join_refuses_escapes() {
        let base = Path::new("base");
        for bad in ["../evil.jar", "a/../../evil.jar", "/etc/passwd", "C:\\Windows\\evil.dll", "\\\\server\\share\\x", ""] {
            assert_eq!(safe_join(base, bad), None, "{bad:?}");
        }
    }

    #[test]
    fn safe_join_refuses_names_windows_reads_as_others() {
        let base = Path::new("base");
        // The end is dropped, so these would be `instance.json` and `mods`.
        for bad in ["instance.json.", "instance.json ", "instance.json. .", "mods./x.jar", "mods /x.jar"] {
            assert_eq!(safe_join(base, bad), None, "{bad:?}");
        }
        for bad in ["NUL", "nul", "config/aux.txt", "CON .txt", "com1/x", "LPT9.tar.gz", "COM\u{b9}", "conin$"] {
            assert_eq!(safe_join(base, bad), None, "{bad:?}");
        }
    }

    fn fetch(url: &str, dest: PathBuf, size: Option<u64>) -> Fetch {
        Fetch { url: url.to_string(), dest, sha1: Some("aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d".into()), size, executable: false, packed: None, copies: Vec::new() }
    }

    #[tokio::test]
    async fn existing_file_with_right_size_is_not_fetched() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("hello.txt");
        std::fs::write(&dest, b"hello").unwrap();
        let (url, hits) = serve(ok(b"hello")).await;

        Downloads::new(&http::client(), "teste", &no_progress()).run(vec![fetch(&url, dest, Some(5))]).await.unwrap();

        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_file_another_launcher_has_is_not_downloaded() {
        let temp = tempfile::tempdir().unwrap();
        let theirs = temp.path().join("theirs");
        std::fs::write(&theirs, b"hello").unwrap();
        let dest = temp.path().join("ours").join("hello.txt");
        let (url, hits) = serve(ok(b"hello")).await;

        let fetch = Fetch { copies: vec![temp.path().join("missing"), theirs], ..fetch(&url, dest.clone(), Some(5)) };
        Downloads::new(&http::client(), "teste", &no_progress()).run(vec![fetch]).await.unwrap();

        assert_eq!(hits.load(Ordering::SeqCst), 0);
        assert_eq!(std::fs::read(&dest).unwrap(), b"hello");
    }

    #[tokio::test]
    async fn a_packed_file_is_unpacked_and_a_bad_one_gives_way_to_the_plain_one() {
        let mut packed = Vec::new();
        lzma_rs::lzma_compress(&mut b"hello".as_slice(), &mut packed).unwrap();
        for (body, plain) in [(packed.as_slice(), 0), (b"not lzma".as_slice(), 1)] {
            let temp = tempfile::tempdir().unwrap();
            let dest = temp.path().join("hello.txt");
            let (packed_url, _) = serve(ok(body)).await;
            let (url, hits) = serve(ok(b"hello")).await;

            let fetch = Fetch { packed: Some(packed_url), ..fetch(&url, dest.clone(), Some(5)) };
            Downloads::new(&http::client(), "teste", &no_progress()).run(vec![fetch]).await.unwrap();

            assert_eq!(hits.load(Ordering::SeqCst), plain);
            assert_eq!(std::fs::read(&dest).unwrap(), b"hello");
        }
    }

    #[tokio::test]
    async fn a_server_in_trouble_is_asked_again_and_a_missing_file_is_not() {
        let temp = tempfile::tempdir().unwrap();
        for (answer, asked) in [(&b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"[..], 2), (http::test_server::NOT_FOUND, 1)] {
            let (url, hits) = serve(answer.to_vec()).await;
            let (client, progress) = (http::client(), no_progress());
            let downloads = Downloads::new(&client, "teste", &progress);
            let run = downloads.run(vec![fetch(&url, temp.path().join("x"), Some(5))]);
            // Long enough for the second try, not for all of them.
            let _ = tokio::time::timeout(Duration::from_millis(1500), run).await;
            assert_eq!(hits.load(Ordering::SeqCst), asked);
        }
    }

    #[tokio::test]
    async fn file_with_wrong_size_is_fetched_again() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("hello.txt");
        std::fs::write(&dest, b"hel").unwrap();
        let (url, hits) = serve(ok(b"hello")).await;

        Downloads::new(&http::client(), "teste", &no_progress()).run(vec![fetch(&url, dest.clone(), Some(5))]).await.unwrap();

        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(std::fs::read(&dest).unwrap(), b"hello");
    }

    #[tokio::test]
    async fn progress_counts_only_what_was_missing() {
        let temp = tempfile::tempdir().unwrap();
        let present = temp.path().join("present.txt");
        std::fs::write(&present, b"hello").unwrap();
        let (url, _) = serve(ok(b"hello")).await;
        let updates = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = Arc::clone(&updates);
        let progress: Progress = Arc::new(move |update| sink.lock().unwrap().push(update));

        let fetches = vec![fetch(&url, present, Some(5)), fetch(&url, temp.path().join("missing.txt"), Some(5))];
        Downloads::new(&http::client(), "teste", &progress).run(fetches).await.unwrap();

        assert_eq!(
            *updates.lock().unwrap(),
            [ProgressUpdate { label: "teste", done: 0, total: 1 }, ProgressUpdate { label: "teste", done: 1, total: 1 }]
        );
    }

    #[tokio::test]
    async fn jar_without_published_hash_uses_the_sha1_file() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("loader.jar");
        // The test server answers every path with the same body, so the
        // ".sha1" request gets "hello" too: a hash that cannot match.
        let (url, _) = serve(ok(b"hello")).await;
        let mut fetch = fetch(&url, dest.clone(), None);
        fetch.sha1 = None;

        let result = Downloads::new(&http::client(), "teste", &no_progress()).run(vec![fetch]).await;

        assert!(matches!(result, Err(InstallError::Download(DownloadError::HashMismatch { .. }))), "{result:?}");
        assert!(!dest.exists());
    }
}
