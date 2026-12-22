//! The Minecraft versions an instance can be made for: the releases and the
//! snapshots Fabric supports, from [`FLOOR`] on, and always the pack's own.

use std::path::PathBuf;

use schema::version_manifest::{MOJANG_VERSION_MANIFEST_URL, MinecraftVersionManifest, MinecraftVersionType};
use serde::Deserialize;

use crate::{config::read_json, dirs::Dirs, http, pack::Pack};

/// The oldest release offered. The ones before it need native libraries
/// taken out of their jars, which this launcher does not do.
pub const FLOOR: &str = "1.19";

/// A Minecraft version an instance can be made for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub minecraft: String,
    /// The pack lists it: an instance of this version gets the pack.
    pub in_pack: bool,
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

/// The pack's versions, newest first by their numbers.
fn pack_only(pack: &Pack) -> Vec<Offered> {
    let mut versions = pack.versions.clone();
    versions.sort_by_cached_key(|version| std::cmp::Reverse(version.split('.').map(|part| part.parse().unwrap_or(0)).collect::<Vec<u32>>()));
    versions.into_iter().map(|minecraft| Offered { minecraft, in_pack: true, snapshot: false }).collect()
}

/// Newest first: the pack's versions and every other one not older than
/// [`FLOOR`], of the releases Fabric calls stable and the snapshots it knows
/// (it calls none of those stable). What the pack lists and Mojang does not
/// goes last.
pub fn offered(manifest: &MinecraftVersionManifest, fabric: &[FabricGame], pack: &Pack) -> Vec<Offered> {
    let of_pack = pack_only(pack);
    let Some(floor) = manifest.versions.iter().find(|version| version.id == FLOOR).map(|version| version.release_time) else {
        return of_pack;
    };
    let mut offered: Vec<Offered> = manifest
        .versions
        .iter()
        .filter_map(|version| {
            if let Some(listed) = of_pack.iter().find(|listed| listed.minecraft == version.id.as_str()) {
                return Some(listed.clone());
            }
            if version.release_time < floor {
                return None;
            }
            let snapshot = match version.r#type {
                MinecraftVersionType::Release => false,
                MinecraftVersionType::Snapshot => true,
                _ => return None,
            };
            let supported = fabric.iter().any(|game| (game.stable || snapshot) && game.version == version.id.as_str());
            supported.then(|| Offered { minecraft: version.id.to_string(), in_pack: false, snapshot })
        })
        .collect();
    let unknown: Vec<Offered> = of_pack.into_iter().filter(|listed| !offered.contains(listed)).collect();
    offered.extend(unknown);
    offered
}

/// Asks Mojang and Fabric, keeping both answers in `meta/`. Without network
/// what was kept is used, and with nothing kept only the pack's versions
/// are offered.
pub async fn fetch(client: &reqwest::Client, dirs: &Dirs, sources: &Sources, pack: &Pack) -> Vec<Offered> {
    let manifest = http::get_json_cached::<MinecraftVersionManifest>(client, &sources.manifest, &manifest_file(dirs)).await;
    let fabric = http::get_json_cached::<Vec<FabricGame>>(client, &sources.fabric, &fabric_file(dirs)).await;
    match (manifest, fabric) {
        (Ok(manifest), Ok(fabric)) => offered(&manifest, &fabric, pack),
        (Err(error), _) | (_, Err(error)) => {
            log::warn!("sem a lista de versões do Minecraft, ofereço só as do pack: {error}");
            pack_only(pack)
        },
    }
}

