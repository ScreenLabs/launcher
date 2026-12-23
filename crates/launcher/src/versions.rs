//! The Minecraft versions an instance can be made for: the releases and the
//! snapshots Fabric supports, from [`FLOOR`] on.

use std::path::PathBuf;

use schema::version_manifest::{MOJANG_VERSION_MANIFEST_URL, MinecraftVersionManifest, MinecraftVersionType};
use serde::Deserialize;

use crate::{config::read_json, dirs::Dirs, http};

/// The oldest release offered. The ones before it need native libraries
/// taken out of their jars, which this launcher does not do.
pub const FLOOR: &str = "1.19";

/// A Minecraft version an instance can be made for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub minecraft: String,
    /// Not a release: a snapshot, a pre-release or a release candidate. The
    /// window only shows these when asked to.
    pub snapshot: bool,
}

/// One game version in Fabric's list.
#[derive(Deserialize, Clone, Debug)]
pub struct FabricGame {
    pub version: String,
    pub stable: bool,
}

/// Where the two lists are asked for.
pub struct Sources {
    pub manifest: String,
    pub fabric: String,
}

impl Sources {
    pub fn official() -> Sources {
        Sources { manifest: MOJANG_VERSION_MANIFEST_URL.into(), fabric: "https://meta.fabricmc.net/v2/versions/game".into() }
    }
}

fn manifest_file(dirs: &Dirs) -> PathBuf {
    dirs.meta().join("version_manifest_v2.json")
}

fn fabric_file(dirs: &Dirs) -> PathBuf {
    dirs.meta().join("fabric-game.json")
}

/// Newest first: every version not older than [`FLOOR`], of the releases
/// Fabric calls stable and the snapshots it knows (it calls none of those
/// stable).
pub fn offered(manifest: &MinecraftVersionManifest, fabric: &[FabricGame]) -> Vec<Offered> {
    let Some(floor) = manifest.versions.iter().find(|version| version.id == FLOOR).map(|version| version.release_time) else {
        return Vec::new();
    };
    manifest
        .versions
        .iter()
        .filter(|version| version.release_time >= floor)
        .filter_map(|version| {
            let snapshot = match version.r#type {
                MinecraftVersionType::Release => false,
                MinecraftVersionType::Snapshot => true,
                _ => return None,
            };
            let supported = fabric.iter().any(|game| (game.stable || snapshot) && game.version == version.id.as_str());
            supported.then(|| Offered { minecraft: version.id.to_string(), snapshot })
        })
        .collect()
}

/// Asks Mojang and Fabric, keeping both answers in `meta/`. Without network
/// what was kept is used, and with nothing kept there is nothing to offer.
pub async fn fetch(client: &reqwest::Client, dirs: &Dirs, sources: &Sources) -> Vec<Offered> {
    let manifest = http::get_json_cached::<MinecraftVersionManifest>(client, &sources.manifest, &manifest_file(dirs)).await;
    let fabric = http::get_json_cached::<Vec<FabricGame>>(client, &sources.fabric, &fabric_file(dirs)).await;
    match (manifest, fabric) {
        (Ok(manifest), Ok(fabric)) => offered(&manifest, &fabric),
        (Err(error), _) | (_, Err(error)) => {
            log::warn!("sem a lista de versões do Minecraft: {error}");
            Vec::new()
        },
    }
}

/// What can be offered without asking anyone: from what [`fetch`] kept.
pub fn kept(dirs: &Dirs) -> Vec<Offered> {
    let manifest = read_json::<MinecraftVersionManifest>(&manifest_file(dirs));
    let fabric = read_json::<Vec<FabricGame>>(&fabric_file(dirs));
    match (manifest, fabric) {
        (Some(manifest), Some(fabric)) => offered(&manifest, &fabric),
        _ => Vec::new(),
    }
}

/// Lists for tests, here and in the other modules.
#[cfg(test)]
pub(crate) mod lists {
    use super::*;

    /// A manifest with those versions, newest first, each a day older than
    /// the one before it.
    pub fn manifest_json(versions: &[(&str, &str)]) -> String {
        let listed: Vec<serde_json::Value> = versions
            .iter()
            .enumerate()
            .map(|(index, (id, kind))| {
                let day = format!("2026-06-{:02}T12:00:00+00:00", 28 - index);
                serde_json::json!({
                    "id": id, "type": kind, "url": format!("https://example.invalid/{id}.json"),
                    "time": day, "releaseTime": day, "sha1": "0".repeat(40), "complianceLevel": 1
                })
            })
            .collect();
        serde_json::json!({ "latest": { "release": "26.4.1", "snapshot": "25w10a" }, "versions": listed }).to_string()
    }

    pub fn fabric_json(versions: &[(&str, bool)]) -> String {
        let listed: Vec<serde_json::Value> =
            versions.iter().map(|(version, stable)| serde_json::json!({ "version": version, "stable": stable })).collect();
        serde_json::Value::from(listed).to_string()
    }

