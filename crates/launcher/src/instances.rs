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
    config::{read_json, write_json_atomic},
    dirs::Dirs,
    mods::{Extras, Kind},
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
            memory_mb: None,
            extra_mods: Vec::new(),
            extra_resourcepacks: Vec::new(),
            extra_shaders: Vec::new(),
            last_played: None,
        }
    }

    /// Everything the player put in this instance.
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
pub fn create(dirs: &Dirs, name: &str, minecraft: &str) -> Result<Instance, InstanceError> {
    let name = check_name(name, &list(dirs), None)?;
    let id = folder_name(&name, |candidate| dirs.instance(candidate).exists());
    let instance = Instance::new(id, name, minecraft.to_string());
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
    std::fs::remove_dir_all(&folder).map_err(io_error(folder))
}

/// The instance the launcher works on: the one `wanted`, and the first of
/// the list when that one is not there.
pub fn selected<'a>(list: &'a [Instance], wanted: Option<&str>) -> Option<&'a Instance> {
    list.iter().find(|instance| Some(instance.id.as_str()) == wanted).or_else(|| list.first())
}

/// The instance played most recently that is not `except`.
pub fn played_last<'a>(list: &'a [Instance], except: &str) -> Option<&'a Instance> {
    list.iter().filter(|instance| instance.id != except && instance.last_played.is_some()).max_by_key(|instance| instance.last_played)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let created = create(&dirs, "Sobrevivência com amigos", "1.21.11").unwrap();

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
        assert_eq!(folder_name("Rede Screen", free), "rede-screen");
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
        let first = create(&dirs, "Mods!", "1.21.11").unwrap();
        let second = create(&dirs, "Mods?", "1.21.11").unwrap();
        assert_eq!((first.id.as_str(), second.id.as_str()), ("mods", "mods-2"));
    }

    #[test]
    fn names_are_checked() {
        let others = [Instance::new("rede-screen".into(), "Rede Screen".into(), "1.21.11".into())];
        assert_eq!(check_name("", &others, None), Err(NameError::Empty));
        assert_eq!(check_name("   ", &others, None), Err(NameError::Empty));
        assert_eq!(check_name(&"é".repeat(33), &others, None), Err(NameError::TooLong));
        assert_eq!(check_name(&"é".repeat(32), &others, None), Ok("é".repeat(32)));
        assert_eq!(check_name("rede screen", &others, None), Err(NameError::Taken));
        assert_eq!(check_name("rede screen", &others, Some("rede-screen")), Ok("rede screen".to_string()));
        assert_eq!(check_name("  Mods  ", &others, None), Ok("Mods".to_string()));
    }

    #[test]
    fn a_name_that_does_not_serve_creates_nothing() {
        let (_temp, dirs) = dirs();
        create(&dirs, "Rede Screen", "1.21.11").unwrap();
        let before = snapshot(&dirs);
        assert!(matches!(create(&dirs, " rede screen ", "26.4"), Err(InstanceError::Name(NameError::Taken))));
        assert!(matches!(create(&dirs, "", "26.4"), Err(InstanceError::Name(NameError::Empty))));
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
        let mut first = create(&dirs, "Primeira", "1.21.11").unwrap();
        first.extra_mods.push("sodium".into());
        first.save(&dirs).unwrap();
        create(&dirs, "Segunda", "26.4").unwrap();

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
        assert_eq!(keys, ["extra_mods", "extra_resourcepacks", "extra_shaders", "format", "last_played", "memory_mb", "minecraft", "name"]);
        assert_eq!(value["format"], 1);
    }
}
