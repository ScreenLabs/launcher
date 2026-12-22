//! The mod loader of an instance. Fabric is a list of libraries and lives in
//! [`crate::meta`]; Forge and NeoForge have to patch the game, which their
//! own installer does, run once for each version of theirs.

use std::{
    io,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use schema::version::{MinecraftVersion, PartialMinecraftVersion};
use serde::{Deserialize, Serialize};

use crate::{
    config::read_json,
    dirs::Dirs,
    http::{self, DownloadError},
    install::{self, GameFiles, InstallError, Progress, ProgressUpdate, safe_join},
    meta::{self, MetaError},
};

const NEOFORGE_VERSIONS: &str = "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
const FORGE_VERSIONS: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";

/// The installers read this file of Mojang's launcher and give up without it.
const PROFILES: &str = "launcher_profiles.json";
/// Left in the version's folder when its installer went to the end.
const COMPLETE: &str = ".complete";
/// An installer that takes longer than this is stuck.
const PATIENCE: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    #[default]
    Fabric,
    Forge,
    NeoForge,
    /// The game alone: no mods.
    Vanilla,
}

impl Loader {
    pub const ALL: [Loader; 4] = [Loader::Fabric, Loader::Forge, Loader::NeoForge, Loader::Vanilla];

    pub fn name(self) -> &'static str {
        match self {
            Loader::Fabric => "Fabric",
            Loader::Forge => "Forge",
            Loader::NeoForge => "NeoForge",
            Loader::Vanilla => "Vanilla",
        }
    }

    pub fn has_mods(self) -> bool {
        self != Loader::Vanilla
    }

    /// Iris, which draws the shaders, is made for this one.
    pub fn has_iris(self) -> bool {
        matches!(self, Loader::Fabric | Loader::NeoForge)
    }

    pub fn is_fabric(&self) -> bool {
        *self == Loader::Fabric
    }

    /// What Modrinth calls it.
    pub(crate) fn slug(self) -> &'static str {
        match self {
            Loader::Fabric => "fabric",
            Loader::Forge => "forge",
            Loader::NeoForge => "neoforge",
            Loader::Vanilla => "minecraft",
        }
    }

    /// Its number on CurseForge.
    pub(crate) fn curseforge(self) -> Option<&'static str> {
        match self {
            Loader::Fabric => Some("4"),
            Loader::Forge => Some("1"),
            Loader::NeoForge => Some("6"),
            Loader::Vanilla => None,
        }
    }

    fn installing(self) -> &'static str {
        match self {
            Loader::Forge => "Instalando o Forge",
            _ => "Instalando o NeoForge",
        }
    }
}

