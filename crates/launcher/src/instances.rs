//! The player's instances: each one a game folder of its own, described by
//! the `instance.json` inside it.
//!
//! The list is what is on disk: a folder of `instances/` with a readable
//! `instance.json` is an instance, and nothing else is. Copying a folder
//! copies the instance, deleting it deletes the instance.

use std::{
    io,
    ops::RangeInclusive,
    path::{Component, Path, PathBuf},
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    config::{Config, read_json, write_json_atomic},
    dirs::Dirs,
    loader::Loader,
    local,
    mods::{self, Extras, Kind, Lock},
};

/// The file that makes a folder of `instances/` an instance.
pub const FILE: &str = "instance.json";
pub const FORMAT: u32 = 1;
/// The longest name an instance can have, in characters.
pub const NAME_MAX: usize = 32;
/// The memory an instance can ask for itself.
pub const MEMORY_MB: RangeInclusive<u32> = 1024..=16384;

/// Names Windows keeps for devices: no folder can be called one of them.
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2",
    "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instance {
    /// The name of its folder: what tells it apart, and it never changes.
    #[serde(skip)]
    pub id: String,
    pub format: u32,
    /// What the player calls it.
    pub name: String,
    pub minecraft: String,
    /// Left out of the file for Fabric, so that one is the file older
    /// launchers wrote.
    #[serde(default, skip_serializing_if = "Loader::is_fabric")]
    pub loader: Loader,
    /// The version of Forge or NeoForge it opened with, kept until the
    /// player looks for updates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loader_version: Option<String>,
    /// Java options of the player's own, as typed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub jvm_args: String,
    /// Memory for this instance's game. `None`: the one in the settings.
    #[serde(default)]
    pub memory_mb: Option<u32>,
    /// Modrinth projects the player put in this instance.
    #[serde(default)]
    pub extra_mods: Vec<String>,
    #[serde(default)]
    pub extra_resourcepacks: Vec<String>,
    #[serde(default)]
    pub extra_shaders: Vec<String>,
    /// Installed and turned off, by [`crate::mods::LockEntry::key`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled: Vec<String>,
    /// Completed game sessions. Active sessions are added by the UI.
    #[serde(default)]
    pub playtime_secs: u64,
    /// The last time a game opened in it.
    #[serde(default)]
    pub last_played: Option<DateTime<Utc>>,
}

impl Instance {
    pub fn new(id: String, name: String, minecraft: String) -> Instance {
        Instance {
            id,
            format: FORMAT,
            name,
            minecraft,
            loader: Loader::default(),
            loader_version: None,
            jvm_args: String::new(),
            memory_mb: None,
            extra_mods: Vec::new(),
            extra_resourcepacks: Vec::new(),
            extra_shaders: Vec::new(),
            disabled: Vec::new(),
            playtime_secs: 0,
            last_played: None,
        }
    }

    /// "Fabric 26.4".
    pub fn runs(&self) -> String {
        format!("{} {}", self.loader.name(), self.minecraft)
    }

    /// Everything the player put in this instance.
    pub fn extras(&self) -> Extras<'_> {
        Extras {
            loader: self.loader,
            mods: &self.extra_mods,
            resourcepacks: &self.extra_resourcepacks,
            shaders: &self.extra_shaders,
            disabled: &self.disabled,
        }
    }

    /// The player's list of one kind, to add to or take from.
    pub fn extras_mut(&mut self, kind: Kind) -> &mut Vec<String> {
        match kind {
            Kind::Mod => &mut self.extra_mods,
            Kind::Resourcepack => &mut self.extra_resourcepacks,
            Kind::Shader => &mut self.extra_shaders,
        }
    }

    pub fn save(&self, dirs: &Dirs) -> io::Result<()> {
        write_json_atomic(&dirs.instance(&self.id).join(FILE), self)
    }
}

#[derive(thiserror::Error, Clone, Debug, PartialEq, Eq)]
pub enum NameError {
    #[error("Dê um nome à instância.")]
    Empty,
    #[error("O nome pode ter até 32 caracteres.")]
    TooLong,
    #[error("Já existe uma instância com esse nome.")]
    Taken,
}

#[derive(thiserror::Error, Debug)]
pub enum InstanceError {
    #[error(transparent)]
    Name(#[from] NameError),
    #[error("Não achei essa instância.")]
    Missing,
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
}

/// A name that is one folder of `instances/` and nothing else: no way up,
/// no way down, no drive.
fn is_plain(id: &str) -> bool {
    !id.contains(['/', '\\', ':']) && matches!(Path::new(id).components().collect::<Vec<_>>()[..], [Component::Normal(_)])
}

/// The instance in that folder. `None` when the folder has no
/// `instance.json` this launcher can read.
pub fn load(dirs: &Dirs, id: &str) -> Option<Instance> {
    if !is_plain(id) {
        return None;
    }
    let instance: Instance = read_json(&dirs.instance(id).join(FILE))?;
    (instance.format == FORMAT).then(|| Instance { id: id.to_string(), ..instance })
}

/// Every instance on disk, in name order. A folder whose `instance.json`
/// can't be read is not one: it is left as it is and not listed.
pub fn list(dirs: &Dirs) -> Vec<Instance> {
    let Ok(folders) = std::fs::read_dir(dirs.instances()) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for folder in folders.flatten() {
        let path = folder.path();
        if !path.join(FILE).is_file() {
            continue;
        }
        let Some(id) = folder.file_name().to_str().map(str::to_string) else {
            continue;
        };
        match load(dirs, &id) {
            Some(instance) => list.push(instance),
            None => log::warn!("instância ilegível em {}; deixei como está", path.display()),
        }
    }
    list.sort_by(|a, b| (a.name.to_lowercase(), &a.id).cmp(&(b.name.to_lowercase(), &b.id)));
    list
}

/// The name as it would be kept, when it serves. `except` is the instance
/// being renamed, which may keep its own name.
pub fn check_name(name: &str, others: &[Instance], except: Option<&str>) -> Result<String, NameError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if name.chars().count() > NAME_MAX {
        return Err(NameError::TooLong);
    }
    let lower = name.to_lowercase();
    if others.iter().any(|other| Some(other.id.as_str()) != except && other.name.to_lowercase() == lower) {
        return Err(NameError::Taken);
    }
    Ok(name.to_string())
}

