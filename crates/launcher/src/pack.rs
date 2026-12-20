//! The Screen pack: which server, which Minecraft versions, which mods.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{
    dirs::Dirs,
    http::{self, DownloadError},
};

pub const SUPPORTED_FORMAT: u32 = 1;

/// Where the pack in effect is published. The file at this address is
/// replaced on every release of the mod, and launchers already in players'
/// hands read it, so the address and its format 1 are a contract.
pub const PACK_URL: &str = "https://github.com/ScreenLabs/launcher/releases/download/pack/screen.json";

/// The name, in the pack, of the entry that is Screen's own mod.
pub const SCREEN_MOD_NAME: &str = "Screen";

/// Reads the pack from another address. Development builds only.
pub const PACK_URL_ENV: &str = "SCREEN_PACK_URL";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Pack {
    pub format: u32,
    pub name: String,
    pub server: PackServer,
    pub loader: String,
    pub default_version: String,
    pub versions: Vec<String>,
    pub mods: Vec<PackMod>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PackServer {
    pub name: String,
    pub address: String,
}

/// A mod the pack ships, and the Minecraft versions it is for.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PackMod {
    #[serde(flatten)]
    pub source: PackModSource,
    /// Minecraft versions the mod goes into. Empty means all of the pack's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub minecraft: Vec<String>,
}

/// Where a pack mod comes from.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum PackModSource {
    /// A Modrinth project. The pack names the project, not a file: the
    /// launcher asks Modrinth for the right file for the chosen version.
    Modrinth {
        /// Project slug or id.
        modrinth: String,
        /// Exact `version_number` to stay on, e.g. to match the server's plugin.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<String>,
    },
    /// One file at a fixed address, for a mod that is not on Modrinth.
    Url {
        url: String,
        sha1: String,
        /// The name it gets in `mods/`.
        filename: String,
        /// Shown in the mod list; the file name without `.jar` when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<String>,
    },
}

impl PackMod {
    pub fn applies_to(&self, mc_version: &str) -> bool {
        self.minecraft.is_empty() || self.minecraft.iter().any(|version| version == mc_version)
    }

    /// What to call this mod before anyone has resolved it to a file.
    pub fn label(&self) -> &str {
        match &self.source {
            PackModSource::Modrinth { modrinth, .. } => modrinth,
            PackModSource::Url { name: Some(name), .. } => name,
            PackModSource::Url { filename, .. } => filename,
        }
    }
}

/// The pack as published on the network, and the copy of it kept on disk.
#[derive(Clone, Debug)]
pub struct Published {
    pub url: String,
    pub cache: PathBuf,
}

#[derive(thiserror::Error, Debug)]
pub enum PackFetchError {
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("o pack publicado não serve: {0}")]
    Invalid(#[from] PackError),
}

impl Published {
    /// The published pack this build reads, if any. A development build
    /// stays on the embedded pack, so an edit to `pack/screen.json` is what
    /// runs, unless [`PACK_URL_ENV`] points somewhere.
    pub fn configured(dirs: &Dirs) -> Option<Published> {
        let url = if cfg!(debug_assertions) {
            std::env::var(PACK_URL_ENV).ok().filter(|url| !url.is_empty())?
        } else {
            PACK_URL.to_string()
        };
        Some(Published { url, cache: dirs.pack_file() })
    }

    /// The copy kept by the last [`Published::fetch`] that worked.
    pub fn cached(&self) -> Option<Pack> {
        Pack::parse(&std::fs::read_to_string(&self.cache).ok()?).ok()
    }

    /// Downloads the pack. Only a pack that passes [`Pack::parse`] replaces
    /// the kept copy.
    pub async fn fetch(&self, client: &reqwest::Client) -> Result<Pack, PackFetchError> {
        let text = http::get_text(client, &self.url).await?;
        let pack = Pack::parse(&text)?;

        if let Some(parent) = self.cache.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let part = http::part_path(&self.cache);
        if let Err(error) = std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, &self.cache)) {
            log::warn!("não consegui guardar o pack em {}: {error}", self.cache.display());
        }
        Ok(pack)
    }
}

/// The pack to start with, without touching the network: the kept copy of
/// the published pack, or the one inside the executable.
pub fn local(dirs: &Dirs) -> Pack {
    Published::configured(dirs).and_then(|published| published.cached()).unwrap_or_else(Pack::embedded)
}

