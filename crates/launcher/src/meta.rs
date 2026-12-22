//! Which files make up a Minecraft version, with Fabric merged in.

use schema::{
    fabric_launch::FabricLaunch,
    maven::MavenCoordinate,
    version::{GameLibrary, GameLibraryArtifact, GameLibraryDownloads, MinecraftVersion},
    version_manifest::{MOJANG_VERSION_MANIFEST_URL, MinecraftVersionManifest},
};

use crate::{dirs::Dirs, http, http::DownloadError};

const FABRIC_MAVEN: &str = "https://maven.fabricmc.net/";

#[derive(thiserror::Error, Debug)]
pub enum MetaError {
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("a Mojang não conhece a versão {0} do Minecraft")]
    UnknownVersion(String),
    #[error("ainda não existe Fabric para o Minecraft {0}")]
    NoFabric(String),
}

pub async fn version_manifest(client: &reqwest::Client, dirs: &Dirs) -> Result<MinecraftVersionManifest, MetaError> {
    Ok(http::get_json_cached(client, MOJANG_VERSION_MANIFEST_URL, &dirs.meta().join("version_manifest_v2.json")).await?)
}

/// Adds Fabric to a vanilla version: its libraries go on the classpath and
/// its main class replaces Minecraft's.
pub fn merge_fabric(mut base: MinecraftVersion, fabric: &FabricLaunch) -> MinecraftVersion {
    let libraries = &fabric.launcher_meta.libraries;
    for library in libraries.common.iter().chain(libraries.client.iter()) {
        base.libraries.push(maven_library(library.name, &library.url, Some(library.sha1), Some(library.size)));
    }
    // Fabric publishes no hash for these two in this list; the installer
    // checks them against the `.sha1` file that sits next to each jar.
    if let Some(intermediary) = &fabric.intermediary {
        base.libraries.push(maven_library(intermediary.maven, FABRIC_MAVEN, None, None));
    }
    if let Some(loader) = &fabric.loader {
        base.libraries.push(maven_library(loader.maven, FABRIC_MAVEN, None, None));
    }
    base.main_class = fabric.launcher_meta.main_class.client;
    base
}

/// Picks the Fabric loader to use from Fabric's list for one game version:
/// the newest stable one, or the newest of all when none is stable yet.
///
/// The list is taken as raw JSON because Fabric keeps every loader ever
/// released in it, and the old ones are described in an older shape (no
/// hashes, another `mainClass`). Those cannot be used and are skipped.
pub fn pick_fabric(candidates: Vec<serde_json::Value>) -> Option<FabricLaunch> {
    let mut newest = None;
    for candidate in candidates {
        let Ok(candidate) = serde_json::from_value::<FabricLaunch>(candidate) else {
            continue;
        };
        if candidate.loader.as_ref().is_some_and(|loader| loader.stable) {
            return Some(candidate);
        }
        newest.get_or_insert(candidate);
    }
    newest
}

/// `mc_version` as Mojang publishes it.
pub async fn vanilla(client: &reqwest::Client, dirs: &Dirs, mc_version: &str) -> Result<MinecraftVersion, MetaError> {
    let manifest = version_manifest(client, dirs).await?;
    let link = manifest
        .versions
        .iter()
        .find(|version| version.id == mc_version)
        .ok_or_else(|| MetaError::UnknownVersion(mc_version.to_string()))?;

    // The manifest carries the sha1 of the version file, so a copy already
    // on disk is used without touching the network.
    let version_file = dirs.meta().join("versions").join(format!("{mc_version}.json"));
    http::download(client, &link.url, &version_file, Some(&link.sha1)).await?;
    let text = std::fs::read_to_string(&version_file)
        .map_err(|source| DownloadError::Io { path: version_file.clone(), source })?;
    Ok(serde_json::from_str(&text).map_err(|source| DownloadError::Json { url: link.url.to_string(), source })?)
}

/// Vanilla `mc_version` with the newest stable Fabric loader merged in.
pub async fn resolve_version(
    client: &reqwest::Client,
    dirs: &Dirs,
    mc_version: &str,
) -> Result<MinecraftVersion, MetaError> {
    let vanilla = vanilla(client, dirs, mc_version).await?;
    let fabric_url = format!("https://meta.fabricmc.net/v2/versions/loader/{mc_version}");
    let candidates: Vec<serde_json::Value> =
        http::get_json_cached(client, &fabric_url, &dirs.meta().join(format!("fabric-{mc_version}.json"))).await?;
    let fabric = pick_fabric(candidates).ok_or_else(|| MetaError::NoFabric(mc_version.to_string()))?;

    Ok(merge_fabric(vanilla, &fabric))
}