/// A folder name for an instance called `name`: lowercase letters, digits
/// and dashes only, so it is the same folder on every system, and one that
/// `taken` does not know yet.
pub fn folder_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut base = String::new();
    for letter in name.to_lowercase().chars() {
        if letter.is_ascii_lowercase() || letter.is_ascii_digit() {
            base.push(letter);
        } else if !base.is_empty() && !base.ends_with('-') {
            base.push('-');
        }
    }
    base.truncate(NAME_MAX);
    let base = base.trim_end_matches('-');
    let base = if base.is_empty() { "instancia" } else { base };

    let free = |candidate: &str| !RESERVED.contains(&candidate) && !taken(candidate);
    if free(base) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base}-{n}")).find(|candidate| free(candidate)).expect("there is always a next number")
}

fn io_error(path: PathBuf) -> impl FnOnce(io::Error) -> InstanceError {
    move |source| InstanceError::Io { path, source }
}

/// A new instance for that Minecraft version, in a folder of its own.
pub fn create(dirs: &Dirs, name: &str, minecraft: &str, loader: Loader) -> Result<Instance, InstanceError> {
    let name = check_name(name, &list(dirs), None)?;
    let id = folder_name(&name, |candidate| dirs.instance(candidate).exists());
    let instance = Instance { loader, ..Instance::new(id, name, minecraft.to_string()) };
    let folder = dirs.instance(&instance.id);
    std::fs::create_dir_all(&folder).map_err(io_error(folder.clone()))?;
    instance.save(dirs).map_err(io_error(folder.join(FILE)))?;
    Ok(instance)
}

/// Changes what the instance is called. Its folder stays the one it has.
pub fn rename(dirs: &Dirs, id: &str, name: &str) -> Result<Instance, InstanceError> {
    let mut instance = load(dirs, id).ok_or(InstanceError::Missing)?;
    instance.name = check_name(name, &list(dirs), Some(id))?;
    instance.save(dirs).map_err(io_error(dirs.instance(id).join(FILE)))?;
    Ok(instance)
}

/// Deletes the instance's folder, worlds and all, and nothing else: `id`
/// has to be a folder right inside `instances/` with an `instance.json`.
pub fn delete(dirs: &Dirs, id: &str) -> Result<(), InstanceError> {
    let folder = dirs.instance(id);
    if !is_plain(id) || !folder.join(FILE).is_file() {
        return Err(InstanceError::Missing);
    }
    // `instance.json` goes last: when something in the folder can't be
    // deleted (a file some program has open), what is left is still an
    // instance, listed under its name, that can be deleted again.
    let entries = std::fs::read_dir(&folder).map_err(io_error(folder.clone()))?;
    for entry in entries {
        let entry = entry.map_err(io_error(folder.clone()))?;
        if entry.file_name() != FILE {
            let path = entry.path();
            remove(&entry).map_err(io_error(path))?;
        }
    }
    std::fs::remove_dir_all(&folder).map_err(io_error(folder))
}

/// Deletes one entry of a folder, whatever it is. A link goes away alone:
/// what it points to is not the instance's.
fn remove(entry: &std::fs::DirEntry) -> io::Result<()> {
    let path = entry.path();
    let kind = entry.file_type()?;
    if kind.is_dir() {
        std::fs::remove_dir_all(path)
    } else if kind.is_symlink() {
        // On Windows a link to a folder is deleted as a folder.
        std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir(&path))
    } else {
        std::fs::remove_file(path)
    }
}

/// The instance the launcher works on: the one `wanted`, and the first of
/// the list when that one is not there.
pub fn selected<'a>(list: &'a [Instance], wanted: Option<&str>) -> Option<&'a Instance> {
    list.iter().find(|instance| Some(instance.id.as_str()) == wanted).or_else(|| list.first())
}

/// The instance a word of the terminal names: the one in that folder;
/// failing that the one called that, whatever the case; failing that the
/// first one, by name, of that Minecraft version.
pub fn find<'a>(list: &'a [Instance], word: &str) -> Option<&'a Instance> {
    let called = word.to_lowercase();
    let by_folder = list.iter().find(|instance| instance.id == word);
    let by_name = || list.iter().find(|instance| instance.name.to_lowercase() == called);
    let by_version = || list.iter().filter(|instance| instance.minecraft == word).min_by_key(|instance| (instance.name.to_lowercase(), &instance.id));
    by_folder.or_else(by_name).or_else(by_version)
}

/// The instance played most recently that is not `except`.
pub fn played_last<'a>(list: &'a [Instance], except: &str) -> Option<&'a Instance> {
    list.iter().filter(|instance| instance.id != except && instance.last_played.is_some()).max_by_key(|instance| instance.last_played)
}

/// `base`, or `base 2`, `base 3`… when instances are already called that.
pub fn free_name(base: &str, list: &[Instance]) -> String {
    let free = |name: &str| check_name(name, list, None).is_ok();
    if free(base) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base} {n}")).find(|name| free(name)).expect("there is always a next number")
}

/// The Minecraft version of a game folder from before instances: the one
/// its mods were resolved for, or the folder's own name, which was the
/// version. `None`: the folder is something else.
fn old_version(folder: &Path, name: &str) -> Option<String> {
    if let Some(lock) = Lock::load(folder).filter(|lock| !lock.mc_version.is_empty()) {
        return Some(lock.mc_version);
    }
    let is_version = name.contains(|letter: char| letter.is_ascii_digit()) && name.chars().all(|letter| letter.is_ascii_digit() || letter == '.');
    is_version.then(|| name.to_string())
}

