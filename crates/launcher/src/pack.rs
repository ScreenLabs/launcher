//! The Screen pack: which server, which Minecraft versions, which mods.

use serde::{Deserialize, Serialize};

pub const SUPPORTED_FORMAT: u32 = 1;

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

/// A name that is just a jar file name, with no folder in it.
pub(crate) fn is_plain_jar_name(name: &str) -> bool {
    name.len() > ".jar".len() && name.ends_with(".jar") && !name.starts_with('.') && !name.contains(['/', '\\', ':'])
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