#[derive(thiserror::Error, Debug)]
pub enum LoaderError {
    #[error(transparent)]
    Meta(#[from] MetaError),
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("ainda não existe {0} para o Minecraft {1}")]
    Unavailable(&'static str, String),
    #[error("o instalador do {0} falhou: {1}")]
    Installer(&'static str, String),
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> LoaderError {
    let path = path.to_path_buf();
    move |source| LoaderError::Io { path, source }
}

/// The game with its loader, on disk.
pub struct Ready {
    pub version: MinecraftVersion,
    pub files: GameFiles,
    /// The version of Forge or NeoForge in it.
    pub loader_version: Option<String>,
}

/// Gets the game and the loader. `kept` is the version of the loader this
/// instance already uses: without one, the newest.
pub async fn prepare(
    client: &reqwest::Client,
    dirs: &Dirs,
    minecraft: &str,
    loader: Loader,
    kept: Option<&str>,
    java: Option<&Path>,
    progress: &Progress,
) -> Result<Ready, LoaderError> {
    let (base, loader_version) = match loader {
        Loader::Fabric => (meta::resolve_version(client, dirs, minecraft).await?, None),
        Loader::Vanilla => (meta::vanilla(client, dirs, minecraft).await?, None),
        Loader::Forge | Loader::NeoForge => {
            let vanilla = meta::vanilla(client, dirs, minecraft).await?;
            let version = match kept.filter(|kept| is_version(kept)) {
                Some(kept) => kept.to_string(),
                None => newest(client, dirs, loader, minecraft).await?,
            };
            (vanilla, Some(version))
        },
    };
    let Some(loader_version) = loader_version else {
        let files = install::install_game(client, dirs, &base, java, progress).await?;
        return Ok(Ready { version: base, files, loader_version: None });
    };

    let build = Build::of(loader, minecraft, &loader_version);
    let patch = match build.installed(dirs) {
        Some(patch) => patch,
        None => {
            // The installer needs Java and patches the game's own jar.
            let files = install::install_game(client, dirs, &base, java, progress).await?;
            progress(ProgressUpdate { label: loader.installing(), done: 0, total: 0 });
            build.install(client, dirs, &files.java).await?;
            build.installed(dirs).ok_or_else(|| LoaderError::Installer(loader.name(), "faltou arquivo no fim".into()))?
        },
    };
    // The game's jar keeps its own name, which is the one these loaders are
    // told to leave out of the libraries.
    let version = PartialMinecraftVersion { id: None, ..patch }.apply_to(&base);
    let files = install::install_game(client, dirs, &version, java, progress).await?;
    Ok(Ready { version, files, loader_version: Some(loader_version) })
}

/// Fit to be part of an address and of a file name.
fn is_version(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_digit())
        && text.len() <= 64
        && !text.contains("..")
        && text.chars().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '.' | '-' | '+'))
}

/// One version of Forge or NeoForge.
struct Build {
    loader: Loader,
    /// What its installer calls the version it makes.
    id: String,
    installer: String,
}

impl Build {
    fn of(loader: Loader, minecraft: &str, version: &str) -> Build {
        let (id, installer) = match loader {
            Loader::Forge => (
                format!("{minecraft}-forge-{version}"),
                format!("{FORGE_MAVEN}/{minecraft}-{version}/forge-{minecraft}-{version}-installer.jar"),
            ),
            _ => (format!("neoforge-{version}"), format!("{NEOFORGE_MAVEN}/{version}/neoforge-{version}-installer.jar")),
        };
        Build { loader, id, installer }
    }

    fn folder(&self, dirs: &Dirs) -> PathBuf {
        dirs.versions().join(&self.id)
    }

    /// What the installer left, when it is all there.
    fn installed(&self, dirs: &Dirs) -> Option<PartialMinecraftVersion> {
        let folder = self.folder(dirs);
        if !folder.join(COMPLETE).is_file() {
            return None;
        }
        let patch: PartialMinecraftVersion = read_json(&folder.join(format!("{}.json", self.id)))?;
        // A library without an address was made by the installer: nobody
        // else can bring it back.
        let made = patch.libraries.iter().flatten().filter_map(|library| library.downloads.artifact.as_ref()).filter(|artifact| artifact.url.is_empty());
        let there = |path: &str, size: Option<u32>| {
            let file = safe_join(&dirs.libraries(), path).and_then(|path| std::fs::metadata(path).ok());
            file.is_some_and(|file| file.is_file() && size.is_none_or(|size| u64::from(size) == file.len()))
        };
        made.into_iter().all(|artifact| there(&artifact.path, artifact.size)).then_some(patch)
    }

    async fn install(&self, client: &reqwest::Client, dirs: &Dirs, java: &Path) -> Result<(), LoaderError> {
        let work = dirs.meta().join("loaders").join(&self.id);
        std::fs::create_dir_all(&work).map_err(io_error(&work))?;
        let installer = work.join("installer.jar");
        let sha1 = http::get_text(client, &format!("{}.sha1", self.installer)).await?;
        let sha1 = sha1.split_whitespace().next().unwrap_or_default();
        http::download(client, &self.installer, &installer, Some(sha1)).await?;

        let complete = self.folder(dirs).join(COMPLETE);
        let _ = std::fs::remove_file(&complete);
        let _profiles = Profiles::lend(&dirs.root)?;
        self.run(java, &installer, &work, &dirs.root).await?;
        std::fs::write(&complete, "").map_err(io_error(&complete))?;
        let _ = std::fs::remove_dir_all(&work);
        Ok(())
    }