/// Turns the game folders older launchers made, one per Minecraft version,
/// into instances, where they are: each gets an `instance.json` with the
/// mods, resource packs and shaders the player had for every version.
/// Nothing is moved. Returns the ones adopted; when no instance was
/// selected yet, the one of the version picked on the play screen is.
pub fn adopt(dirs: &Dirs, config: &mut Config) -> Vec<Instance> {
    let Ok(folders) = std::fs::read_dir(dirs.instances()) else {
        return Vec::new();
    };
    let mut candidates: Vec<(String, PathBuf)> = folders
        .flatten()
        .map(|folder| folder.path())
        .filter(|path| path.is_dir() && !path.join(FILE).exists())
        .filter_map(|path| Some((path.file_name()?.to_str()?.to_string(), path)))
        .filter(|(id, _)| is_plain(id))
        .collect();
    candidates.sort();

    let mut known = list(dirs);
    let mut adopted = Vec::new();
    for (id, path) in candidates {
        let Some(minecraft) = old_version(&path, &id) else {
            continue;
        };
        let name = free_name(&format!("Minecraft {minecraft}"), &known);
        // The game writes its options when it closes: the closest thing to
        // "played last" an old folder remembers.
        let last_played = std::fs::metadata(path.join("options.txt")).and_then(|options| options.modified()).ok().map(DateTime::<Utc>::from);
        let instance = Instance {
            extra_mods: config.extra_mods.clone(),
            extra_resourcepacks: config.extra_resourcepacks.clone(),
            extra_shaders: config.extra_shaders.clone(),
            last_played,
            ..Instance::new(id, name, minecraft)
        };
        if let Err(error) = instance.save(dirs) {
            log::warn!("não consegui adotar a pasta {}: {error}", path.display());
            continue;
        }
        known.push(instance.clone());
        adopted.push(instance);
    }

    if config.selected_instance.is_none() && !adopted.is_empty() {
        let all = list(dirs);
        let pick = adopted.iter().find(|instance| Some(&instance.minecraft) == config.version.as_ref()).or_else(|| all.first());
        config.selected_instance = pick.map(|instance| instance.id.clone());
    }
    adopted
}

/// Hands every instance what the pack of older launchers had put in it: see
/// [`mods::keep_pack_mods`]. Returns the ids of the ones that changed.
pub fn leave_pack(dirs: &Dirs) -> Vec<String> {
    let mut changed = Vec::new();
    for mut instance in list(dirs) {
        let folder = dirs.instance(&instance.id);
        let Some(mut lock) = Lock::load(&folder) else { continue };
        if !mods::keep_pack_mods(&mut instance, &mut lock) {
            continue;
        }
        // The lock goes last: it is what says there is still something to do.
        if let Err(error) = instance.save(dirs).and_then(|()| lock.save(&folder)) {
            log::warn!("não consegui passar os mods do pack para {}: {error}", instance.name);
            continue;
        }
        changed.push(instance.id);
    }
    changed
}

/// A world of an instance: a folder of its `saves/`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct World {
    pub folder: String,
    /// The name the player gave it; the folder's when the game's file does not say.
    pub name: String,
    /// When it was last played or, where that is not written, when the
    /// folder last changed.
    pub modified: Option<std::time::SystemTime>,
    /// The game can open it: it has the file that makes a folder a world.
    pub playable: bool,
    /// The picture the game took of it, [`crate::icons::SIDE`] pixels a side.
    pub icon: Option<Vec<u8>>,
}

const LEVEL: &str = "level.dat";
/// More than any `level.dat` or world picture has.
const MAX_WORLD_FILE: u64 = 16 * 1024 * 1024;

fn world_folders(dirs: &Dirs, id: &str) -> Vec<std::fs::DirEntry> {
    if !is_plain(id) {
        return Vec::new();
    }
    let Ok(folders) = std::fs::read_dir(dirs.instance(id).join("saves")) else {
        return Vec::new();
    };
    folders.flatten().filter(|folder| folder.path().is_dir()).collect()
}

/// True when the game can open that folder of the instance's `saves/`.
pub fn has_world(dirs: &Dirs, id: &str, folder: &str) -> bool {
    is_plain(id) && is_plain(folder) && dirs.instance(id).join("saves").join(folder).join(LEVEL).is_file()
}

/// The name and the last time played that the game wrote in a world.
fn read_level(path: &Path) -> Option<(Option<String>, Option<std::time::SystemTime>)> {
    use std::io::Read;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).ok()?).take(MAX_WORLD_FILE).read_to_end(&mut bytes).ok()?;
    let level = nbt::decode::read_named(&mut bytes.as_slice()).ok()?;
    let root = level.as_compound()?;
    let data = root.find_compound("Data")?;
    let name = data.find_string("LevelName").map(|name| name.trim().to_string()).filter(|name| !name.is_empty());
    let played = data.find_long("LastPlayed").and_then(|&played| u64::try_from(played).ok()).filter(|&played| played > 0);
    let played = played.and_then(|played| std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_millis(played)));
    Some((name, played))
}

fn read_picture(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_WORLD_FILE).read_to_end(&mut bytes).ok()?;
    crate::icons::icon_from_image(&bytes)
}

/// The instance's worlds, the one played last first.
pub fn worlds(dirs: &Dirs, id: &str) -> Vec<World> {
    let mut worlds: Vec<World> = world_folders(dirs, id)
        .into_iter()
        .map(|entry| {
            let (path, folder) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
            let (name, played) = read_level(&path.join(LEVEL)).unwrap_or_default();
            World {
                name: name.unwrap_or_else(|| folder.clone()),
                modified: played.or_else(|| entry.metadata().and_then(|metadata| metadata.modified()).ok()),
                playable: has_world(dirs, id, &folder),
                icon: read_picture(&path.join("icon.png")),
                folder,
            }
        })
        .collect();
    worlds.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    worlds
}

/// How many screenshots the instance keeps.
pub fn screenshots(dirs: &Dirs, id: &str) -> usize {
    if !is_plain(id) {
        return 0;
    }
    let Ok(files) = std::fs::read_dir(dirs.instance(id).join("screenshots")) else {
        return 0;
    };
    files.flatten().filter(|file| file.path().is_file()).count()
}

/// An instance and what its row in the list says about its folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub instance: Instance,
    /// Mods that are on in it. `None`: nothing was installed yet.
    pub mods: Option<usize>,
    pub worlds: usize,
}