    /// A launcher that already asked for the lists: these releases, down to [`FLOOR`].
    pub fn keep(dirs: &Dirs, releases: &[&str]) {
        let releases: Vec<&str> = releases.iter().copied().chain([FLOOR]).collect();
        let manifest: Vec<(&str, &str)> = releases.iter().map(|version| (*version, "release")).collect();
        let fabric: Vec<(&str, bool)> = releases.iter().map(|version| (*version, true)).collect();
        std::fs::create_dir_all(dirs.meta()).unwrap();
        std::fs::write(manifest_file(dirs), manifest_json(&manifest)).unwrap();
        std::fs::write(fabric_file(dirs), fabric_json(&fabric)).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::{lists::{fabric_json, manifest_json}, *};
    use crate::http::{self, test_server};

    const MANIFEST: [(&str, &str); 11] = [
        ("26.4.1", "release"),
        ("26.4", "release"),
        ("25w10a", "snapshot"),
        ("25w09a", "snapshot"),
        ("1.21.11", "release"),
        ("1.21.1", "release"),
        ("1.20.1", "release"),
        ("1.19", "release"),
        ("1.18.2", "release"),
        ("22w03a", "snapshot"),
        ("b1.7.3", "old_beta"),
    ];
    /// 26.4 and 25w09a are missing and 1.20.1 is not stable; 1.18.2 is.
    const FABRIC: [(&str, bool); 8] =
        [("26.4.1", true), ("25w10a", false), ("22w03a", false), ("1.21.11", true), ("1.21.1", true), ("1.20.1", false), ("1.19", true), ("1.18.2", true)];

    fn names(offered: &[Offered]) -> Vec<&str> {
        offered.iter().map(|version| version.minecraft.as_str()).collect()
    }

    /// What of the fixtures is offered, newest first.
    const EXPECTED: [&str; 5] = ["26.4.1", "25w10a", "1.21.11", "1.21.1", "1.19"];

    fn parsed() -> (MinecraftVersionManifest, Vec<FabricGame>) {
        (serde_json::from_str(&manifest_json(&MANIFEST)).unwrap(), serde_json::from_str(&fabric_json(&FABRIC)).unwrap())
    }

    #[test]
    fn offers_what_fabric_supports_from_the_floor_on_and_tells_the_snapshots() {
        let (manifest, fabric) = parsed();
        let offered = offered(&manifest, &fabric);
        assert_eq!(names(&offered), EXPECTED);
        let snapshots: Vec<&str> = offered.iter().filter(|version| version.snapshot).map(|version| version.minecraft.as_str()).collect();
        assert_eq!(snapshots, ["25w10a"]);
    }

    #[test]
    fn without_the_floor_nothing_is_offered() {
        let manifest: MinecraftVersionManifest =
            serde_json::from_str(&manifest_json(&[("26.4.1", "release"), ("1.21.1", "release"), ("1.20.1", "release")])).unwrap();
        let (_, fabric) = parsed();
        assert!(offered(&manifest, &fabric).is_empty());
    }

    fn dirs() -> (tempfile::TempDir, Dirs) {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().join("launcher"));
        (temp, dirs)
    }

    fn dead() -> Sources {
        Sources { manifest: "http://127.0.0.1:1/manifest".into(), fabric: "http://127.0.0.1:1/fabric".into() }
    }

    #[tokio::test]
    async fn fetch_keeps_what_it_read_for_a_start_without_network() {
        let (_temp, dirs) = dirs();
        let base = test_server::serve_paths(vec![
            ("/manifest", test_server::ok(manifest_json(&MANIFEST).as_bytes())),
            ("/fabric", test_server::ok(fabric_json(&FABRIC).as_bytes())),
        ])
        .await;
        let sources = Sources { manifest: format!("{base}/manifest"), fabric: format!("{base}/fabric") };
        assert!(kept(&dirs).is_empty(), "nothing kept yet");

        let online = fetch(&http::client(), &dirs, &sources).await;

        assert_eq!(names(&online), EXPECTED);
        assert_eq!(kept(&dirs), online);
        assert_eq!(fetch(&http::client(), &dirs, &dead()).await, online);
    }

    #[tokio::test]
    async fn without_network_and_nothing_kept_there_is_nothing_to_offer() {
        let (_temp, dirs) = dirs();
        assert!(fetch(&http::client(), &dirs, &dead()).await.is_empty());
        assert!(kept(&dirs).is_empty());
    }

    #[tokio::test]
    async fn an_answer_that_is_not_the_list_offers_nothing() {
        let (_temp, dirs) = dirs();
        let base = test_server::serve_paths(vec![
            ("/manifest", test_server::ok(b"<html>manutencao</html>")),
            ("/fabric", test_server::ok(fabric_json(&FABRIC).as_bytes())),
        ])
        .await;
        let sources = Sources { manifest: format!("{base}/manifest"), fabric: format!("{base}/fabric") };
        assert!(fetch(&http::client(), &dirs, &sources).await.is_empty());
    }

    #[test]
    fn the_official_sources_are_mojang_and_fabric() {
        let sources = Sources::official();
        assert_eq!(sources.manifest, schema::version_manifest::MOJANG_VERSION_MANIFEST_URL);
        assert_eq!(sources.fabric, "https://meta.fabricmc.net/v2/versions/game");
    }
}
