//! A modpack in Modrinth's format, `.mrpack`: a zip with the list of what to
//! download and the folders to put over it.
//!
//! What the list has from Modrinth itself becomes the player's, as if added
//! one by one, on the versions the modpack asks for. Everything else is a
//! file of the player's own.

use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::Deserialize;
use zip::ZipArchive;

use crate::{
    dirs::Dirs,
    install::{Downloads, Fetch, InstallError, Progress, ProgressUpdate, safe_join},
    instances::{self, Instance},
    loader::Loader,
    mods::{self, Kind, LOCK_FILE, Lock, LockEntry},
    share::{self, ICON_FILE, MAX_BYTES, MAX_FILES},
};

pub const EXTENSION: &str = "mrpack";
const INDEX: &str = "modrinth.index.json";
/// Where the format lets a modpack download from.
const SITES: [&str; 4] = ["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];
/// The folders of the zip that go over the instance, the last one on top.
const OVERRIDES: [&str; 2] = ["overrides/", "client-overrides/"];
/// What the launcher itself writes in an instance's folder.
const OURS: [&str; 3] = [instances::FILE, LOCK_FILE, ICON_FILE];

#[derive(thiserror::Error, Debug)]
pub enum MrpackError {
    #[error("Este arquivo não é um modpack do Modrinth.")]
    NotAModpack,
    #[error("Este modpack é de um formato que o Péricles não conhece.")]
    UnknownFormat,
    #[error("Este modpack é do Minecraft {0}, que este launcher não conhece.")]
    UnknownVersion(String),
    #[error("Este modpack precisa de {0}, que o Péricles não tem.")]
    Needs(String),
    #[error("Este modpack baixa arquivos de um site que o Péricles não aceita: {0}.")]
    Site(String),
    #[error("Este modpack quer pôr um arquivo fora da pasta da instância: {0}")]
    UnsafePath(String),
    #[error("O modpack tem coisa demais dentro.")]
    TooBig,
    #[error("Não consegui baixar o modpack: {0}")]
    Download(#[from] InstallError),
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("não consegui mexer no zip: {0}")]
    Zip(#[from] zip::result::ZipError),
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> MrpackError {
    let path = path.to_path_buf();
    move |source| MrpackError::Io { path, source }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    #[serde(default)]
    name: String,
    files: Vec<Listed>,
    dependencies: BTreeMap<String, String>,
}

/// A file to download.
#[derive(Deserialize)]
struct Listed {
    path: String,
    hashes: Hashes,
    env: Option<Env>,
    downloads: Vec<String>,
}

#[derive(Deserialize)]
struct Hashes {
    sha1: String,
    /// The format asks for it. What is downloaded is checked by the other
    /// one, like everything else here.
    #[serde(rename = "sha512")]
    _sha512: String,
}

#[derive(Deserialize)]
struct Env {
    client: String,
}

/// Whether the file is a modpack, whatever its name ends with.
pub fn is_mrpack(path: &Path) -> bool {
    open(path).is_ok_and(|archive| archive.index_for_name(INDEX).is_some())
}

fn open(path: &Path) -> Result<ZipArchive<BufReader<File>>, MrpackError> {
    let file = File::open(path).map_err(io_error(path))?;
    ZipArchive::new(BufReader::new(file)).map_err(|_| MrpackError::NotAModpack)
}

/// One of the sites a modpack may download from.
fn accepted(address: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(address) else { return false };
    // Where a test serves its files.
    if cfg!(test) && url.host_str() == Some("127.0.0.1") {
        return true;
    }
    url.scheme() == "https" && url.port().is_none() && url.host_str().is_some_and(|host| SITES.contains(&host))
}

/// What of the list is a Modrinth project the launcher can keep up to date:
/// its version file, in one of the three folders the launcher looks after.
fn project(path: &str, address: &str) -> Option<LockEntry> {
    let (folder, filename) = path.split_once('/')?;
    let kind = Kind::ALL.into_iter().find(|kind| kind.folder() == folder && kind.owns_name(filename))?;
    let mut parts = address.strip_prefix("https://cdn.modrinth.com/data/")?.split('/');
    let (project, "versions", version, Some(_)) = (parts.next()?, parts.next()?, parts.next()?, parts.next()) else { return None };
    let is_id = |id: &str| !id.is_empty() && id.chars().all(|letter| letter.is_ascii_alphanumeric());
    (is_id(project) && is_id(version)).then(|| LockEntry {
        project_id: project.into(),
        title: filename.strip_suffix(kind.extension()).unwrap_or(filename).into(),
        version_id: version.into(),
        filename: filename.into(),
        url: address.into(),
        kind,
        ..LockEntry::default()
    })
}

/// The Minecraft version, the loader and, for the ones that are kept on a
/// version, which one.
fn needs(dependencies: &BTreeMap<String, String>) -> Result<(String, Loader, Option<String>), MrpackError> {
    let (mut minecraft, mut loader, mut loader_version) = (None, Loader::Vanilla, None);
    for (id, version) in dependencies {
        match id.as_str() {
            "minecraft" => minecraft = Some(version.clone()),
            "fabric-loader" => loader = Loader::Fabric,
            "forge" => (loader, loader_version) = (Loader::Forge, Some(version.clone())),
            "neoforge" => (loader, loader_version) = (Loader::NeoForge, Some(version.clone())),
            other => return Err(MrpackError::Needs(other.to_string())),
        }
    }
    Ok((minecraft.ok_or(MrpackError::NotAModpack)?, loader, loader_version))
}

/// Makes an instance out of the modpack in the file `from`. `known` says
/// which Minecraft versions there are; `changes` is held while the list of
/// instances changes. Whoever made the file is not trusted with more than
/// the instance's own folder.
pub async fn import(
    client: &reqwest::Client,
    dirs: &Dirs,
    from: &Path,
    known: impl Fn(&str) -> bool,
    changes: &Mutex<()>,
    progress: &Progress,
) -> Result<Instance, MrpackError> {
    let mut archive = open(from)?;
    let index: serde_json::Value = share::read_inside(&mut archive, INDEX).ok_or(MrpackError::NotAModpack)?;
    if index["formatVersion"] != 1 || index["game"] != "minecraft" {
        return Err(MrpackError::UnknownFormat);
    }
    let index: Index = serde_json::from_value(index).map_err(|_| MrpackError::NotAModpack)?;
    let (minecraft, loader, loader_version) = needs(&index.dependencies)?;
    if !known(&minecraft) {
        return Err(MrpackError::UnknownVersion(minecraft));
    }

    let name = share::clean_name(&index.name, &minecraft);
    let mut instance = Instance::new(String::new(), name.clone(), minecraft);
    (instance.loader, instance.loader_version) = (loader, loader_version);
    let (mut lock, plain) = sort_out(index.files, &mut instance)?;
    check_overrides(&mut archive)?;
    let ids: Vec<String> = lock.entries.iter().map(|entry| entry.project_id.clone()).collect();
    let titles = mods::project_titles(client, &ids).await;
    for entry in &mut lock.entries {
        if let Some(title) = titles.get(&entry.project_id) {
            entry.title.clone_from(title);
        }
    }

    let folder = {
        let _changes = changes.lock().unwrap();
        instance.id = instances::folder_name(&name, |candidate| dirs.instance(candidate).exists());
        let folder = dirs.instance(&instance.id);
        std::fs::create_dir_all(&folder).map_err(io_error(&folder))?;
        folder
    };
    let placed = match fill(client, &mut archive, &folder, plain, progress).await {
        Ok(()) => {
            let _changes = changes.lock().unwrap();
            instance.name = instances::free_name(&name, &instances::list(dirs));
            // Last the instance: with it the folder is one.
            lock.save(&folder).and_then(|()| instance.save(dirs)).map_err(io_error(&folder))
        },
        Err(error) => Err(error),
    };
    if let Err(error) = placed {
        let _ = std::fs::remove_dir_all(&folder);
        return Err(error);
    }
    Ok(instance)
}

/// What to do with each file of the list: the projects of Modrinth go to the
/// lock and to the instance's lists, and the rest comes back to be downloaded.
fn sort_out(files: Vec<Listed>, instance: &mut Instance) -> Result<(Lock, Vec<Listed>), MrpackError> {
    if files.len() > MAX_FILES {
        return Err(MrpackError::TooBig);
    }
    let mut lock = Lock { mc_version: instance.minecraft.clone(), ..Lock::default() };
    let mut plain = Vec::new();
    for mut file in files {
        if safe_join(Path::new(""), &file.path).is_none() {
            return Err(MrpackError::UnsafePath(file.path));
        }
        if file.env.as_ref().is_some_and(|env| env.client == "unsupported") || is_ours(&file.path) {
            continue;
        }
        let refused = file.downloads.first().and_then(|url| reqwest::Url::parse(url).ok()?.host_str().map(str::to_string)).unwrap_or_default();
        file.downloads.retain(|url| accepted(url));
        if file.downloads.is_empty() {
            return Err(MrpackError::Site(refused));
        }
        // A second file of the same project can't be kept up to date with it.
        let known = |entry: &LockEntry| lock.entries.iter().any(|other| other.project_id == entry.project_id);
        match file.downloads.iter().find_map(|url| project(&file.path, url)).filter(|entry| !known(entry)) {
            Some(entry) => {
                instance.extras_mut(entry.kind).push(entry.project_id.clone());
                lock.entries.push(LockEntry { sha1: file.hashes.sha1, ..entry });
            },
            None => plain.push(file),
        }
    }
    lock.inputs = mods::inputs(instance.extras());
    Ok((lock, plain))
}

fn is_ours(path: &str) -> bool {
    OURS.iter().any(|ours| path.eq_ignore_ascii_case(ours))
}

/// Refuses the modpack before anything is written when one of its files
/// would land outside the instance.
fn check_overrides(archive: &mut ZipArchive<BufReader<File>>) -> Result<(), MrpackError> {
    if archive.len() > MAX_FILES {
        return Err(MrpackError::TooBig);
    }
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let inside = OVERRIDES.iter().find_map(|folder| entry.name().strip_prefix(folder));
        if let Some(path) = inside.filter(|_| entry.is_file())
            && safe_join(Path::new(""), path).is_none()
        {
            return Err(MrpackError::UnsafePath(path.to_string()));
        }
    }
    Ok(())
}

async fn fill(
    client: &reqwest::Client,
    archive: &mut ZipArchive<BufReader<File>>,
    folder: &Path,
    plain: Vec<Listed>,
    progress: &Progress,
) -> Result<(), MrpackError> {
    unpack(archive, folder, progress)?;
    let fetches = plain.into_iter().filter_map(|file| {
        let dest = safe_join(folder, &file.path)?;
        let url = file.downloads.into_iter().next()?;
        // What came in the zip goes over what is downloaded.
        (!dest.exists()).then(|| Fetch { url, dest, sha1: Some(file.hashes.sha1), size: None, executable: false, packed: None, copies: Vec::new() })
    });
    let fetches: Vec<Fetch> = fetches.collect();
    Ok(Downloads::new(client, "Baixando o modpack", progress).run(fetches).await?)
}

fn unpack(archive: &mut ZipArchive<BufReader<File>>, folder: &Path, progress: &Progress) -> Result<(), MrpackError> {
    let total = (archive.len() * OVERRIDES.len()) as u64;
    let (mut done, mut left) = (0, MAX_BYTES);
    for over in OVERRIDES {
        for index in 0..archive.len() {
            progress(ProgressUpdate { label: "Importando o modpack", done, total });
            done += 1;
            let entry = archive.by_index(index)?;
            let name = entry.name().to_string();
            let Some(inside) = name.strip_prefix(over).filter(|inside| entry.is_file() && !is_ours(inside)) else { continue };
            let path = safe_join(folder, inside).ok_or_else(|| MrpackError::UnsafePath(inside.to_string()))?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(io_error(parent))?;
            }
            let mut file = File::create(&path).map_err(io_error(&path))?;
            // Counted as it is written: the size the zip tells may be a lie.
            let copied = io::copy(&mut entry.take(left + 1), &mut file).map_err(io_error(&path))?;
            left = left.checked_sub(copied).ok_or(MrpackError::TooBig)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use serde_json::{Value, json};
    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::*;
    use crate::{
        http::{self, test_server},
        install::no_progress,
    };

    const VOICE: &str = "https://cdn.modrinth.com/data/9eGKb6K1/versions/T42QiQVb/voicechat-fabric-1.21.11-2.6.22.jar";

    fn setup() -> (tempfile::TempDir, Dirs, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let (dirs, file) = (Dirs::at(temp.path().join("launcher")), temp.path().join("pacote.mrpack"));
        (temp, dirs, file)
    }

    /// A file of the list, whose content is its own address's last part.
    fn listed(path: &str, url: &str) -> Value {
        let content = url.rsplit('/').next().unwrap();
        json!({
            "path": path,
            "hashes": { "sha1": http::sha1_bytes(content.as_bytes()), "sha512": "0".repeat(128) },
            "downloads": [url],
            "fileSize": content.len()
        })
    }

    fn with_env(mut file: Value, client: &str) -> Value {
        file["env"] = json!({ "client": client, "server": "required" });
        file
    }

    fn index(files: &[Value]) -> Value {
        json!({
            "formatVersion": 1, "game": "minecraft", "versionId": "3.0", "name": "Pacote",
            "files": files,
            "dependencies": { "minecraft": "1.21.11", "fabric-loader": "0.18.4" }
        })
    }

    fn zip(path: &Path, index: &Value, files: &[(&str, &str)]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        let text = index.to_string();
        for (name, content) in [(INDEX, text.as_str())].iter().chain(files) {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    /// Reaches this machine and nothing else.
    fn local() -> reqwest::Client {
        let elsewhere = reqwest::Proxy::custom(|url| (url.host_str() != Some("127.0.0.1")).then_some("http://127.0.0.1:1"));
        reqwest::Client::builder().proxy(elsewhere).build().unwrap()
    }

    async fn bring(dirs: &Dirs, file: &Path) -> Result<Instance, MrpackError> {
        import(&local(), dirs, file, |version| version == "1.21.11", &Mutex::new(()), &no_progress()).await
    }

    /// What is in the instance's folder, by name, with its content.
    fn content(dirs: &Dirs, instance: &Instance, name: &str) -> Option<String> {
        std::fs::read_to_string(dirs.instance(&instance.id).join(name)).ok()
    }

    fn is_empty(dirs: &Dirs) -> bool {
        std::fs::read_dir(dirs.instances()).map_or(true, |mut folders| folders.next().is_none())
    }

    #[tokio::test]
    async fn a_modrinth_pack_becomes_an_instance() {
        let (_temp, dirs, file) = setup();
        let voice = listed("mods/voicechat-fabric-1.21.11-2.6.22.jar", VOICE);
        zip(&file, &index(&[voice.clone()]), &[("overrides/options.txt", "fov:1")]);
        assert!(is_mrpack(&file));

        let got = bring(&dirs, &file).await.unwrap();

        assert_eq!((got.name.as_str(), got.minecraft.as_str(), got.loader), ("Pacote", "1.21.11", Loader::Fabric));
        assert_eq!(got.loader_version, None, "Fabric is on the version the launcher uses");
        assert_eq!(got.extra_mods, ["9eGKb6K1"]);
        assert_eq!(instances::load(&dirs, &got.id), Some(got.clone()));
        let lock = Lock::load(&dirs.instance(&got.id)).unwrap();
        assert_eq!((lock.mc_version.as_str(), &lock.inputs), ("1.21.11", &mods::inputs(got.extras())));
        let entry = &lock.entries[0];
        assert_eq!((entry.project_id.as_str(), entry.version_id.as_str(), entry.url.as_str()), ("9eGKb6K1", "T42QiQVb", VOICE));
        assert_eq!((entry.filename.as_str(), voice["hashes"]["sha1"].as_str()), ("voicechat-fabric-1.21.11-2.6.22.jar", Some(entry.sha1.as_str())));
        assert_eq!(entry.title, "voicechat-fabric-1.21.11-2.6.22", "nobody said its name: the file's");
        assert_eq!(content(&dirs, &got, "options.txt").as_deref(), Some("fov:1"));
    }

    #[tokio::test]
    async fn each_loader_comes_on_the_version_the_pack_asks_for() {
        for (dependency, version, loader, kept) in [
            ("forge", "61.0.1", Loader::Forge, Some("61.0.1")),
            ("neoforge", "21.11.3-beta", Loader::NeoForge, Some("21.11.3-beta")),
            ("fabric-loader", "0.18.4", Loader::Fabric, None),
        ] {
            let (_temp, dirs, file) = setup();
            let mut index = index(&[]);
            index["dependencies"] = json!({ "minecraft": "1.21.11", dependency: version });
            zip(&file, &index, &[]);
            let got = bring(&dirs, &file).await.unwrap();
            assert_eq!((got.loader, got.loader_version.as_deref()), (loader, kept));
        }
        let (_temp, dirs, file) = setup();
        let mut index = index(&[]);
        index["dependencies"] = json!({ "minecraft": "1.21.11" });
        zip(&file, &index, &[]);
        assert_eq!(bring(&dirs, &file).await.unwrap().loader, Loader::Vanilla);
    }

    #[tokio::test]
    async fn what_is_not_from_modrinth_is_a_file_of_the_players() {
        let (_temp, dirs, file) = setup();
        let base = test_server::serve_paths(vec![("/fora.jar", test_server::ok(b"fora.jar")), ("/regras.json", test_server::ok(b"regras.json"))]).await;
        let files = [
            listed("mods/fora.jar", &format!("{base}/fora.jar")),
            listed("config/a/regras.json", &format!("{base}/regras.json")),
            listed("mods/voz.jar", VOICE),
        ];
        zip(&file, &index(&files), &[]);
        let got = bring(&dirs, &file).await.unwrap();
        assert_eq!(content(&dirs, &got, "mods/fora.jar").as_deref(), Some("fora.jar"));
        assert_eq!(content(&dirs, &got, "config/a/regras.json").as_deref(), Some("regras.json"));
        assert_eq!(got.extra_mods, ["9eGKb6K1"]);
    }

    #[test]
    fn a_project_is_a_version_file_in_a_folder_the_launcher_looks_after() {
        let found = project("mods/voz.jar", VOICE).unwrap();
        assert_eq!((found.project_id.as_str(), found.version_id.as_str(), found.filename.as_str(), found.title.as_str()), ("9eGKb6K1", "T42QiQVb", "voz.jar", "voz"));
        for path in ["config/voz.jar", "mods/a/voz.jar", "mods/voz.zip", "mods/voz.jar.disabled", "voz.jar"] {
            assert_eq!(project(path, VOICE), None, "{path}");
        }
        for url in ["https://github.com/a/versions/b/voz.jar", "https://cdn.modrinth.com/data/a/versions/b", "https://cdn.modrinth.com/data/a/images/b/voz.jar", "https://cdn.modrinth.com/data/../versions/b/voz.jar"] {
            assert_eq!(project("mods/voz.jar", url), None, "{url}");
        }
    }

    #[test]
    fn a_second_file_of_a_project_is_only_a_file() {
        let mut instance = Instance::new(String::new(), "a".into(), "1.21.11".into());
        let files = json!([listed("mods/voz.jar", VOICE), listed("mods/velha.jar", "https://cdn.modrinth.com/data/9eGKb6K1/versions/AAAAAAAA/velha.jar")]);
        let (lock, plain) = sort_out(serde_json::from_value(files).unwrap(), &mut instance).unwrap();
        assert_eq!((lock.entries.len(), instance.extra_mods.len()), (1, 1));
        assert_eq!(plain.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["mods/velha.jar"]);
    }

    #[tokio::test]
    async fn each_kind_goes_to_its_own_list() {
        let (_temp, dirs, file) = setup();
        let from = |project: &str, name: &str| format!("https://cdn.modrinth.com/data/{project}/versions/VVVVVVVV/{name}");
        let files = [
            listed("mods/a.jar", &from("AAAAAAAA", "a.jar")),
            listed("resourcepacks/b.zip", &from("BBBBBBBB", "b.zip")),
            listed("shaderpacks/c.zip", &from("CCCCCCCC", "c.zip")),
        ];
        zip(&file, &index(&files), &[]);
        let got = bring(&dirs, &file).await.unwrap();
        assert_eq!((&got.extra_mods[..], &got.extra_resourcepacks[..], &got.extra_shaders[..]), (&["AAAAAAAA".to_string()][..], &["BBBBBBBB".to_string()][..], &["CCCCCCCC".to_string()][..]));
        assert_eq!(Lock::load(&dirs.instance(&got.id)).unwrap().entries.len(), 3);
    }

    #[tokio::test]
    async fn the_client_folder_goes_over_the_common_one() {
        let (_temp, dirs, file) = setup();
        let files = [("client-overrides/config/a.txt", "client"), ("overrides/config/a.txt", "common"), ("overrides/saves/Casa/level.dat", "x"), ("server-overrides/config/b.txt", "server")];
        zip(&file, &index(&[]), &files);
        let got = bring(&dirs, &file).await.unwrap();
        assert_eq!(content(&dirs, &got, "config/a.txt").as_deref(), Some("client"));
        assert_eq!(content(&dirs, &got, "saves/Casa/level.dat").as_deref(), Some("x"));
        assert_eq!(content(&dirs, &got, "config/b.txt"), None);
    }

    #[tokio::test]
    async fn what_is_only_for_servers_stays_out() {
        let (_temp, dirs, file) = setup();
        let from = |project: &str| format!("https://cdn.modrinth.com/data/{project}/versions/VVVVVVVV/{project}.jar");
        let files = [
            with_env(listed("mods/a.jar", &from("AAAAAAAA")), "unsupported"),
            with_env(listed("mods/b.jar", &from("BBBBBBBB")), "optional"),
            with_env(listed("mods/c.jar", &from("CCCCCCCC")), "required"),
        ];
        zip(&file, &index(&files), &[]);
        let got = bring(&dirs, &file).await.unwrap();
        assert_eq!(got.extra_mods, ["BBBBBBBB", "CCCCCCCC"]);
        assert!(got.disabled.is_empty(), "what is optional comes turned on");
    }

    #[tokio::test]
    async fn a_path_out_of_the_folder_refuses_the_pack() {
        for path in ["../x.jar", "C:/x.jar", "/x.jar", "mods\\..\\x.jar", "mods/../../x.jar", "instance.json.", "pack.lock.json ", "config/NUL", ""] {
            let (temp, dirs, file) = setup();
            zip(&file, &index(&[listed("mods/voz.jar", VOICE), listed(path, VOICE)]), &[("overrides/a.txt", "a")]);
            assert!(matches!(bring(&dirs, &file).await, Err(MrpackError::UnsafePath(_))), "{path:?}");
            assert!(is_empty(&dirs), "{path:?}");

            if !path.is_empty() {
                zip(&file, &index(&[]), &[("overrides/a.txt", "a"), (&format!("overrides/{path}"), "x")]);
                assert!(matches!(bring(&dirs, &file).await, Err(MrpackError::UnsafePath(_))), "overrides/{path:?}");
                assert!(is_empty(&dirs), "overrides/{path:?}");
            }
            assert_eq!(std::fs::read_dir(temp.path()).unwrap().filter(|entry| entry.as_ref().unwrap().path() != file).count(), usize::from(dirs.root.exists()));
        }
    }

    #[tokio::test]
    async fn a_site_that_is_not_on_the_list_is_refused() {
        for (url, host) in [
            ("http://cdn.modrinth.com/data/a/versions/b/x.jar", "cdn.modrinth.com"),
            ("https://github.com.exemplo.com/x.jar", "github.com.exemplo.com"),
            ("https://github.com@exemplo.com/x.jar", "exemplo.com"),
            ("file:///C:/x.jar", ""),
        ] {
            let (_temp, dirs, file) = setup();
            zip(&file, &index(&[listed("mods/x.jar", url)]), &[]);
            assert!(matches!(bring(&dirs, &file).await, Err(MrpackError::Site(site)) if site == host), "{url}");
            assert!(is_empty(&dirs));
        }
        // One address that serves is enough.
        let (_temp, dirs, file) = setup();
        let mut voice = listed("mods/voz.jar", VOICE);
        voice["downloads"] = json!(["https://exemplo.com/voz.jar", VOICE]);
        zip(&file, &index(&[voice]), &[]);
        assert_eq!(bring(&dirs, &file).await.unwrap().extra_mods, ["9eGKb6K1"]);
    }

    #[test]
    fn only_the_sites_of_the_format_are_accepted() {
        for url in ["https://cdn.modrinth.com/a", "https://github.com/a", "https://raw.githubusercontent.com/a", "https://gitlab.com/a"] {
            assert!(accepted(url), "{url}");
        }
        for url in ["http://github.com/a", "https://exemplo.com/a", "https://github.com:8443/a", "nada"] {
            assert!(!accepted(url), "{url}");
        }
    }

    #[tokio::test]
    async fn a_download_that_fails_leaves_nothing_behind() {
        let (_temp, dirs, file) = setup();
        let base = test_server::serve_paths(vec![]).await;
        zip(&file, &index(&[listed("mods/fora.jar", &format!("{base}/fora.jar"))]), &[("overrides/options.txt", "x")]);
        assert!(matches!(bring(&dirs, &file).await, Err(MrpackError::Download(_))));
        assert!(is_empty(&dirs));
    }

    #[tokio::test]
    async fn the_pack_cannot_write_the_launchers_files() {
        let (_temp, dirs, file) = setup();
        let files = [
            ("overrides/instance.json", r#"{"format":1,"name":"Outra","minecraft":"1.21.11","jvm_args":"-Dx"}"#),
            ("overrides/pack.lock.json", r#"{"mc_version":"1.21.11","inputs":[],"entries":[]}"#),
            ("client-overrides/INSTANCE.json", "x"),
            ("overrides/.screen-icon.png", "x"),
            ("overrides/config/instance.json", "do mod"),
        ];
        zip(&file, &index(&[listed("mods/voz.jar", VOICE), listed("pack.lock.json", VOICE)]), &files);
        let got = bring(&dirs, &file).await.unwrap();
        assert_eq!((got.name.as_str(), got.jvm_args.as_str()), ("Pacote", ""));
        assert_eq!(instances::load(&dirs, &got.id), Some(got.clone()));
        assert_eq!(Lock::load(&dirs.instance(&got.id)).unwrap().entries.len(), 1);
        assert_eq!(content(&dirs, &got, ICON_FILE), None);
        assert_eq!(content(&dirs, &got, LOCK_FILE).map(|lock| lock.contains("9eGKb6K1")), Some(true));
        assert_eq!(content(&dirs, &got, "config/instance.json").as_deref(), Some("do mod"));
    }

    #[tokio::test]
    async fn what_the_launcher_does_not_know_is_told_apart() {
        let (_temp, dirs, file) = setup();
        let changed = |key: &str, value: Value| {
            let mut index = index(&[]);
            index[key] = value;
            index
        };
        zip(&file, &changed("dependencies", json!({ "minecraft": "1.21.11", "quilt-loader": "0.29" })), &[]);
        assert!(matches!(bring(&dirs, &file).await, Err(MrpackError::Needs(what)) if what == "quilt-loader"));
        zip(&file, &changed("dependencies", json!({ "minecraft": "9.9" })), &[]);
        assert!(matches!(bring(&dirs, &file).await, Err(MrpackError::UnknownVersion(version)) if version == "9.9"));
        zip(&file, &changed("dependencies", json!({ "fabric-loader": "0.18.4" })), &[]);
        assert!(matches!(bring(&dirs, &file).await, Err(MrpackError::NotAModpack)));
        zip(&file, &changed("formatVersion", json!(2)), &[]);
        assert!(matches!(bring(&dirs, &file).await, Err(MrpackError::UnknownFormat)));
        zip(&file, &changed("game", json!("outro")), &[]);
        assert!(matches!(bring(&dirs, &file).await, Err(MrpackError::UnknownFormat)));
        std::fs::write(&file, "not a zip").unwrap();
        assert!(!is_mrpack(&file));
        assert!(matches!(bring(&dirs, &file).await, Err(MrpackError::NotAModpack)));
        assert!(!dirs.instances().exists());
    }

    /// `MRPACK` is a modpack of the 26.4.1 in this computer.
    #[tokio::test]
    #[ignore = "downloads a real modpack from Modrinth"]
    async fn live_import() {
        let (_temp, dirs, _) = setup();
        let file = PathBuf::from(std::env::var("MRPACK").unwrap());
        let client = http::client();
        let mut got = import(&client, &dirs, &file, |version| version == "26.4.1", &Mutex::new(()), &no_progress()).await.unwrap();
        let folder = dirs.instance(&got.id);
        let brought = Lock::load(&folder).unwrap();
        println!("{} {} {:?}: {} projetos", got.name, got.minecraft, got.loader, brought.entries.len());

        let lock = mods::sync(&client, &folder, got.extras(), &got.minecraft, false, &no_progress()).await.unwrap();
        assert_eq!((lock.entries.len(), lock.conflicts.len()), (brought.entries.len(), 0));
        for entry in &lock.entries {
            println!("  {} | {} | {}", entry.title, entry.filename, entry.kind.folder());
            assert_eq!(http::sha1_file(&folder.join(entry.kind.folder()).join(&entry.filename)).unwrap(), entry.sha1);
        }

        // One more asked for: what came with the modpack stays as it came.
        got.extra_mods.push("9eGKb6K1".into());
        let after = mods::sync(&client, &folder, got.extras(), &got.minecraft, false, &no_progress()).await.unwrap();
        println!("depois: {} projetos, sem versão: {:?}", after.entries.len(), after.skipped);
        for entry in &brought.entries {
            assert!(after.entries.iter().any(|other| other.version_id == entry.version_id), "{} mudou ou sumiu", entry.title);
        }
    }
}