    async fn run(&self, java: &Path, installer: &Path, work: &Path, root: &Path) -> Result<(), LoaderError> {
        let failed = |why: String| LoaderError::Installer(self.loader.name(), why);
        // It runs in a folder of its own: relative paths would not follow.
        let root = std::path::absolute(root).map_err(io_error(root))?;
        let installer = std::path::absolute(installer).map_err(io_error(installer))?;
        let mut command = tokio::process::Command::new(java);
        command.arg("-Djava.awt.headless=true").arg("-jar").arg(installer).arg("--installClient").arg(root);
        command.current_dir(work).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        crate::launch::without_window(&mut command);

        let ended = tokio::time::timeout(PATIENCE, command.output()).await.map_err(|_| failed("demorou demais".into()))?;
        let output = ended.map_err(io_error(java))?;
        if output.status.success() {
            return Ok(());
        }
        let said = [output.stdout, output.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).concat();
        log::warn!("o instalador {} falhou ({}):\n{said}", self.installer, output.status);
        let last = said.lines().rev().map(str::trim).find(|line| !line.is_empty()).unwrap_or("sem explicação");
        Err(failed(last.chars().take(200).collect()))
    }
}

/// The file of Mojang's launcher, there only while an installer runs.
struct Profiles(Option<PathBuf>);