/// [`list`], with what each folder holds.
pub fn listed(dirs: &Dirs) -> Vec<Listed> {
    let describe = |instance: Instance| {
        let folder = dirs.instance(&instance.id);
        let lock = Lock::load(&folder);
        let own = local::mods_on(&folder, lock.as_ref());
        let installed = lock.map(|lock| lock.of(Kind::Mod).filter(|entry| !entry.disabled).count());
        let mods = if own > 0 { Some(installed.unwrap_or(0) + own) } else { installed };
        let worlds = world_folders(dirs, &instance.id).len();
        Listed { instance, mods, worlds }
    };
    list(dirs).into_iter().map(describe).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::LockEntry;
    use crate::{config::Config, http, install::no_progress, mods::Lock};

    fn dirs() -> (tempfile::TempDir, Dirs) {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().join("launcher"));
        (temp, dirs)
    }

    /// Writes an instance straight to disk, as a copied folder would be.
    fn put(dirs: &Dirs, id: &str, name: &str, minecraft: &str) -> Instance {
        let instance = Instance::new(id.into(), name.into(), minecraft.into());
        instance.save(dirs).unwrap();
        instance
    }

    /// Every file under the data folder with what is in it.
    fn snapshot(dirs: &Dirs) -> Vec<(PathBuf, Vec<u8>)> {
        fn walk(folder: &Path, found: &mut Vec<(PathBuf, Vec<u8>)>) {
            let Ok(entries) = std::fs::read_dir(folder) else { return };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    found.push((path.clone(), Vec::new()));
                    walk(&path, found);
                } else {
                    let content = std::fs::read(&path).unwrap();
                    found.push((path, content));
                }
            }
        }
        let mut found = Vec::new();
        walk(&dirs.root, &mut found);
        found.sort();
        found
    }

    #[test]
    fn a_created_instance_is_listed_and_read_back() {
        let (_temp, dirs) = dirs();
        let created = create(&dirs, "Sobrevivência com amigos", "1.21.11", Loader::Fabric).unwrap();

        assert_eq!(created.id, "sobreviv-ncia-com-amigos");
        assert_eq!((created.format, created.name.as_str(), created.minecraft.as_str()), (FORMAT, "Sobrevivência com amigos", "1.21.11"));
        assert_eq!((created.memory_mb, created.last_played), (None, None));
        assert!(Kind::ALL.iter().all(|kind| created.extras().of(*kind).is_empty()));
        assert!(dirs.instance(&created.id).join(FILE).is_file());
        assert_eq!(list(&dirs), [created.clone()]);
        assert_eq!(load(&dirs, &created.id), Some(created));
    }

    #[test]
    fn folder_names_are_safe_and_unique() {
        let free = |_: &str| false;
        assert_eq!(folder_name("Com Amigos", free), "com-amigos");
        assert_eq!(folder_name("CON", free), "con-2");
        assert_eq!(folder_name("lpt1", free), "lpt1-2");
        assert_eq!(folder_name("..", free), "instancia");
        assert_eq!(folder_name("a/b", free), "a-b");
        assert_eq!(folder_name("a\\..\\b", free), "a-b");
        assert_eq!(folder_name("  x  ", free), "x");
        assert_eq!(folder_name("🙂🙂", free), "instancia");
        assert_eq!(folder_name(&"a".repeat(40), free), "a".repeat(32));
        assert_eq!(folder_name(&format!("{} b", "a".repeat(31)), free), "a".repeat(31), "no dash left at the cut");
        assert_eq!(folder_name("x", |name| name == "x"), "x-2");
        assert_eq!(folder_name("x", |name| name == "x" || name == "x-2"), "x-3");
    }

    #[test]
    fn a_second_instance_with_a_name_that_gives_the_same_folder_gets_another_one() {
        let (_temp, dirs) = dirs();
        let first = create(&dirs, "Mods!", "1.21.11", Loader::Fabric).unwrap();
        let second = create(&dirs, "Mods?", "1.21.11", Loader::Fabric).unwrap();
        assert_eq!((first.id.as_str(), second.id.as_str()), ("mods", "mods-2"));
    }

    #[test]
    fn names_are_checked() {
        let others = [Instance::new("com-amigos".into(), "Com Amigos".into(), "1.21.11".into())];
        assert_eq!(check_name("", &others, None), Err(NameError::Empty));
        assert_eq!(check_name("   ", &others, None), Err(NameError::Empty));
        assert_eq!(check_name(&"é".repeat(33), &others, None), Err(NameError::TooLong));
        assert_eq!(check_name(&"é".repeat(32), &others, None), Ok("é".repeat(32)));
        assert_eq!(check_name("com amigos", &others, None), Err(NameError::Taken));
        assert_eq!(check_name("com amigos", &others, Some("com-amigos")), Ok("com amigos".to_string()));
        assert_eq!(check_name("  Mods  ", &others, None), Ok("Mods".to_string()));
    }

    #[test]
    fn a_name_that_does_not_serve_creates_nothing() {
        let (_temp, dirs) = dirs();
        create(&dirs, "Com Amigos", "1.21.11", Loader::Fabric).unwrap();
        let before = snapshot(&dirs);
        assert!(matches!(create(&dirs, " com amigos ", "26.4", Loader::Fabric), Err(InstanceError::Name(NameError::Taken))));
        assert!(matches!(create(&dirs, "", "26.4", Loader::Fabric), Err(InstanceError::Name(NameError::Empty))));
        assert_eq!(snapshot(&dirs), before);
    }

    #[test]
    fn an_unreadable_instance_is_left_alone_and_not_listed() {
        let (_temp, dirs) = dirs();
        let write = |id: &str, text: &str| {
            std::fs::create_dir_all(dirs.instance(id)).unwrap();
            std::fs::write(dirs.instance(id).join(FILE), text).unwrap();
        };
        write("a", "{");
        write("b", r#"{"format": 2, "name": "Do futuro", "minecraft": "1.21.11"}"#);
        write("e", r#"{"format": 1, "minecraft": "1.21.11"}"#);
        std::fs::create_dir_all(dirs.instance("c")).unwrap();
        std::fs::write(dirs.instances().join("solto.txt"), "não é pasta").unwrap();
        let good = put(&dirs, "d", "Boa", "1.21.11");
        let before = snapshot(&dirs);

        assert_eq!(list(&dirs), [good]);
        assert_eq!(load(&dirs, "a"), None);
        assert_eq!(load(&dirs, "b"), None);
        assert_eq!(snapshot(&dirs), before, "nothing was touched");
    }

    #[test]
    fn the_list_is_in_name_order_whatever_the_case() {
        let (_temp, dirs) = dirs();
        put(&dirs, "z", "alfa", "1.21.11");
        put(&dirs, "a", "Zeta", "1.21.11");
        put(&dirs, "m", "Beta", "1.21.11");
        let names: Vec<String> = list(&dirs).into_iter().map(|instance| instance.name).collect();
        assert_eq!(names, ["alfa", "Beta", "Zeta"]);
        assert!(list(&Dirs::at(dirs.root.join("nowhere"))).is_empty());
    }

    #[test]
    fn two_folders_with_the_same_name_are_both_listed() {
        let (_temp, dirs) = dirs();
        put(&dirs, "y", "Igual", "26.4");
        put(&dirs, "x", "Igual", "1.21.11");
        let listed = list(&dirs);
        assert_eq!(listed.iter().map(|instance| instance.id.as_str()).collect::<Vec<_>>(), ["x", "y"]);
        assert_eq!(selected(&listed, Some("y")).unwrap().minecraft, "26.4");

        // Each is renamed and deleted by its folder, not by its name.
        assert_eq!(rename(&dirs, "y", "Outra").unwrap().id, "y");
        assert_eq!(load(&dirs, "x").unwrap().name, "Igual");
        delete(&dirs, "x").unwrap();
        assert_eq!(list(&dirs).iter().map(|instance| instance.id.as_str()).collect::<Vec<_>>(), ["y"]);
    }

    #[test]
    fn renaming_keeps_the_folder() {
        let (_temp, dirs) = dirs();
        let mut first = create(&dirs, "Primeira", "1.21.11", Loader::Fabric).unwrap();
        first.extra_mods.push("sodium".into());
        first.save(&dirs).unwrap();
        create(&dirs, "Segunda", "26.4", Loader::Fabric).unwrap();

        let renamed = rename(&dirs, "primeira", "  Outro nome ").unwrap();
        assert_eq!((renamed.id.as_str(), renamed.name.as_str()), ("primeira", "Outro nome"));
        assert_eq!(renamed.extra_mods, ["sodium"], "the rest of the file stays");
        assert_eq!(load(&dirs, "primeira"), Some(renamed));
        assert!(!dirs.instance("outro-nome").exists());

        assert!(matches!(rename(&dirs, "primeira", "segunda"), Err(InstanceError::Name(NameError::Taken))));
        assert!(matches!(rename(&dirs, "primeira", "outro NOME"), Ok(instance) if instance.name == "outro NOME"));
        assert!(matches!(rename(&dirs, "sumiu", "X"), Err(InstanceError::Missing)));
    }

    #[test]
    fn deleting_takes_only_that_folder() {
        let (_temp, dirs) = dirs();
        for id in ["a", "b"] {
            put(&dirs, id, id, "1.21.11");
            std::fs::create_dir_all(dirs.instance(id).join("saves").join("mundo")).unwrap();
            std::fs::write(dirs.instance(id).join("saves").join("mundo").join("level.dat"), "x").unwrap();
        }
        std::fs::write(dirs.config_file(), "{}").unwrap();

        delete(&dirs, "a").unwrap();

        assert!(!dirs.instance("a").exists());
        assert!(dirs.instance("b").join("saves").join("mundo").join("level.dat").is_file());
        assert!(dirs.config_file().is_file());
    }

    #[test]
    fn a_crooked_delete_is_refused() {
        let (_temp, dirs) = dirs();
        put(&dirs, "a", "A", "1.21.11");
        put(&dirs, "b", "B", "1.21.11");
        std::fs::create_dir_all(dirs.instance("sem-arquivo").join("saves")).unwrap();
        std::fs::write(dirs.config_file(), "{}").unwrap();
        // A folder outside `instances/` that looks like an instance.
        std::fs::create_dir_all(dirs.root.join("fora")).unwrap();
        std::fs::write(dirs.root.join("fora").join(FILE), "{}").unwrap();
        let before = snapshot(&dirs);

        for id in ["..", ".", "", "a/../b", "a\\..\\b", "../fora", "..\\fora", "a/", "C:", "nao-existe", "sem-arquivo"] {
            assert!(matches!(delete(&dirs, id), Err(InstanceError::Missing)), "{id:?} was not refused");
        }
        assert_eq!(snapshot(&dirs), before, "nothing left the disk");
    }

    /// On Windows a file some program has open can't be deleted.
    #[cfg(windows)]
    #[test]
    fn a_delete_that_stops_half_way_leaves_an_instance_to_try_again() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_temp, dirs) = dirs();
        let instance = put(&dirs, "teste", "Teste", "1.21.11");
        let folder = dirs.instance("teste");
        for (part, file) in [("config", "a.toml"), ("mods", "a.jar"), ("saves/Mundo", "level.dat")] {
            std::fs::create_dir_all(folder.join(part)).unwrap();
            std::fs::write(folder.join(part).join(file), "x").unwrap();
        }
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(folder.join("mods").join("a.jar")).unwrap();

        assert!(matches!(delete(&dirs, "teste"), Err(InstanceError::Io { .. })));
        assert_eq!(load(&dirs, "teste"), Some(instance), "still an instance, under its name");
        assert!(folder.join("mods").join("a.jar").is_file());

        drop(held);
        delete(&dirs, "teste").unwrap();
        assert!(!folder.exists());
    }

    #[test]
    fn the_selected_one_falls_back_to_the_first() {
        let list = [Instance::new("a".into(), "A".into(), "1.21.11".into()), Instance::new("b".into(), "B".into(), "26.4".into())];
        assert_eq!(selected(&list, Some("b")).unwrap().id, "b");
        assert_eq!(selected(&list, Some("sumiu")).unwrap().id, "a");
        assert_eq!(selected(&list, None).unwrap().id, "a");
        assert_eq!(selected(&[], Some("a")), None);
    }

    #[test]
    fn played_last_ignores_the_instance_itself_and_the_never_played() {
        let at = |day: u32| Some(chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2026, 12, day, 12, 0, 0).unwrap());
        let instance = |id: &str, played| Instance { last_played: played, ..Instance::new(id.into(), id.into(), "1.21.11".into()) };
        let list = [instance("a", at(1)), instance("b", at(3)), instance("c", None), instance("d", at(2))];
        assert_eq!(played_last(&list, "a").unwrap().id, "b");
        assert_eq!(played_last(&list, "b").unwrap().id, "d");
        assert_eq!(played_last(&list[2..3], "x"), None);
    }

    #[test]
    fn each_kind_has_its_own_list() {
        let mut instance = Instance::new("a".into(), "A".into(), "1.21.11".into());
        instance.extras_mut(Kind::Mod).push("sodium".into());
        instance.extras_mut(Kind::Resourcepack).push("faithful".into());
        instance.extras_mut(Kind::Shader).push("bsl".into());
        assert_eq!((instance.extra_mods.as_slice(), instance.extra_resourcepacks.as_slice()), (&["sodium".to_string()][..], &["faithful".to_string()][..]));
        assert_eq!(instance.extras().of(Kind::Shader), ["bsl"]);
    }

    #[test]
    fn the_file_holds_what_the_design_says() {
        let (_temp, dirs) = dirs();
        put(&dirs, "a", "A", "1.21.11");
        let value: serde_json::Value = serde_json::from_slice(&std::fs::read(dirs.instance("a").join(FILE)).unwrap()).unwrap();
        let mut keys: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["extra_mods", "extra_resourcepacks", "extra_shaders", "format", "last_played", "memory_mb", "minecraft", "name", "playtime_secs"]);
        assert_eq!(value["playtime_secs"], 0);
        assert_eq!(value["format"], 1);
    }

    /// A game folder as launchers before instances left it: named by its
    /// version, with what the launcher resolved and what the player made.
    fn old_folder(dirs: &Dirs, folder: &str, locked: Option<&str>) {
        let path = dirs.instance(folder);
        std::fs::create_dir_all(path.join("saves").join("mundo")).unwrap();
        std::fs::write(path.join("saves").join("mundo").join("level.dat"), "mundo").unwrap();
        std::fs::write(path.join("options.txt"), "fov:90").unwrap();
        if let Some(mc_version) = locked {
            Lock { mc_version: mc_version.into(), ..Lock::default() }.save(&path).unwrap();
        }
    }

    fn old_config() -> Config {
        Config {
            version: Some("26.4".into()),
            extra_mods: vec!["sodium".into()],
            extra_shaders: vec!["bsl".into()],
            ..Config::default()
        }
    }

    #[test]
    fn old_version_folders_become_instances_with_the_players_extras() {
        let (_temp, dirs) = dirs();
        old_folder(&dirs, "1.21.11", Some("1.21.11"));
        std::fs::create_dir_all(dirs.instance("26.4")).unwrap();
        let mut config = old_config();

        let adopted = adopt(&dirs, &mut config);

        let seen: Vec<(&str, &str, &str)> = adopted.iter().map(|i| (i.id.as_str(), i.name.as_str(), i.minecraft.as_str())).collect();
        assert_eq!(seen, [("1.21.11", "Minecraft 1.21.11", "1.21.11"), ("26.4", "Minecraft 26.4", "26.4")]);
        for instance in &adopted {
            assert_eq!((instance.extra_mods.as_slice(), instance.extra_shaders.as_slice()), (&["sodium".to_string()][..], &["bsl".to_string()][..]));
            assert!(instance.extra_resourcepacks.is_empty());
        }
        assert_eq!(list(&dirs), adopted);
        assert_eq!(config.selected_instance.as_deref(), Some("26.4"), "the version that was picked on the play screen");
        let old = dirs.instance("1.21.11");
        assert_eq!(std::fs::read_to_string(old.join("saves").join("mundo").join("level.dat")).unwrap(), "mundo");
        assert_eq!(std::fs::read_to_string(old.join("options.txt")).unwrap(), "fov:90");
        assert!(Lock::load(&old).is_some());
    }

    #[test]
    fn an_adopted_folder_was_played_when_its_options_were_last_written() {
        let (_temp, dirs) = dirs();
        old_folder(&dirs, "1.21.11", Some("1.21.11"));
        std::fs::create_dir_all(dirs.instance("26.4")).unwrap();
        let adopted = adopt(&dirs, &mut old_config());
        assert!(adopted[0].last_played.is_some());
        assert_eq!(adopted[1].last_played, None, "no options.txt: never played");
        assert_eq!(played_last(&adopted, "26.4").unwrap().id, "1.21.11");
    }

    #[test]
    fn without_the_picked_version_the_first_one_is_selected() {
        let (_temp, dirs) = dirs();
        old_folder(&dirs, "26.4.1", None);
        old_folder(&dirs, "1.21.11", None);
        let mut config = Config { version: Some("26.4".into()), ..Config::default() };
        adopt(&dirs, &mut config);
        assert_eq!(config.selected_instance.as_deref(), Some("1.21.11"), "the first of the list");

        // No version picked: the first one too.
        let (_temp, dirs) = self::dirs();
        old_folder(&dirs, "26.4.1", None);
        old_folder(&dirs, "1.21.11", None);
        old_folder(&dirs, "1.20.1", None);
        let mut config = Config::default();
        adopt(&dirs, &mut config);
        assert_eq!(config.selected_instance.as_deref(), Some("1.20.1"));
    }

    #[test]
    fn adopting_twice_changes_nothing() {
        let (_temp, dirs) = dirs();
        old_folder(&dirs, "1.21.11", Some("1.21.11"));
        old_folder(&dirs, "26.4", None);
        let mut config = old_config();
        adopt(&dirs, &mut config);
        config.selected_instance = Some("1.21.11".into());
        let before = snapshot(&dirs);

        assert!(adopt(&dirs, &mut config).is_empty());

        assert_eq!(snapshot(&dirs), before);
        assert_eq!(config.selected_instance.as_deref(), Some("1.21.11"), "the player's choice stands");
    }

    #[test]
    fn a_selection_is_never_replaced_by_adopting() {
        let (_temp, dirs) = dirs();
        put(&dirs, "minha", "Minha", "1.20.1");
        old_folder(&dirs, "26.4", None);
        let mut config = Config { selected_instance: Some("minha".into()), ..old_config() };
        assert_eq!(adopt(&dirs, &mut config).len(), 1);
        assert_eq!(config.selected_instance.as_deref(), Some("minha"));
    }

    #[test]
    fn a_folder_that_is_not_a_version_is_ignored() {
        let (_temp, dirs) = dirs();
        old_folder(&dirs, "backup", None);
        old_folder(&dirs, "v1.21", None);
        old_folder(&dirs, "velha", Some("1.20.1"));
        std::fs::write(dirs.instances().join("1.21.11"), "um arquivo, não uma pasta").unwrap();

        let adopted = adopt(&dirs, &mut Config::default());

        assert_eq!(adopted.iter().map(|i| (i.id.as_str(), i.minecraft.as_str())).collect::<Vec<_>>(), [("velha", "1.20.1")]);
        assert!(!dirs.instance("backup").join(FILE).exists());
        assert!(!dirs.instance("v1.21").join(FILE).exists());
    }

    #[test]
    fn the_lock_decides_the_version_when_it_disagrees_with_the_folder() {
        let (_temp, dirs) = dirs();
        old_folder(&dirs, "1.21.11", Some("26.4"));
        let adopted = adopt(&dirs, &mut Config::default());
        assert_eq!((adopted[0].id.as_str(), adopted[0].minecraft.as_str(), adopted[0].name.as_str()), ("1.21.11", "26.4", "Minecraft 26.4"));
    }

    #[test]
    fn adopted_folders_of_the_same_version_get_different_names() {
        let (_temp, dirs) = dirs();
        put(&dirs, "minha", "Minecraft 26.4", "26.4");
        old_folder(&dirs, "26.4", None);
        old_folder(&dirs, "copia", Some("26.4"));
        let adopted = adopt(&dirs, &mut Config::default());
        assert_eq!(adopted.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Minecraft 26.4 2", "Minecraft 26.4 3"]);
    }

    fn entry(kind: Kind, project: &str) -> crate::mods::LockEntry {
        crate::mods::LockEntry {
            project_id: project.into(),
            title: project.into(),
            version_id: "v1".into(),
            version_number: "1.0".into(),
            filename: format!("{project}.jar"),
            sha1: "0".repeat(40),
            url: format!("https://cdn.modrinth.com/{project}.jar"),
            kind,
            ..LockEntry::default()
        }
    }

    /// An instance as launchers up to 0.7 left it: one mod of the pack's from
    /// Modrinth, one it hosted itself, the server it added, and a world.
    fn with_the_pack(dirs: &Dirs) -> PathBuf {
        put(dirs, "a", "A", "1.21.11");
        let folder = dirs.instance("a");
        std::fs::create_dir_all(folder.join("mods")).unwrap();
        std::fs::create_dir_all(folder.join("saves").join("m")).unwrap();
        for file in ["mods/voz.jar", "mods/screen-0.5.0.jar", "servers.dat", "saves/m/level.dat"] {
            std::fs::write(folder.join(file), file).unwrap();
        }
        let of_pack = |project: &str, title: &str, file: &str| LockEntry {
            filename: file.into(),
            title: title.into(),
            sha1: http::sha1_bytes(format!("mods/{file}").as_bytes()),
            from_pack: true,
            ..entry(Kind::Mod, project)
        };
        let voice = LockEntry { slug: Some("simple-voice-chat".into()), ..of_pack("9eGKb6K1", "Simple Voice Chat", "voz.jar") };
        let entries = vec![voice, of_pack("url:screen-0.5.0.jar", "Screen", "screen-0.5.0.jar")];
        let inputs = vec!["pack:simple-voice-chat".into(), "pack-url:screen-0.5.0.jar@0123".into()];
        Lock { mc_version: "1.21.11".into(), inputs, entries, ..Lock::default() }.save(&folder).unwrap();
        folder
    }

    #[test]
    fn leaving_the_pack_touches_no_file_of_the_game() {
        let (_temp, dirs) = dirs();
        let folder = with_the_pack(&dirs);
        put(&dirs, "b", "B", "1.21.11");

        assert_eq!(leave_pack(&dirs), ["a"]);

        assert_eq!(load(&dirs, "a").unwrap().extra_mods, ["9eGKb6K1"]);
        assert_eq!(Lock::load(&folder).unwrap().entries.len(), 1);
        for file in ["mods/voz.jar", "mods/screen-0.5.0.jar", "servers.dat", "saves/m/level.dat"] {
            assert_eq!(std::fs::read_to_string(folder.join(file)).unwrap(), file);
        }
        let before = snapshot(&dirs);
        assert!(leave_pack(&dirs).is_empty());
        assert_eq!(snapshot(&dirs), before);
    }

    #[tokio::test]
    async fn playing_again_after_the_pack_left_asks_nobody() {
        let (_temp, dirs) = dirs();
        let folder = with_the_pack(&dirs);
        leave_pack(&dirs);
        // Nothing answers on port 1: whoever asks anything gets an error.
        let offline = reqwest::Client::builder().proxy(reqwest::Proxy::all("http://127.0.0.1:1").unwrap()).build().unwrap();

        let instance = load(&dirs, "a").unwrap();
        let lock = mods::sync(&offline, &folder, instance.extras(), "1.21.11", false, &no_progress()).await.unwrap();

        assert_eq!(lock.entries.len(), 1);
        let mut mods: Vec<_> = std::fs::read_dir(folder.join("mods")).unwrap().map(|file| file.unwrap().file_name()).collect();
        mods.sort();
        assert_eq!(mods, ["screen-0.5.0.jar", "voz.jar"]);
    }

    #[test]
    fn worlds_are_the_folders_of_saves_newest_first() {
        let (_temp, dirs) = dirs();
        put(&dirs, "a", "A", "1.21.11");
        assert!(worlds(&dirs, "a").is_empty(), "no saves folder yet");
        let saves = dirs.instance("a").join("saves");
        std::fs::create_dir_all(saves.join("Antigo")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(60));
        std::fs::create_dir_all(saves.join("Novo")).unwrap();
        std::fs::write(saves.join("nota.txt"), "não é um mundo").unwrap();

        let found = worlds(&dirs, "a");

        assert_eq!(found.iter().map(|world| world.name.as_str()).collect::<Vec<_>>(), ["Novo", "Antigo"]);
        assert!(found.iter().all(|world| world.modified.is_some()));
        assert!(!found.iter().any(|world| world.playable), "a folder without the game's file is no world to open");
    }

    #[test]
    fn a_world_says_its_name_when_it_was_played_and_its_picture() {
        use std::io::Write;
        let (_temp, dirs) = dirs();
        put(&dirs, "a", "A", "1.21.11");
        let saves = dirs.instance("a").join("saves");
        for (folder, name, played) in [("New World", "Vila do João", 1_700_000_000_000), ("New World (1)", "Outra", 1_800_000_000_000)] {
            std::fs::create_dir_all(saves.join(folder)).unwrap();
            let mut level = nbt::NBT::new();
            let mut root = level.as_compound_mut().unwrap();
            let mut data = root.create_compound("Data");
            data.insert_string("LevelName", name.into());
            data.insert_long("LastPlayed", played);
            let file = std::fs::File::create(saves.join(folder).join("level.dat")).unwrap();
            let mut file = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
            file.write_all(&nbt::encode::write_named(&level)).unwrap();
            file.finish().unwrap();
        }
        image::RgbaImage::from_pixel(64, 64, image::Rgba([1, 2, 3, 255])).save(saves.join("New World").join("icon.png")).unwrap();
        // One the game wrote badly is still there, by its folder.
        std::fs::create_dir_all(saves.join("Quebrado")).unwrap();
        std::fs::write(saves.join("Quebrado").join("level.dat"), "lixo").unwrap();

        let found = worlds(&dirs, "a");
        let by = |folder: &str| found.iter().find(|world| world.folder == folder).expect("the world");

        assert_eq!(by("New World").name, "Vila do João");
        assert_eq!(by("New World").modified, Some(std::time::UNIX_EPOCH + std::time::Duration::from_millis(1_700_000_000_000)));
        assert_eq!(by("New World").icon.as_ref().map(|pixels| pixels[..4].to_vec()), Some(vec![1, 2, 3, 255]));
        assert_eq!(by("New World (1)").icon, None);
        assert_eq!(by("Quebrado").name, "Quebrado");
        let order: Vec<_> = found.iter().map(|world| world.folder.as_str()).filter(|folder| *folder != "Quebrado").collect();
        assert_eq!(order, ["New World (1)", "New World"], "the one played last first");

        assert!(has_world(&dirs, "a", "New World"));
        for folder in ["Sumiu", "..", "../saves/New World", ""] {
            assert!(!has_world(&dirs, "a", folder), "{folder}");
        }
    }

    #[test]
    fn screenshots_are_counted() {
        let (_temp, dirs) = dirs();
        put(&dirs, "a", "A", "1.21.11");
        assert_eq!(screenshots(&dirs, "a"), 0);
        let folder = dirs.instance("a").join("screenshots");
        std::fs::create_dir_all(folder.join("uma-pasta")).unwrap();
        std::fs::write(folder.join("2026-12-20_10.00.00.png"), "x").unwrap();
        std::fs::write(folder.join("2026-12-20_10.00.01.png"), "x").unwrap();
        assert_eq!(screenshots(&dirs, "a"), 2);
    }

    #[test]
    fn a_crooked_id_has_no_worlds() {
        let (_temp, dirs) = dirs();
        std::fs::create_dir_all(dirs.root.join("saves").join("fora")).unwrap();
        std::fs::create_dir_all(dirs.root.join("screenshots")).unwrap();
        std::fs::write(dirs.root.join("screenshots").join("fora.png"), "x").unwrap();
        std::fs::create_dir_all(dirs.instances()).unwrap();
        assert!(worlds(&dirs, "..").is_empty());
        assert_eq!(screenshots(&dirs, ".."), 0);
    }

    #[test]
    fn listed_counts_mods_and_worlds() {
        let (_temp, dirs) = dirs();
        let played = put(&dirs, "a", "Jogada", "1.21.11");
        let fresh = put(&dirs, "b", "Nova", "26.4");
        let lock = Lock {
            mc_version: "1.21.11".into(),
            entries: vec![entry(Kind::Mod, "sodium"), entry(Kind::Mod, "iris"), entry(Kind::Resourcepack, "faithful")],
            ..Lock::default()
        };
        lock.save(&dirs.instance("a")).unwrap();
        for world in ["um", "dois"] {
            std::fs::create_dir_all(dirs.instance("a").join("saves").join(world)).unwrap();
        }

        assert_eq!(
            listed(&dirs),
            [Listed { instance: played, mods: Some(2), worlds: 2 }, Listed { instance: fresh, mods: None, worlds: 0 }]
        );
    }

    #[test]
    fn find_looks_at_the_folder_then_the_name_then_the_version() {
        let new = |id: &str, name: &str, minecraft: &str| Instance::new(id.into(), name.into(), minecraft.into());
        let list = [
            new("1.21.11", "Minecraft 1.21.11", "1.21.11"),
            new("sobrevivencia", "Com Amigos", "1.21.11"),
            new("zebra", "Zebra", "26.4"),
            new("criativo", "abelha", "26.4"),
            // Called like another one's folder: the folder is looked at first.
            new("outra", "zebra", "1.20.1"),
        ];
        let found = |word: &str| find(&list, word).map(|instance| instance.id.as_str());
        assert_eq!(found("1.21.11"), Some("1.21.11"), "a folder, before any instance of that version");
        assert_eq!(found("com amigos"), Some("sobrevivencia"), "a name, whatever the case");
        assert_eq!(found("zebra"), Some("zebra"));
        assert_eq!(found("ZEBRA"), Some("zebra"), "the first of two with one name, as the list has them");
        assert_eq!(found("26.4"), Some("criativo"), "the first by name of that Minecraft version");
        assert_eq!(found("1.20.1"), Some("outra"));
        assert_eq!(found("nada"), None);
        assert_eq!(found(""), None);
    }
}
