//! The files the player put in an instance on their own: what is in `mods/`,
//! `resourcepacks/` and `shaderpacks/` and the launcher did not install.
//!
//! One that is turned off has [`DISABLED`] after its name, which is what
//! every launcher does: neither the game nor Fabric looks at it.

use std::{
    collections::{HashMap, HashSet},
    io::{self, Read, Seek},
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::{
    http::{part_path, sha1_file},
    icons::icon_from_image,
    loader::Loader,
    mods::{DISABLED, Kind, Lock},
};

/// The most that is read of one file inside a jar or zip.
const MAX_INSIDE: u64 = 4 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalFile {
    pub kind: Kind,
    /// The name without [`DISABLED`].
    pub filename: String,
    pub title: String,
    pub version: String,
    pub disabled: bool,
    /// 64 by 64 pixels, RGBA, as [`crate::icons`] makes them.
    pub icon: Option<Vec<u8>>,
}

#[derive(thiserror::Error, Debug)]
pub enum LocalError {
    #[error("{0} não serve aqui: escolha um arquivo {1}.")]
    WrongFile(String, &'static str),
    #[error("{0} não é um mod de {1}.")]
    OtherLoader(String, &'static str),
    #[error("{0} já está nesta instância.")]
    AlreadyThere(String),
    #[error("Já existe outro arquivo chamado {0} nesta instância.")]
    Taken(String),
    #[error("Não achei o arquivo {0}.")]
    Missing(String),
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> LocalError {
    let path = path.to_path_buf();
    move |source| LocalError::Io { path, source }
}

/// What a jar or zip says about itself.
#[derive(Default)]
struct About {
    /// The loaders a mod says it is for.
    loaders: Vec<Loader>,
    id: Option<String>,
    title: Option<String>,
    version: Option<String>,
    icon: Option<Vec<u8>>,
}

#[derive(Deserialize)]
struct FabricMod {
    id: String,
    name: Option<String>,
    version: Option<String>,
    icon: Option<FabricIcon>,
}

/// One path, or one for each size.
#[derive(Deserialize)]
#[serde(untagged)]
enum FabricIcon {
    One(String),
    Sizes(HashMap<String, String>),
}

impl FabricIcon {
    fn path(self) -> Option<String> {
        match self {
            FabricIcon::One(path) => Some(path),
            FabricIcon::Sizes(sizes) => sizes.into_iter().max_by_key(|(size, _)| size.parse::<u32>().unwrap_or(0)).map(|(_, path)| path),
        }
    }
}

fn inside<R: Read + Seek>(archive: &mut zip::ZipArchive<R>, name: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    archive.by_name(name).ok()?.take(MAX_INSIDE).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// What a `mods.toml` says of its first mod. Only the few lines of the shape
/// `name = "value"` that matter are read.
fn about_forge(text: &str) -> HashMap<&str, &str> {
    let start = text.find("[[mods]]").unwrap_or(0);
    let mut said = HashMap::new();
    for line in text[start..].lines().skip(1).take_while(|line| !line.trim_start().starts_with("[[")) {
        if let Some((name, value)) = line.split_once('=')
            && let Some(quote) = value.trim_start().chars().next().filter(|first| matches!(first, '"' | '\''))
            && let Some(value) = value.trim_start()[1..].split(quote).next()
        {
            said.entry(name.trim()).or_insert(value);
        }
    }
    said
}

/// `None` when the file is not a zip, or not a mod of any loader.
fn about(path: &Path, kind: Kind, with_icon: bool) -> Option<About> {
    let mut archive = zip::ZipArchive::new(io::BufReader::new(std::fs::File::open(path).ok()?)).ok()?;
    if kind != Kind::Mod {
        let icon = with_icon.then(|| inside(&mut archive, "pack.png")).flatten();
        return Some(About { icon: icon.and_then(|icon| icon_from_image(&icon)), ..About::default() });
    }
    let has = |name: &str| archive.index_for_name(name).is_some();
    let (fabric, neoforge, forge) = (has("fabric.mod.json"), has("META-INF/neoforge.mods.toml"), has("META-INF/mods.toml"));
    // NeoForge read Forge's file too until 1.20.4.
    let mut loaders: Vec<Loader> = [(fabric, Loader::Fabric), (forge, Loader::Forge), (neoforge || forge, Loader::NeoForge)]
        .into_iter()
        .filter_map(|(there, loader)| there.then_some(loader))
        .collect();
    if !forge && !neoforge && inside(&mut archive, "META-INF/MANIFEST.MF").is_some_and(|text| String::from_utf8_lossy(&text).contains("FMLModType:")) {
        // A library of theirs says so only here.
        loaders.extend([Loader::Forge, Loader::NeoForge]);
    }
    if loaders.is_empty() {
        return None;
    }
    if !fabric {
        let name = if neoforge { "META-INF/neoforge.mods.toml" } else { "META-INF/mods.toml" };
        let text = inside(&mut archive, name).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let said = about_forge(&text);
        let get = |name: &str| said.get(name).map(|value| value.trim().to_string()).filter(|value| !value.is_empty() && !value.contains("${"));
        let icon = get("logoFile").filter(|_| with_icon).and_then(|path| inside(&mut archive, &path));
        return Some(About {
            loaders,
            id: get("modId"),
            title: get("displayName"),
            version: get("version"),
            icon: icon.and_then(|icon| icon_from_image(&icon)),
        });
    }
    let text = inside(&mut archive, "fabric.mod.json")?;
    // Some mods break the line inside a text, which Fabric accepts and JSON does not.
    let text: Vec<u8> = text.into_iter().map(|byte| if byte < b' ' { b' ' } else { byte }).collect();
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text);
    let Ok(said) = serde_json::from_slice::<FabricMod>(text) else {
        return Some(About { loaders, ..About::default() });
    };
    let icon = said.icon.filter(|_| with_icon).and_then(FabricIcon::path).and_then(|path| inside(&mut archive, path.trim_start_matches("./")));
    Some(About {
        loaders,
        id: Some(said.id),
        title: said.name.filter(|name| !name.trim().is_empty()),
        // A mod built wrong keeps the placeholder.
        version: said.version.filter(|version| !version.contains("${")),
        icon: icon.and_then(|icon| icon_from_image(&icon)),
    })
}

/// The files of one folder, by the name without [`DISABLED`], and whether each is off.
fn files(instance: &Path, kind: Kind) -> Vec<(String, bool)> {
    let Ok(entries) = std::fs::read_dir(instance.join(kind.folder())) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .map(|name| match name.strip_suffix(DISABLED) {
            Some(name) => (name.to_string(), true),
            None => (name, false),
        })
        .filter(|(name, _)| kind.owns_name(name))
        .collect()
}

fn own_files(instance: &Path, kind: Kind, lock: Option<&Lock>) -> Vec<(String, bool)> {
    let installed: HashSet<(&str, bool)> = lock.into_iter().flat_map(|lock| lock.of(kind)).map(|entry| (entry.filename.as_str(), entry.disabled)).collect();
    let mut own = files(instance, kind);
    own.retain(|(name, disabled)| !installed.contains(&(name.as_str(), *disabled)));
    own
}

/// How many mods of the player's own are on.
pub fn mods_on(instance: &Path, lock: Option<&Lock>) -> usize {
    own_files(instance, Kind::Mod, lock).iter().filter(|(_, disabled)| !disabled).count()
}

/// Everything in the instance the launcher did not install.
pub fn list(instance: &Path, lock: Option<&Lock>) -> Vec<LocalFile> {
    let mut list = Vec::new();
    for kind in Kind::ALL {
        for (filename, disabled) in own_files(instance, kind, lock) {
            let about = about(&place(instance, kind, &filename, disabled), kind, true).unwrap_or_default();
            let stem = filename.rsplit_once('.').map_or(filename.as_str(), |(stem, _)| stem);
            let title = about.title.unwrap_or_else(|| stem.to_string());
            list.push(LocalFile { kind, title, version: about.version.unwrap_or_default(), icon: about.icon, disabled, filename });
        }
    }
    list.sort_by(|a, b| (&a.filename, a.disabled).cmp(&(&b.filename, b.disabled)));
    list
}

fn place(instance: &Path, kind: Kind, filename: &str, disabled: bool) -> PathBuf {
    let suffix = if disabled { DISABLED } else { "" };
    instance.join(kind.folder()).join(format!("{filename}{suffix}"))
}

/// Turns off the player's own mods that are not for `loader`, which Forge
/// and NeoForge would refuse to open with. Vanilla looks at none of them.
pub fn fit(instance: &Path, lock: Option<&Lock>, loader: Loader) -> Result<(), LocalError> {
    if !loader.has_mods() {
        return Ok(());
    }
    for (name, _) in own_files(instance, Kind::Mod, lock).into_iter().filter(|(_, disabled)| !disabled) {
        let fits = about(&place(instance, Kind::Mod, &name, false), Kind::Mod, false).is_none_or(|about| about.loaders.contains(&loader));
        if !fits {
            set_enabled(instance, Kind::Mod, &name, false)?;
        }
    }
    Ok(())
}

/// Copies a file of the player's into an instance of `loader`. The original stays.
pub fn add(instance: &Path, kind: Kind, loader: Loader, source: &Path) -> Result<(), LocalError> {
    let name = source.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_string();
    // "Mod.JAR" is as much a jar as any, and the game only sees it in lower case.
    let extension = kind.extension();
    let stem = name.len().checked_sub(extension.len()).filter(|&at| name.is_char_boundary(at) && name[at..].eq_ignore_ascii_case(extension));
    let Some(filename) = stem.map(|at| format!("{}{extension}", &name[..at])).filter(|name| kind.owns_name(name)) else {
        return Err(LocalError::WrongFile(name, extension));
    };
    let is_mod = kind == Kind::Mod;
    let Some(new) = about(source, kind, false).filter(|new| !is_mod || new.loaders.contains(&loader)) else {
        return Err(if is_mod { LocalError::OtherLoader(name, loader.name()) } else { LocalError::WrongFile(name, extension) });
    };

    for (there, disabled) in files(instance, kind) {
        let path = place(instance, kind, &there, disabled);
        if there.eq_ignore_ascii_case(&filename) {
            let same = sha1_file(&path).ok().is_some_and(|sha1| sha1_file(source).ok() == Some(sha1));
            return Err(if same { LocalError::AlreadyThere(filename) } else { LocalError::Taken(filename) });
        }
        // The loaders refuse to open with the same mod twice.
        if new.id.is_some() && !disabled && about(&path, kind, false).and_then(|about| about.id) == new.id {
            return Err(LocalError::AlreadyThere(new.title.unwrap_or(filename)));
        }
    }

    let target = place(instance, kind, &filename, false);
    let folder = instance.join(kind.folder());
    std::fs::create_dir_all(&folder).map_err(io_error(&folder))?;
    let part = part_path(&target);
    std::fs::copy(source, &part).and_then(|_| std::fs::rename(&part, &target)).map_err(|source| {
        let _ = std::fs::remove_file(&part);
        LocalError::Io { path: target, source }
    })
}

/// The file on disk, when there is one with that name.
fn existing(instance: &Path, kind: Kind, filename: &str, disabled: bool) -> Result<PathBuf, LocalError> {
    let path = place(instance, kind, filename, disabled);
    if kind.owns_name(filename) && path.is_file() { Ok(path) } else { Err(LocalError::Missing(filename.to_string())) }
}

pub fn set_enabled(instance: &Path, kind: Kind, filename: &str, enabled: bool) -> Result<(), LocalError> {
    let from = existing(instance, kind, filename, enabled)?;
    let to = place(instance, kind, filename, !enabled);
    if to.exists() {
        return Err(LocalError::Taken(filename.to_string()));
    }
    std::fs::rename(&from, to).map_err(io_error(&from))
}

pub fn delete(instance: &Path, kind: Kind, filename: &str, disabled: bool) -> Result<(), LocalError> {
    let path = existing(instance, kind, filename, disabled)?;
    std::fs::remove_file(&path).map_err(io_error(&path))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::mods::LockEntry;

    fn jar(path: &Path, files: &[(&str, &[u8])]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, content) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap();
    }

    const MAPA: &[u8] = b"{\"schemaVersion\":1,\"id\":\"mapa\",\"name\":\"Mapa\",\"version\":\"1.2\",\"description\":\"duas\nlinhas\"}";

    #[test]
    fn a_mod_from_the_computer_is_copied_listed_turned_off_and_deleted() {
        let temp = tempfile::tempdir().unwrap();
        let (instance, source) = (temp.path().join("i"), temp.path().join("Baixados").join("mapa.JAR"));
        jar(&source, &[("fabric.mod.json", MAPA)]);

        add(&instance, Kind::Mod, Loader::Fabric, &source).unwrap();
        assert!(source.exists(), "the original stays");
        let [file] = &list(&instance, None)[..] else { panic!("one file") };
        assert_eq!((file.title.as_str(), file.version.as_str(), file.filename.as_str(), file.disabled), ("Mapa", "1.2", "mapa.jar", false));
        assert_eq!(mods_on(&instance, None), 1);

        set_enabled(&instance, Kind::Mod, "mapa.jar", false).unwrap();
        assert!(instance.join("mods/mapa.jar.disabled").is_file() && !instance.join("mods/mapa.jar").exists());
        assert!(list(&instance, None)[0].disabled);
        assert_eq!(mods_on(&instance, None), 0);
        assert!(matches!(add(&instance, Kind::Mod, Loader::Fabric, &source), Err(LocalError::AlreadyThere(_))));

        set_enabled(&instance, Kind::Mod, "mapa.jar", true).unwrap();
        delete(&instance, Kind::Mod, "mapa.jar", false).unwrap();
        assert!(list(&instance, None).is_empty());
    }

    #[test]
    fn what_does_not_serve_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let instance = temp.path().join("i");
        let from = |name: &str, files: &[(&str, &[u8])]| {
            let path = temp.path().join(name);
            jar(&path, files);
            add(&instance, Kind::Mod, Loader::Fabric, &path)
        };
        assert!(matches!(from("mapa.zip", &[]), Err(LocalError::WrongFile(..))));
        assert!(matches!(from("forge.jar", &[("META-INF/mods.toml", b"")]), Err(LocalError::OtherLoader(_, "Fabric"))));
        from("mapa.jar", &[("fabric.mod.json", MAPA)]).unwrap();
        assert!(matches!(from("mapa-novo.jar", &[("fabric.mod.json", MAPA)]), Err(LocalError::AlreadyThere(name)) if name == "Mapa"));
        assert!(matches!(from("mapa.jar", &[("fabric.mod.json", b"{\"id\":\"outro\"}")]), Err(LocalError::Taken(_))));
        for name in ["../mapa.jar", "nada.jar", "..\\instance.json"] {
            assert!(matches!(delete(&instance, Kind::Mod, name, false), Err(LocalError::Missing(_))), "{name}");
        }
        assert_eq!(list(&instance, None).len(), 1);
    }

    #[test]
    fn each_loader_takes_its_own_mods() {
        const TOML: &[u8] = b"modLoader=\"javafml\"\n[[mods]]\n  modId = \"jei\"\nversion=\"${file.jarVersion}\"\ndisplayName='Just \"Enough\"' # x\n[[dependencies.jei]]\nmodId=\"forge\"\n";
        let temp = tempfile::tempdir().unwrap();
        let (instance, from) = (temp.path().join("i"), temp.path().join("jei.jar"));
        jar(&from, &[("META-INF/neoforge.mods.toml", TOML)]);
        assert!(matches!(add(&instance, Kind::Mod, Loader::Forge, &from), Err(LocalError::OtherLoader(_, "Forge"))));
        assert!(matches!(add(&instance, Kind::Mod, Loader::Vanilla, &from), Err(LocalError::OtherLoader(_, "Vanilla"))));
        add(&instance, Kind::Mod, Loader::NeoForge, &from).unwrap();
        let [file] = &list(&instance, None)[..] else { panic!("one file") };
        assert_eq!((file.title.as_str(), file.version.as_str()), ("Just \"Enough\"", ""));

        let mapa = temp.path().join("mapa.jar");
        jar(&mapa, &[("fabric.mod.json", MAPA), ("META-INF/mods.toml", TOML)]);
        add(&instance, Kind::Mod, Loader::Fabric, &mapa).unwrap();
        let on = || list(&instance, None).into_iter().filter(|file| !file.disabled).map(|file| file.filename).collect::<Vec<_>>();
        fit(&instance, None, Loader::Vanilla).unwrap();
        assert_eq!(on(), ["jei.jar", "mapa.jar"]);
        fit(&instance, None, Loader::Fabric).unwrap();
        assert_eq!(on(), ["mapa.jar"], "the other is turned off, not deleted");
        assert_eq!(list(&instance, None).len(), 2);
    }

    #[test]
    fn what_the_launcher_installed_is_not_the_players() {
        let temp = tempfile::tempdir().unwrap();
        jar(&temp.path().join("mods/a.jar"), &[]);
        jar(&temp.path().join("resourcepacks/t.zip"), &[]);
        let entry = LockEntry { filename: "a.jar".into(), ..LockEntry::default() };
        let lock = Lock { entries: vec![entry], ..Lock::default() };
        let names: Vec<_> = list(temp.path(), Some(&lock)).into_iter().map(|file| (file.kind, file.title)).collect();
        assert_eq!(names, [(Kind::Resourcepack, "t".to_string())]);
    }
}
