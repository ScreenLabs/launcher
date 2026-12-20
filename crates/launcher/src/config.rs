//! What the launcher remembers between runs: `config.json`.
//! It holds no token; tokens live in the system credential store.

use std::{
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    dirs::Dirs,
    mods::{Extras, Kind},
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Config {
    /// From before instances: the Minecraft version picked on the play
    /// screen. Read to select the instance its folder became, never written.
    #[serde(skip_serializing)]
    pub version: Option<String>,
    /// Memory for the game of an instance that asks for none of its own.
    pub memory_mb: u32,
    /// Java executable to use instead of the one downloaded from Mojang.
    pub java_path: Option<PathBuf>,
    /// From before instances: what the player had put on top of the pack,
    /// for every version. Read to give it to the instances the old folders
    /// became, never written: each instance keeps its own now.
    #[serde(skip_serializing)]
    pub extra_mods: Vec<String>,
    #[serde(skip_serializing)]
    pub extra_resourcepacks: Vec<String>,
    #[serde(skip_serializing)]
    pub extra_shaders: Vec<String>,
    /// From before instances: the version of the last launch. Never written.
    #[serde(skip_serializing)]
    pub last_version: Option<String>,
    pub connect_on_launch: bool,
    /// The instance the launcher works on: the name of its folder. `None`, or
    /// one that is gone, means the first of the list.
    pub selected_instance: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version: None,
            memory_mb: 4096,
            java_path: None,
            extra_mods: Vec::new(),
            extra_resourcepacks: Vec::new(),
            extra_shaders: Vec::new(),
            last_version: None,
            connect_on_launch: true,
            selected_instance: None,
        }
    }
}

impl Config {
    /// Never fails: a missing file gives the defaults, and a file that can't
    /// be read is set aside as `config.json.bad` so the launcher still opens.
    pub fn load(dirs: &Dirs) -> Config {
        let path = dirs.config_file();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Config::default();
        };
        match serde_json::from_str(&text) {
            Ok(config) => config,
            Err(error) => {
                log::warn!("config.json ilegível ({error}); guardado como config.json.bad");
                let _ = std::fs::rename(&path, path.with_extension("json.bad"));
                Config::default()
            },
        }
    }

    pub fn save(&self, dirs: &Dirs) -> io::Result<()> {
        write_json_atomic(&dirs.config_file(), self)
    }

    /// Everything the player put on top of the pack.
    pub fn extras(&self) -> Extras<'_> {
        Extras { mods: &self.extra_mods, resourcepacks: &self.extra_resourcepacks, shaders: &self.extra_shaders }
    }

    /// The player's list of one kind, to add to or take from.
    pub fn extras_mut(&mut self, kind: Kind) -> &mut Vec<String> {
        match kind {
            Kind::Mod => &mut self.extra_mods,
            Kind::Resourcepack => &mut self.extra_resourcepacks,
            Kind::Shader => &mut self.extra_shaders,
        }
    }
}

/// Writes through a temporary file so a crash never leaves half a file.
pub(crate) fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, serde_json::to_vec_pretty(value).map_err(io::Error::other)?)?;
    std::fs::rename(&temporary, path)
}

pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dirs() -> (tempfile::TempDir, Dirs) {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().join("launcher"));
        (temp, dirs)
    }

    #[test]
    fn missing_file_gives_defaults() {
        let (_temp, dirs) = temp_dirs();
        let config = Config::load(&dirs);
        assert_eq!(config, Config::default());
        assert_eq!(config.memory_mb, 4096);
        assert!(config.connect_on_launch);
    }

    #[test]
    fn roundtrip() {
        let (_temp, dirs) = temp_dirs();
        let config = Config {
            memory_mb: 6144,
            java_path: Some("C:/java/bin/javaw.exe".into()),
            selected_instance: Some("rede-screen".into()),
            connect_on_launch: false,
            ..Config::default()
        };
        config.save(&dirs).unwrap();
        assert_eq!(Config::load(&dirs), config);
    }

    #[test]
    fn the_old_fields_are_read_and_never_written_again() {
        let (_temp, dirs) = temp_dirs();
        std::fs::create_dir_all(&dirs.root).unwrap();
        let old = r#"{"version":"26.4","memory_mb":6144,"extra_mods":["sodium"],"extra_resourcepacks":["faithful"],
            "extra_shaders":["bsl"],"last_version":"1.21.11","connect_on_launch":false}"#;
        std::fs::write(dirs.config_file(), old).unwrap();

        let config = Config::load(&dirs);
        assert_eq!((config.version.as_deref(), config.last_version.as_deref()), (Some("26.4"), Some("1.21.11")));
        assert_eq!((&config.extra_mods[..], &config.extra_resourcepacks[..], &config.extra_shaders[..]), (&["sodium".to_string()][..], &["faithful".to_string()][..], &["bsl".to_string()][..]));

        config.save(&dirs).unwrap();
        let written = std::fs::read_to_string(dirs.config_file()).unwrap();
        for gone in ["\"version\"", "extra_mods", "extra_resourcepacks", "extra_shaders", "last_version"] {
            assert!(!written.contains(gone), "{gone} is still written: {written}");
        }
        let again = Config::load(&dirs);
        assert_eq!((again.memory_mb, again.connect_on_launch, again.version), (6144, false, None));
    }

    #[test]
    fn each_kind_has_its_own_list() {
        let mut config = Config::default();
        config.extras_mut(Kind::Mod).push("sodium".into());
        config.extras_mut(Kind::Resourcepack).push("faithful".into());
        config.extras_mut(Kind::Shader).push("bsl".into());
        assert_eq!((config.extra_mods.as_slice(), config.extra_resourcepacks.as_slice()), (&["sodium".to_string()][..], &["faithful".to_string()][..]));
        for kind in Kind::ALL {
            assert_eq!(config.extras().of(kind), &config.clone().extras_mut(kind)[..]);
        }
        assert_eq!(config.extras().of(Kind::Shader), ["bsl"]);
    }

    #[test]
    fn a_config_of_an_older_launcher_has_no_resource_packs_or_shaders() {
        let (_temp, dirs) = temp_dirs();
        std::fs::create_dir_all(&dirs.root).unwrap();
        std::fs::write(dirs.config_file(), r#"{"extra_mods": ["sodium"]}"#).unwrap();
        let config = Config::load(&dirs);
        assert_eq!(config.extra_mods, ["sodium"]);
        assert!(config.extra_resourcepacks.is_empty() && config.extra_shaders.is_empty());
    }

    #[test]
    fn corrupt_file_becomes_bad_and_defaults() {
        let (_temp, dirs) = temp_dirs();
        std::fs::create_dir_all(&dirs.root).unwrap();
        std::fs::write(dirs.config_file(), "{ nope").unwrap();

        assert_eq!(Config::load(&dirs), Config::default());
        assert_eq!(std::fs::read_to_string(dirs.root.join("config.json.bad")).unwrap(), "{ nope");
        assert!(!dirs.config_file().exists());
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let (_temp, dirs) = temp_dirs();
        std::fs::create_dir_all(&dirs.root).unwrap();
        std::fs::write(dirs.config_file(), r#"{"memory_mb": 2048, "from_the_future": true}"#).unwrap();
        assert_eq!(Config::load(&dirs).memory_mb, 2048);
    }

    #[test]
    fn save_leaves_no_temporary_file() {
        let (_temp, dirs) = temp_dirs();
        Config::default().save(&dirs).unwrap();
        let names: Vec<_> = std::fs::read_dir(&dirs.root).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, vec![std::ffi::OsString::from("config.json")]);
    }
}