impl Profiles {
    fn lend(root: &Path) -> Result<Profiles, LoaderError> {
        let path = root.join(PROFILES);
        if path.exists() {
            return Ok(Profiles(None));
        }
        std::fs::write(&path, r#"{"profiles":{}}"#).map_err(io_error(&path))?;
        Ok(Profiles(Some(path)))
    }
}

impl Drop for Profiles {
    fn drop(&mut self) {
        if let Some(path) = &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[derive(Deserialize)]
struct NeoForgeVersions {
    versions: Vec<String>,
}

#[derive(Deserialize)]
struct ForgeVersions {
    promos: std::collections::HashMap<String, String>,
}

/// The version of the loader a new instance gets.
async fn newest(client: &reqwest::Client, dirs: &Dirs, loader: Loader, minecraft: &str) -> Result<String, LoaderError> {
    let found = if loader == Loader::Forge {
        let list: ForgeVersions = http::get_json_cached(client, FORGE_VERSIONS, &dirs.meta().join("forge.json")).await?;
        newest_forge(&list, minecraft)
    } else {
        let list: NeoForgeVersions = http::get_json_cached(client, NEOFORGE_VERSIONS, &dirs.meta().join("neoforge.json")).await?;
        newest_neoforge(&list, minecraft)
    };
    found.filter(|version| is_version(version)).ok_or_else(|| LoaderError::Unavailable(loader.name(), minecraft.to_string()))
}

fn newest_forge(list: &ForgeVersions, minecraft: &str) -> Option<String> {
    ["recommended", "latest"].iter().find_map(|which| list.promos.get(&format!("{minecraft}-{which}"))).cloned()
}

/// NeoForge starts its versions with Minecraft's, without the "1." of the
/// old ones: 21.1.x is for 1.21.1, 26.4.0.x for 26.4. The newest that is
/// not a beta, or the newest beta.
fn newest_neoforge(list: &NeoForgeVersions, minecraft: &str) -> Option<String> {
    let numbers: Vec<u32> = minecraft.split('.').map(|part| part.parse().ok()).collect::<Option<_>>()?;
    let prefix = match numbers[..] {
        [1, minor] => format!("{minor}.0."),
        [1, minor, patch] => format!("{minor}.{patch}."),
        [year, drop] => format!("{year}.{drop}.0."),
        [year, drop, patch] => format!("{year}.{drop}.{patch}."),
        _ => return None,
    };
    let build = |version: &str| {
        let rest = version.strip_prefix(&prefix)?;
        let (number, beta) = match rest.strip_suffix("-beta") {
            Some(number) => (number, true),
            None => (rest, false),
        };
        Some((!beta, number.parse::<u32>().ok()?))
    };
    list.versions.iter().filter_map(|version| Some((build(version)?, version))).max().map(|(_, version)| version.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_versions_follow_the_minecraft_one() {
        let versions = ["20.2.86", "20.2.9-beta", "21.0.1-beta", "21.1.9", "21.1.10", "21.1.200-beta", "21.11.3", "26.1.0.0-alpha.1+snapshot-1", "26.4.0.9-beta", "26.4.0.34-beta", "26.4.1.5-beta"];
        let list = NeoForgeVersions { versions: versions.map(String::from).to_vec() };
        for (minecraft, expected) in [
            ("1.20.2", Some("20.2.86")),
            ("1.21", Some("21.0.1-beta")),
            ("1.21.1", Some("21.1.10")),
            ("1.21.11", Some("21.11.3")),
            ("26.4", Some("26.4.0.34-beta")),
            ("26.4.1", Some("26.4.1.5-beta")),
            ("26.1", None),
            ("1.19", None),
            ("25w10a", None),
        ] {
            assert_eq!(newest_neoforge(&list, minecraft).as_deref(), expected, "{minecraft}");
        }
    }

    #[test]
    fn forge_prefers_the_recommended_one() {
        let promos = [("1.20.1-recommended", "47.4.1"), ("1.20.1-latest", "47.4.9"), ("26.4-latest", "67.0.8")];
        let list = ForgeVersions { promos: promos.map(|(a, b)| (a.to_string(), b.to_string())).into() };
        assert_eq!(newest_forge(&list, "1.20.1").as_deref(), Some("47.4.1"));
        assert_eq!(newest_forge(&list, "26.4").as_deref(), Some("67.0.8"));
        assert_eq!(newest_forge(&list, "26.5"), None);
    }

    #[test]
    fn only_a_plain_version_becomes_an_address() {
        assert!(is_version("26.4.0.34-beta") && is_version("26.1.0.0-alpha.1+snapshot-1"));
        for bad in ["", "../1", "1/2", "1..2", "1\\2", "a1", "1?x"] {
            assert!(!is_version(bad), "{bad}");
        }
    }

    #[test]
    fn an_install_counts_only_while_whole() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().to_path_buf());
        let build = Build::of(Loader::Forge, "26.4", "67.0.8");
        let folder = dirs.versions().join("26.4-forge-67.0.8");
        std::fs::create_dir_all(&folder).unwrap();
        let json = r#"{"id":"26.4-forge-67.0.8","libraries":[
            {"name":"a:b:1:client","downloads":{"artifact":{"path":"a/b/1/b-1-client.jar","url":"","size":4}}},
            {"name":"a:c:1","downloads":{"artifact":{"path":"a/c/1/c-1.jar","url":"https://x/c.jar","size":4}}}]}"#;
        std::fs::write(folder.join("26.4-forge-67.0.8.json"), json).unwrap();
        assert!(build.installed(&dirs).is_none(), "it did not go to the end");
        std::fs::write(folder.join(COMPLETE), "").unwrap();
        assert!(build.installed(&dirs).is_none(), "what it made is gone");
        let made = dirs.libraries().join("a/b/1/b-1-client.jar");
        std::fs::create_dir_all(made.parent().unwrap()).unwrap();
        std::fs::write(made, "1234").unwrap();
        assert!(build.installed(&dirs).is_some());
    }

    #[test]
    fn the_profiles_file_is_only_lent() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(PROFILES);
        let lent = Profiles::lend(temp.path()).unwrap();
        assert!(path.is_file());
        drop(lent);
        assert!(!path.exists());
        std::fs::write(&path, "theirs").unwrap();
        drop(Profiles::lend(temp.path()).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "theirs");
    }
}