/// The pack in effect: the published one, and [`local`] when it can't be had.
pub async fn load(client: &reqwest::Client, dirs: &Dirs) -> Pack {
    let Some(published) = Published::configured(dirs) else {
        return Pack::embedded();
    };
    match published.fetch(client).await {
        Ok(pack) => pack,
        Err(error) => {
            log::warn!("sem o pack publicado, sigo com o que tenho: {error}");
            published.cached().unwrap_or_else(Pack::embedded)
        },
    }
}

/// A name that is just a file name ending in `extension`, with no folder in it.
pub(crate) fn is_plain_name(name: &str, extension: &str) -> bool {
    name.len() > extension.len() && name.ends_with(extension) && !name.starts_with('.') && !name.contains(['/', '\\', ':'])
}

/// A name that is just a jar file name, with no folder in it.
pub(crate) fn is_plain_jar_name(name: &str) -> bool {
    is_plain_name(name, ".jar")
}

#[derive(thiserror::Error, Debug)]
pub enum PackError {
    #[error("o pack não é um JSON válido: {0}")]
    Json(#[from] serde_json::Error),
    #[error("formato de pack {0} não é suportado por esta versão do launcher")]
    UnsupportedFormat(u32),
    #[error("o pack usa o loader '{0}', mas este launcher só sabe Fabric")]
    UnsupportedLoader(String),
    #[error("o pack não lista nenhuma versão do Minecraft")]
    NoVersions,
    #[error("a versão padrão '{0}' não está na lista de versões do pack")]
    DefaultNotListed(String),
    #[error("o mod '{which}' do pack está errado: {why}")]
    BadMod { which: String, why: &'static str },
}

impl Pack {
    /// The pack compiled into the executable (`pack/screen.json`).
    pub fn embedded() -> Pack {
        Pack::parse(include_str!("../../../pack/screen.json")).expect("pack/screen.json embutido é inválido")
    }

    pub fn parse(json: &str) -> Result<Pack, PackError> {
        let pack: Pack = serde_json::from_str(json)?;
        if pack.format != SUPPORTED_FORMAT {
            return Err(PackError::UnsupportedFormat(pack.format));
        }
        if pack.loader != "fabric" {
            return Err(PackError::UnsupportedLoader(pack.loader));
        }
        if pack.versions.is_empty() {
            return Err(PackError::NoVersions);
        }
        if !pack.versions.contains(&pack.default_version) {
            return Err(PackError::DefaultNotListed(pack.default_version));
        }
        for pack_mod in &pack.mods {
            let bad = |why| PackError::BadMod { which: pack_mod.label().to_string(), why };
            if pack_mod.minecraft.iter().any(|version| !pack.versions.contains(version)) {
                return Err(bad("está limitado a uma versão do Minecraft que o pack não lista"));
            }
            if let PackModSource::Url { url, sha1, filename, .. } = &pack_mod.source {
                if !url.starts_with("https://") {
                    return Err(bad("o endereço precisa começar com https://"));
                }
                if sha1.len() != 40 || !sha1.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err(bad("o sha1 precisa ter 40 dígitos hexadecimais"));
                }
                if !is_plain_jar_name(filename) {
                    return Err(bad("o nome do arquivo precisa ser só um nome terminado em .jar"));
                }
            }
        }
        Ok(pack)
    }

    /// The pack as the file that gets published: the same text for the same pack.
    pub fn to_json(&self) -> String {
        let mut json = serde_json::to_string_pretty(self).expect("um pack sempre vira JSON");
        json.push('\n');
        json
    }

    /// This pack shipping build `version` of Screen's own mod, the jar with
    /// that `sha1` in the release `mod-<version>`, for one Minecraft version.
    /// What every release of the mod does to the published pack.
    pub fn with_screen_mod(mut self, version: &str, sha1: &str, minecraft: &str) -> Result<Pack, PackError> {
        let is_screen = |source: &PackModSource| matches!(source, PackModSource::Url { name: Some(name), .. } if name == SCREEN_MOD_NAME);
        let Some(entry) = self.mods.iter_mut().find(|entry| is_screen(&entry.source)) else {
            return Err(PackError::BadMod { which: SCREEN_MOD_NAME.into(), why: "o pack base não tem a entrada do mod Screen" });
        };

        let filename = format!("screen-{version}.jar");
        entry.source = PackModSource::Url {
            url: format!("https://github.com/ScreenLabs/launcher/releases/download/mod-{version}/{filename}"),
            sha1: sha1.to_string(),
            filename,
            name: Some(SCREEN_MOD_NAME.into()),
            version: Some(version.to_string()),
        };
        entry.minecraft = vec![minecraft.to_string()];

        // Through the same door as any pack a launcher reads.
        Pack::parse(&self.to_json())
    }

    /// Whether this is a version the pack is for. An instance of any other
    /// version gets nothing from the pack.
    pub fn covers(&self, mc_version: &str) -> bool {
        self.versions.iter().any(|version| version == mc_version)
    }

    /// The pack's mods that go into `mc_version`: none when the pack does
    /// not list it.
    pub fn mods_for<'a>(&'a self, mc_version: &'a str) -> impl Iterator<Item = &'a PackMod> {
        let covered = self.covers(mc_version);
        self.mods.iter().filter(move |pack_mod| covered && pack_mod.applies_to(mc_version))
    }

    /// The version to play: the one asked for when the pack lists it,
    /// otherwise the pack's default.
    pub fn version_or_default<'a>(&'a self, wanted: Option<&'a str>) -> &'a str {
        match wanted {
            Some(wanted) if self.versions.iter().any(|v| v == wanted) => wanted,
            _ => &self.default_version,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pack_covers_only_the_versions_it_lists() {
        let pack = Pack::embedded();
        assert!(pack.covers("1.21.11"));
        assert!(!pack.covers("1.20.1"));
        assert!(pack.mods_for("1.21.11").count() >= 2);
        assert_eq!(pack.mods_for("1.20.1").count(), 0, "not even the mods meant for every version of the pack");
    }

    fn pack_json(patch: impl FnOnce(&mut serde_json::Value)) -> String {
        let mut value: serde_json::Value = serde_json::from_str(include_str!("../../../pack/screen.json")).unwrap();
        patch(&mut value);
        value.to_string()
    }

    #[test]
    fn embedded_pack_is_valid() {
        let pack = Pack::embedded();
        assert_eq!(pack.server.address, "redescreen.com");
        assert_eq!(pack.default_version, "1.21.11");
        assert!(matches!(&pack.mods[0].source, PackModSource::Modrinth { modrinth, .. } if modrinth == "simple-voice-chat"));
    }

    #[test]
    fn rejects_unknown_format() {
        let json = pack_json(|v| v["format"] = 2.into());
        assert!(matches!(Pack::parse(&json), Err(PackError::UnsupportedFormat(2))));
    }

    #[test]
    fn rejects_non_fabric_loader() {
        let json = pack_json(|v| v["loader"] = "forge".into());
        assert!(matches!(Pack::parse(&json), Err(PackError::UnsupportedLoader(l)) if l == "forge"));
    }

    #[test]
    fn rejects_default_not_in_versions() {
        let json = pack_json(|v| v["default_version"] = "1.20.1".into());
        assert!(matches!(Pack::parse(&json), Err(PackError::DefaultNotListed(v)) if v == "1.20.1"));
    }

    #[test]
    fn rejects_empty_versions() {
        let json = pack_json(|v| v["versions"] = serde_json::json!([]));
        assert!(matches!(Pack::parse(&json), Err(PackError::NoVersions)));
    }

    #[test]
    fn mod_version_pin_is_optional() {
        let json = pack_json(|v| v["mods"][0]["version"] = "fabric-1.21.11-2.6.22".into());
        let pack = Pack::parse(&json).unwrap();
        assert!(matches!(&pack.mods[0].source, PackModSource::Modrinth { version: Some(pin), .. } if pin == "fabric-1.21.11-2.6.22"));
        assert!(matches!(&Pack::embedded().mods[0].source, PackModSource::Modrinth { version: None, .. }));
    }

    fn with_url_mod(patch: impl FnOnce(&mut serde_json::Value)) -> String {
        pack_json(|v| {
            let mut entry = serde_json::json!({
                "url": "https://example.com/screen-0.1.0.jar",
                "sha1": "0123456789abcdef0123456789abcdef01234567",
                "filename": "screen-0.1.0.jar",
                "name": "Screen",
                "version": "0.1.0",
                "minecraft": ["1.21.11"]
            });
            patch(&mut entry);
            v["mods"].as_array_mut().unwrap().push(entry);
        })
    }

    #[test]
    fn url_mod_parses_with_its_versions() {
        let pack = Pack::parse(&with_url_mod(|_| {})).unwrap();
        let screen = pack.mods.last().unwrap();
        assert!(matches!(&screen.source, PackModSource::Url { filename, .. } if filename == "screen-0.1.0.jar"));
        assert!(screen.applies_to("1.21.11"));
        assert!(!screen.applies_to("26.4"));
    }

    #[test]
    fn mod_without_minecraft_applies_to_every_version() {
        let voice = &Pack::embedded().mods[0];
        assert!(voice.applies_to("1.21.11") && voice.applies_to("26.4.1"));
    }

    #[test]
    fn rejects_url_mod_that_is_not_https() {
        let json = with_url_mod(|m| m["url"] = "http://example.com/screen.jar".into());
        assert!(matches!(Pack::parse(&json), Err(PackError::BadMod { .. })));
    }

    #[test]
    fn rejects_url_mod_with_bad_sha1() {
        let json = with_url_mod(|m| m["sha1"] = "abc".into());
        assert!(matches!(Pack::parse(&json), Err(PackError::BadMod { .. })));
    }

    #[test]
    fn rejects_url_mod_with_a_path_in_the_filename() {
        let json = with_url_mod(|m| m["filename"] = "../screen.jar".into());
        assert!(matches!(Pack::parse(&json), Err(PackError::BadMod { .. })));
    }

    #[test]
    fn rejects_mod_limited_to_a_version_the_pack_does_not_list() {
        let json = with_url_mod(|m| m["minecraft"] = serde_json::json!(["1.8.9"]));
        assert!(matches!(Pack::parse(&json), Err(PackError::BadMod { .. })));
    }

    #[test]
    fn embedded_pack_ships_fabric_api_only_where_the_screen_mod_exists() {
        let pack = Pack::embedded();
        let api = pack
            .mods
            .iter()
            .find(|m| matches!(&m.source, PackModSource::Modrinth { modrinth, .. } if modrinth == "fabric-api"))
            .expect("fabric-api no pack");
        assert!(api.applies_to("1.21.11"));
        assert!(!api.applies_to("26.4"));
    }

    #[test]
    fn embedded_pack_ships_the_screen_mod_from_its_github_release() {
        let pack = Pack::embedded();
        let screen = pack.mods.iter().find(|m| m.label() == "Screen").expect("mod Screen no pack");
        let PackModSource::Url { url, filename, version, .. } = &screen.source else { panic!("o mod Screen vem por endereço direto") };

        let version = version.as_deref().expect("versão declarada");
        assert_eq!(filename, &format!("screen-{version}.jar"));
        assert_eq!(url, &format!("https://github.com/ScreenLabs/launcher/releases/download/mod-{version}/{filename}"));
        assert!(screen.applies_to("1.21.11"));
        assert!(!screen.applies_to("26.4"));
    }
}

#[cfg(test)]
mod version_choice_tests {
    use super::*;

    #[test]
    fn unlisted_version_falls_back_to_default() {
        let pack = Pack::embedded();
        assert_eq!(pack.version_or_default(Some("1.21.11")), "1.21.11");
        assert_eq!(pack.version_or_default(Some("1.8.9")), "1.21.11");
        assert_eq!(pack.version_or_default(None), "1.21.11");
    }
}

#[cfg(test)]
mod published_tests {
    use super::*;
    use crate::http::{self, test_server::*};

    fn published(url: String, temp: &tempfile::TempDir) -> Published {
        Published { url, cache: temp.path().join("pack.json") }
    }

    /// The embedded pack with one more version, to tell the two apart.
    fn newer_pack_json() -> String {
        let mut value: serde_json::Value = serde_json::from_str(include_str!("../../../pack/screen.json")).unwrap();
        value["versions"].as_array_mut().unwrap().push("26.5".into());
        value.to_string()
    }

    #[tokio::test]
    async fn fetch_returns_the_published_pack_and_keeps_a_copy() {
        let temp = tempfile::tempdir().unwrap();
        let (url, _) = serve(ok(newer_pack_json().as_bytes())).await;
        let published = published(url, &temp);

        let pack = published.fetch(&http::client()).await.unwrap();

        assert!(pack.versions.iter().any(|version| version == "26.5"));
        assert_eq!(published.cached(), Some(pack));
    }

    #[tokio::test]
    async fn a_404_is_an_error_and_the_kept_copy_survives() {
        let temp = tempfile::tempdir().unwrap();
        let (url, _) = serve(NOT_FOUND.to_vec()).await;
        let published = published(url, &temp);
        std::fs::write(&published.cache, newer_pack_json()).unwrap();

        let result = published.fetch(&http::client()).await;

        assert!(matches!(result, Err(PackFetchError::Download(_))), "{result:?}");
        assert!(published.cached().is_some());
    }

    #[tokio::test]
    async fn an_invalid_published_pack_is_not_kept() {
        let temp = tempfile::tempdir().unwrap();
        let kept = newer_pack_json();
        let format_two = {
            let mut value: serde_json::Value = serde_json::from_str(&kept).unwrap();
            value["format"] = 2.into();
            value.to_string()
        };

        for body in [b"<html>oops</html>".to_vec(), format_two.into_bytes()] {
            let (url, _) = serve(ok(&body)).await;
            let published = published(url, &temp);
            std::fs::write(&published.cache, &kept).unwrap();

            let result = published.fetch(&http::client()).await;

            assert!(matches!(result, Err(PackFetchError::Invalid(_))), "{result:?}");
            assert_eq!(std::fs::read_to_string(&published.cache).unwrap(), kept);
        }
    }

    #[test]
    fn a_damaged_copy_counts_as_no_copy() {
        let temp = tempfile::tempdir().unwrap();
        let published = published("http://127.0.0.1:9/pack".into(), &temp);
        std::fs::write(&published.cache, "{ nope").unwrap();
        assert_eq!(published.cached(), None);
    }

    #[test]
    fn a_development_build_has_no_published_pack_unless_asked() {
        // Tests are development builds, and nothing here sets the variable.
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().to_path_buf());
        std::fs::write(dirs.pack_file(), newer_pack_json()).unwrap();

        assert!(Published::configured(&dirs).is_none());
        assert_eq!(local(&dirs), Pack::embedded());
    }
}

#[cfg(test)]
mod screen_mod_tests {
    use super::*;

    const SHA1: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn the_screen_mod_entry_is_rewritten_for_a_new_build() {
        let before = Pack::embedded();

        let after = before.clone().with_screen_mod("0.2.0", SHA1, "1.21.11").unwrap();

        let screen = after.mods.iter().find(|m| m.label() == "Screen").unwrap();
        assert_eq!(
            screen.source,
            PackModSource::Url {
                url: "https://github.com/ScreenLabs/launcher/releases/download/mod-0.2.0/screen-0.2.0.jar".into(),
                sha1: SHA1.into(),
                filename: "screen-0.2.0.jar".into(),
                name: Some("Screen".into()),
                version: Some("0.2.0".into()),
            }
        );
        assert_eq!(screen.minecraft, ["1.21.11"]);

        let others = |pack: &Pack| pack.mods.iter().filter(|m| m.label() != "Screen").cloned().collect::<Vec<_>>();
        assert_eq!(others(&after), others(&before));
        assert_eq!((&after.server, &after.versions, &after.default_version), (&before.server, &before.versions, &before.default_version));

        // What gets published is what a launcher reads back.
        assert_eq!(Pack::parse(&after.to_json()).unwrap(), after);
    }

    #[test]
    fn the_same_inputs_give_the_same_bytes() {
        let once = Pack::embedded().with_screen_mod("0.2.0", SHA1, "1.21.11").unwrap().to_json();
        let again = Pack::embedded().with_screen_mod("0.2.0", SHA1, "1.21.11").unwrap().to_json();
        assert_eq!(once, again);
        assert!(once.ends_with("}\n"));
    }

    #[test]
    fn rewriting_with_what_is_already_there_changes_nothing() {
        let pack = Pack::embedded();
        let same = pack.clone().with_screen_mod("0.1.0", "4cb82c608eccaead9152efefe06d6726574c5644", "1.21.11").unwrap();
        assert_eq!(same, pack);
    }

    #[test]
    fn a_base_without_the_screen_mod_is_refused() {
        let mut pack = Pack::embedded();
        pack.mods.retain(|m| m.label() != "Screen");

        let result = pack.with_screen_mod("0.2.0", SHA1, "1.21.11");

        assert!(matches!(result, Err(PackError::BadMod { .. })), "{result:?}");
    }

    #[test]
    fn a_minecraft_version_the_pack_does_not_list_is_refused() {
        let result = Pack::embedded().with_screen_mod("0.2.0", SHA1, "1.8.9");
        assert!(matches!(result, Err(PackError::BadMod { .. })), "{result:?}");
    }

    #[test]
    fn a_bad_sha1_or_version_is_refused() {
        assert!(Pack::embedded().with_screen_mod("0.2.0", "abc", "1.21.11").is_err());
        assert!(Pack::embedded().with_screen_mod("../0.2.0", SHA1, "1.21.11").is_err());
    }
}