/// What can be offered without asking anyone: from what [`fetch`] kept.
pub fn kept(dirs: &Dirs, pack: &Pack) -> Vec<Offered> {
    let manifest = read_json::<MinecraftVersionManifest>(&manifest_file(dirs));
    let fabric = read_json::<Vec<FabricGame>>(&fabric_file(dirs));
    match (manifest, fabric) {
        (Some(manifest), Some(fabric)) => offered(&manifest, &fabric, pack),
        _ => pack_only(pack),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{self, test_server};

    /// A manifest with those versions, newest first, each a day older than
    /// the one before it.
    fn manifest_json(versions: &[(&str, &str)]) -> String {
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

    fn fabric_json(versions: &[(&str, bool)]) -> String {
        let listed: Vec<serde_json::Value> =
            versions.iter().map(|(version, stable)| serde_json::json!({ "version": version, "stable": stable })).collect();
        serde_json::Value::from(listed).to_string()
    }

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

    fn names(offered: &[Offered]) -> Vec<(&str, bool)> {
        offered.iter().map(|version| (version.minecraft.as_str(), version.in_pack)).collect()
    }

    const PACK: [(&str, bool); 3] = [("26.4.1", true), ("26.4", true), ("1.21.11", true)];

    /// The embedded pack's versions and what the fixtures add, newest first.
    const EXPECTED: [(&str, bool); 6] =
        [("26.4.1", true), ("26.4", true), ("25w10a", false), ("1.21.11", true), ("1.21.1", false), ("1.19", false)];

    fn parsed() -> (MinecraftVersionManifest, Vec<FabricGame>) {
        (serde_json::from_str(&manifest_json(&MANIFEST)).unwrap(), serde_json::from_str(&fabric_json(&FABRIC)).unwrap())
    }

    #[test]
    fn offers_what_fabric_supports_from_the_floor_on_and_tells_the_snapshots() {
        let (manifest, fabric) = parsed();
        let offered = offered(&manifest, &fabric, &Pack::embedded());
        assert_eq!(names(&offered), EXPECTED);
        let snapshots: Vec<&str> = offered.iter().filter(|version| version.snapshot).map(|version| version.minecraft.as_str()).collect();
        assert_eq!(snapshots, ["25w10a"]);
    }

    #[test]
    fn without_the_floor_only_the_pack_is_offered() {
        let manifest: MinecraftVersionManifest =
            serde_json::from_str(&manifest_json(&[("26.4.1", "release"), ("1.21.1", "release"), ("1.20.1", "release")])).unwrap();
        let (_, fabric) = parsed();
        assert_eq!(names(&offered(&manifest, &fabric, &Pack::embedded())), PACK);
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
        let pack = Pack::embedded();
        let base = test_server::serve_paths(vec![
            ("/manifest", test_server::ok(manifest_json(&MANIFEST).as_bytes())),
            ("/fabric", test_server::ok(fabric_json(&FABRIC).as_bytes())),
        ])
        .await;
        let sources = Sources { manifest: format!("{base}/manifest"), fabric: format!("{base}/fabric") };
        assert_eq!(names(&kept(&dirs, &pack)), PACK, "nothing kept yet");

        let online = fetch(&http::client(), &dirs, &sources, &pack).await;

        assert_eq!(names(&online), EXPECTED);
        assert_eq!(kept(&dirs, &pack), online);
        assert_eq!(fetch(&http::client(), &dirs, &dead(), &pack).await, online);
    }

    #[tokio::test]
    async fn nothing_kept_and_no_network_offers_the_pack() {
        let (_temp, dirs) = dirs();
        let offered = fetch(&http::client(), &dirs, &dead(), &Pack::embedded()).await;
        assert_eq!(names(&offered), PACK);
    }

    #[tokio::test]
    async fn an_answer_that_is_not_the_list_offers_the_pack() {
        let (_temp, dirs) = dirs();
        let base = test_server::serve_paths(vec![
            ("/manifest", test_server::ok(b"<html>manutencao</html>")),
            ("/fabric", test_server::ok(fabric_json(&FABRIC).as_bytes())),
        ])
        .await;
        let sources = Sources { manifest: format!("{base}/manifest"), fabric: format!("{base}/fabric") };
        assert_eq!(names(&fetch(&http::client(), &dirs, &sources, &Pack::embedded()).await), PACK);
    }

    #[test]
    fn the_official_sources_are_mojang_and_fabric() {
        let sources = Sources::official();
        assert_eq!(sources.manifest, schema::version_manifest::MOJANG_VERSION_MANIFEST_URL);
        assert_eq!(sources.fabric, "https://meta.fabricmc.net/v2/versions/game");
    }
}