fn maven_library(name: ustr::Ustr, repository: &str, sha1: Option<ustr::Ustr>, size: Option<u32>) -> GameLibrary {
    let path = MavenCoordinate::create(&name).artifact_path();
    GameLibrary {
        downloads: GameLibraryDownloads {
            artifact: Some(GameLibraryArtifact { url: format!("{repository}{path}").into(), path: path.into(), sha1, size }),
            classifiers: None,
        },
        name,
        rules: None,
        natives: None,
        extract: None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn vanilla_fixture() -> MinecraftVersion {
        serde_json::from_str(include_str!("../tests/fixtures/1.21.11.json")).unwrap()
    }

    /// The three newest loaders plus two old entries, as Fabric really lists
    /// them: old loaders have no hashes and a different `mainClass` shape.
    pub fn fabric_fixture() -> Vec<serde_json::Value> {
        serde_json::from_str(include_str!("../tests/fixtures/fabric-1.21.11.json")).unwrap()
    }

    fn loader_version(fabric: &FabricLaunch) -> String {
        fabric.loader.as_ref().unwrap().version.to_string()
    }

    pub fn merged_fixture() -> MinecraftVersion {
        merge_fabric(vanilla_fixture(), &pick_fabric(fabric_fixture()).unwrap())
    }

    #[test]
    fn fabric_merge_sets_main_class_and_appends_libraries() {
        let vanilla = vanilla_fixture();
        let merged = merged_fixture();

        assert_eq!(merged.main_class.as_str(), "net.fabricmc.loader.impl.launch.knot.KnotClient");
        assert_eq!(merged.id, vanilla.id);
        assert!(merged.libraries.len() > vanilla.libraries.len());

        let asm = merged.libraries.iter().find(|l| l.name.starts_with("org.ow2.asm:asm:")).expect("asm");
        let artifact = asm.downloads.artifact.as_ref().unwrap();
        assert!(artifact.url.starts_with("https://maven.fabricmc.net/org/ow2/asm/asm/"), "{}", artifact.url);
        assert!(artifact.url.ends_with(artifact.path.as_str()));
        assert!(artifact.sha1.is_some());
    }

    #[test]
    fn fabric_merge_adds_loader_and_intermediary() {
        let merged = merged_fixture();
        let loader = merged.libraries.iter().find(|l| l.name.starts_with("net.fabricmc:fabric-loader:")).expect("loader");
        assert_eq!(
            loader.downloads.artifact.as_ref().unwrap().url.as_str(),
            format!("https://maven.fabricmc.net/{}", loader.downloads.artifact.as_ref().unwrap().path)
        );
        assert!(merged.libraries.iter().any(|l| l.name.as_str() == "net.fabricmc:intermediary:1.21.11"));
    }

    #[test]
    fn fabric_merge_keeps_vanilla_arguments() {
        let merged = merged_fixture();
        assert_eq!(merged.arguments.unwrap().jvm.len(), vanilla_fixture().arguments.unwrap().jvm.len());
    }

    #[test]
    fn picks_newest_stable_loader() {
        let picked = pick_fabric(fabric_fixture()).unwrap();
        assert!(picked.loader.as_ref().unwrap().stable);
        assert_eq!(loader_version(&picked), fabric_fixture()[0]["loader"]["version"].as_str().unwrap());
    }

    #[test]
    fn picks_unstable_loader_when_nothing_else_exists() {
        let mut candidates = fabric_fixture();
        candidates.truncate(2);
        candidates[0]["loader"]["stable"] = false.into();
        candidates[1]["loader"]["stable"] = false.into();
        let picked = pick_fabric(candidates.clone()).unwrap();
        assert_eq!(loader_version(&picked), candidates[0]["loader"]["version"].as_str().unwrap());
        assert!(pick_fabric(Vec::new()).is_none());
    }

    #[test]
    fn old_loader_entries_in_another_shape_are_skipped_not_fatal() {
        let mut candidates = fabric_fixture();
        // Only the two old entries are marked stable: neither can be used.
        for (index, candidate) in candidates.iter_mut().enumerate() {
            candidate["loader"]["stable"] = (index >= 3).into();
        }
        let picked = pick_fabric(candidates.clone()).unwrap();
        assert_eq!(loader_version(&picked), candidates[0]["loader"]["version"].as_str().unwrap());

        assert!(pick_fabric(candidates.split_off(3)).is_none());
    }
}
