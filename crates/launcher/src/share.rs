//! An instance in one file, to give to someone else: a zip with its
//! `instance.json` and the folders the player chose to send.
//!
//! What the launcher installed goes as the list of what it was, and is
//! downloaded on the other side; only the player's own files travel. What is
//! about this computer or this player stays: memory, Java flags, time played.

use std::{
    collections::HashSet,
    fs::File,
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    config::write_json_atomic,
    dirs::Dirs,
    http::part_path,
    install::{Progress, ProgressUpdate, safe_join},
    instances::{self, Instance, NAME_MAX},
    mods::{self, DISABLED, Kind, LOCK_FILE, Lock},
};

pub const EXTENSION: &str = "zip";
/// The picture of an instance, inside its folder.
pub const ICON_FILE: &str = ".screen-icon.png";

/// More than any instance has, and what a file made to fill the disk goes over.
pub(crate) const MAX_FILES: usize = 300_000;
pub(crate) const MAX_BYTES: u64 = 64 << 30;
/// The most read of a file that is kept in memory.
const MAX_JSON: u64 = 8 << 20;

/// What can be sent of an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Mods,
    Resourcepacks,
    Shaders,
    Worlds,
    Servers,
    /// The game's options and the settings of the mods.
    Options,
}

impl Part {
    pub const ALL: [Part; 6] = [Part::Mods, Part::Resourcepacks, Part::Shaders, Part::Worlds, Part::Servers, Part::Options];

    /// The files and folders of the instance it is.
    fn places(self) -> &'static [&'static str] {
        match self {
            Part::Mods => &["mods"],
            Part::Resourcepacks => &["resourcepacks"],
            Part::Shaders => &["shaderpacks"],
            Part::Worlds => &["saves"],
            Part::Servers => &["servers.dat"],
            Part::Options => &["options.txt", "optionsof.txt", "optionsshaders.txt", "config"],
        }
    }

    fn of(kind: Kind) -> Part {
        match kind {
            Kind::Mod => Part::Mods,
            Kind::Resourcepack => Part::Resourcepacks,
            Kind::Shader => Part::Shaders,
        }
    }
}

#[derive(thiserror::Error, Debug)]
pub enum ShareError {
    #[error("Este arquivo não é uma instância exportada.")]
    NotAnInstance,
    #[error("A instância é do Minecraft {0}, que este launcher não conhece.")]
    UnknownVersion(String),
    #[error("O arquivo tem coisa demais dentro.")]
    TooBig,
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("não consegui mexer no zip: {0}")]
    Zip(#[from] zip::result::ZipError),
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> ShareError {
    let path = path.to_path_buf();
    move |source| ShareError::Io { path, source }
}

/// The instance as it is told to someone else.
fn trimmed(instance: &Instance, parts: &[Part]) -> Instance {
    let mut sent = Instance::new(String::new(), instance.name.clone(), instance.minecraft.clone());
    sent.loader = instance.loader;
    sent.loader_version.clone_from(&instance.loader_version);
    for kind in Kind::ALL.into_iter().filter(|kind| parts.contains(&Part::of(*kind))) {
        *sent.extras_mut(kind) = instance.extras().of(kind).to_vec();
    }
    sent.disabled.clone_from(&instance.disabled);
    sent
}

/// Every file under `path`, with its name inside the zip. A link inside is
/// left out: what it points to is not the instance's.
fn collect(path: &Path, name: &str, found: &mut Vec<(PathBuf, String)>) -> Result<(), ShareError> {
    let Ok(metadata) = std::fs::metadata(path) else { return Ok(()) };
    if metadata.is_file() {
        found.push((path.to_path_buf(), name.to_string()));
        return Ok(());
    }
    for entry in std::fs::read_dir(path).map_err(io_error(path))? {
        let entry = entry.map_err(io_error(path))?;
        let path = entry.path();
        if entry.file_type().map_err(io_error(&path))?.is_symlink() {
            continue;
        }
        let Some(inside) = entry.file_name().to_str().map(|file| format!("{name}/{file}")) else {
            log::warn!("{} fica de fora: o nome não cabe num zip", path.display());
            continue;
        };
        collect(&path, &inside, found)?;
    }
    Ok(())
}

/// Writes `instance` to the file `to`, with only the `parts` chosen.
pub fn export(dirs: &Dirs, instance: &Instance, parts: &[Part], to: &Path, progress: &Progress) -> Result<(), ShareError> {
    let folder = dirs.instance(&instance.id);
    let sent = trimmed(instance, parts);
    let lock = Lock::load(&folder);
    let installed: HashSet<String> = lock.iter().flat_map(|lock| &lock.entries).map(|entry| {
        format!("{}/{}{}", entry.kind.folder(), entry.filename, if entry.disabled { DISABLED } else { "" })
    }).collect();

    let mut files = Vec::new();
    for place in parts.iter().flat_map(|part| part.places()) {
        collect(&folder.join(place), place, &mut files)?;
    }
    // The game holds `session.lock` for as long as a world is open.
    files.retain(|(_, name)| !installed.contains(name) && !name.ends_with("/session.lock"));
    collect(&folder.join(ICON_FILE), ICON_FILE, &mut files)?;

    let part = part_path(to);
    let written = write(&part, &sent, lock.filter(|lock| lock.inputs == mods::inputs(sent.extras())), &files, progress);
    written.and_then(|()| std::fs::rename(&part, to).map_err(io_error(to))).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

/// `lock` says the exact version of each mod. It only goes when it answers
/// for exactly what is sent: another list is asked for anew on the other side.
fn write(part: &Path, sent: &Instance, lock: Option<Lock>, files: &[(PathBuf, String)], progress: &Progress) -> Result<(), ShareError> {
    let mut zip = ZipWriter::new(BufWriter::new(File::create(part).map_err(io_error(part))?));
    let options = SimpleFileOptions::default();
    let mut json = |name: &str, text: serde_json::Result<Vec<u8>>| -> Result<(), ShareError> {
        zip.start_file(name, options)?;
        zip.write_all(&text.map_err(io::Error::other).map_err(io_error(part))?).map_err(io_error(part))
    };
    json(instances::FILE, serde_json::to_vec_pretty(sent))?;
    if let Some(lock) = lock {
        json(LOCK_FILE, serde_json::to_vec_pretty(&lock))?;
    }

    let total = files.len() as u64;
    for (done, (path, name)) in files.iter().enumerate() {
        progress(ProgressUpdate { label: "Exportando a instância", done: done as u64, total });
        let mut file = File::open(path).map_err(io_error(path))?;
        let size = file.metadata().map_err(io_error(path))?.len();
        // These are compressed already.
        let packed = [".jar", ".zip", ".png", ".mca", ".disabled"].iter().any(|extension| name.ends_with(extension));
        let method = if packed { CompressionMethod::Stored } else { CompressionMethod::Deflated };
        zip.start_file(name.as_str(), options.compression_method(method).large_file(size >= u64::from(u32::MAX)))?;
        io::copy(&mut file, &mut zip).map_err(io_error(path))?;
    }
    zip.finish()?.into_inner().map_err(|error| io_error(part)(error.into_error()))?.sync_all().map_err(io_error(part))
}

pub(crate) fn read_inside<T: serde::de::DeserializeOwned>(archive: &mut ZipArchive<BufReader<File>>, name: &str) -> Option<T> {
    let mut bytes = Vec::new();
    archive.by_name(name).ok()?.take(MAX_JSON).read_to_end(&mut bytes).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// A name of an instance made from one that came from outside.
pub(crate) fn clean_name(name: &str, minecraft: &str) -> String {
    let name: String = name.chars().filter(|letter| !letter.is_control()).collect();
    // Room for the number of a second one with the same name.
    let name: String = name.trim().chars().take(NAME_MAX - 4).collect();
    if name.trim().is_empty() { minecraft.to_string() } else { name.trim().to_string() }
}

/// Fit to be the id of a project in an address.
fn is_project(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && !id.contains("..") && id.chars().all(|letter| letter.is_ascii_alphanumeric() || "-_.:!@$()+' ".contains(letter))
}

/// Puts the instance in the file `from` among the player's. `known` says
/// which Minecraft versions there are; `changes` is held while the list of
/// instances changes. Whoever made the file is not trusted with more than
/// the folders an export has.
pub fn import(dirs: &Dirs, from: &Path, known: impl Fn(&str) -> bool, changes: &Mutex<()>, progress: &Progress) -> Result<Instance, ShareError> {
    let file = File::open(from).map_err(io_error(from))?;
    let mut archive = ZipArchive::new(BufReader::new(file)).map_err(|_| ShareError::NotAnInstance)?;
    let told: Instance = read_inside(&mut archive, instances::FILE).ok_or(ShareError::NotAnInstance)?;
    if told.format != instances::FORMAT {
        return Err(ShareError::NotAnInstance);
    }
    if !known(&told.minecraft) {
        return Err(ShareError::UnknownVersion(told.minecraft));
    }
    let lock: Option<Lock> = read_inside(&mut archive, LOCK_FILE);
    let mut lock = lock.filter(|lock| lock.entries.iter().chain(&lock.conflicts).all(|entry| entry.kind.owns_name(&entry.filename) && entry.url.starts_with("https://")));

    let mut instance = trimmed(&told, &Part::ALL);
    // Exported by a launcher that still had a pack.
    if let Some(lock) = &mut lock {
        mods::keep_pack_mods(&mut instance, lock);
    }
    for kind in Kind::ALL {
        instance.extras_mut(kind).retain(|project| is_project(project));
    }
    let name = clean_name(&told.name, &told.minecraft);
    let folder = {
        let _changes = changes.lock().unwrap();
        instance.id = instances::folder_name(&name, |candidate| dirs.instance(candidate).exists());
        let folder = dirs.instance(&instance.id);
        std::fs::create_dir_all(&folder).map_err(io_error(&folder))?;
        folder
    };

    let placed = unpack(&mut archive, &folder, progress).and_then(|()| {
        let _changes = changes.lock().unwrap();
        instance.name = instances::free_name(&name, &instances::list(dirs));
        if let Some(lock) = &lock {
            write_json_atomic(&folder.join(LOCK_FILE), lock).map_err(io_error(&folder))?;
        }
        // Last: with it the folder is an instance.
        instance.save(dirs).map_err(io_error(&folder))
    });
    if let Err(error) = placed {
        let _ = std::fs::remove_dir_all(&folder);
        return Err(error);
    }
    Ok(instance)
}

fn unpack(archive: &mut ZipArchive<BufReader<File>>, folder: &Path, progress: &Progress) -> Result<(), ShareError> {
    if archive.len() > MAX_FILES {
        return Err(ShareError::TooBig);
    }
    let places: Vec<&str> = Part::ALL.iter().flat_map(|part| part.places()).copied().chain([ICON_FILE]).collect();
    let total = archive.len() as u64;
    let mut left = MAX_BYTES;
    for index in 0..archive.len() {
        progress(ProgressUpdate { label: "Importando a instância", done: index as u64, total });
        let entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let ours = places.contains(&name.split('/').next().unwrap_or_default());
        if !ours || !entry.is_file() {
            continue;
        }
        let Some(path) = safe_join(folder, &name) else {
            log::warn!("{name} fica de fora: não é um caminho da instância");
            continue;
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io_error(parent))?;
        }
        let mut file = File::create(&path).map_err(io_error(&path))?;
        // Counted as it is written: the size the zip tells may be a lie.
        let copied = io::copy(&mut entry.take(left + 1), &mut file).map_err(io_error(&path))?;
        left = left.checked_sub(copied).ok_or(ShareError::TooBig)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{install::no_progress, loader::Loader, mods::LockEntry};

    fn put(folder: &Path, name: &str, content: &str) {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn full(dirs: &Dirs) -> Instance {
        let mut instance = instances::create(dirs, "Com amigos", "26.4", Loader::NeoForge).unwrap();
        instance.extra_mods = vec!["AANobbMI".into()];
        instance.extra_shaders = vec!["R6NEzAwj".into()];
        instance.loader_version = Some("26.4.0.34-beta".into());
        (instance.memory_mb, instance.playtime_secs, instance.jvm_args) = (Some(8192), 99, "-Dsegredo=1".into());
        instance.save(dirs).unwrap();
        let folder = dirs.instance(&instance.id);
        for name in ["mods/sodium.jar", "mods/meu.jar", "shaderpacks/bsl.zip", "resourcepacks/t.zip", "saves/Casa/level.dat", "saves/Casa/session.lock", "servers.dat", "options.txt", "config/a/b.json", "logs/latest.log", "screenshots/1.png", ICON_FILE] {
            put(&folder, name, name);
        }
        let entry = LockEntry { filename: "sodium.jar".into(), url: "https://cdn.modrinth.com/sodium.jar".into(), ..LockEntry::default() };
        let inputs = mods::inputs(instance.extras());
        Lock { mc_version: "26.4".into(), inputs, entries: vec![entry], ..Lock::default() }.save(&folder).unwrap();
        instance
    }

    fn there(dirs: &Dirs, id: &str, names: &[&str]) -> Vec<bool> {
        names.iter().map(|name| dirs.instance(id).join(name).exists()).collect()
    }

    fn setup() -> (tempfile::TempDir, Dirs, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let (dirs, file) = (Dirs::at(temp.path().join("launcher")), temp.path().join("sai.zip"));
        (temp, dirs, file)
    }

    fn bring(dirs: &Dirs, file: &Path) -> Result<Instance, ShareError> {
        import(dirs, file, |version| version == "26.4", &Mutex::new(()), &no_progress())
    }

    #[test]
    fn everything_chosen_arrives_and_what_is_the_players_stays() {
        let (_temp, dirs, file) = setup();
        let sent = full(&dirs);
        export(&dirs, &sent, &Part::ALL, &file, &no_progress()).unwrap();
        let got = bring(&dirs, &file).unwrap();

        assert_eq!((got.name.as_str(), got.id.as_str()), ("Com amigos 2", "com-amigos-2"));
        assert_eq!((got.loader, got.loader_version.as_deref()), (Loader::NeoForge, Some("26.4.0.34-beta")));
        assert_eq!((&got.extra_mods, &got.extra_shaders), (&sent.extra_mods, &sent.extra_shaders));
        assert_eq!((got.memory_mb, got.playtime_secs, got.jvm_args.as_str()), (None, 0, ""));
        assert_eq!(instances::load(&dirs, &got.id), Some(got.clone()));
        let arrived = ["mods/meu.jar", "shaderpacks/bsl.zip", "resourcepacks/t.zip", "saves/Casa/level.dat", "servers.dat", "options.txt", "config/a/b.json", ICON_FILE, LOCK_FILE];
        assert_eq!(there(&dirs, &got.id, &arrived), [true; 9]);
        let stayed = ["mods/sodium.jar", "saves/Casa/session.lock", "logs", "screenshots"];
        assert_eq!(there(&dirs, &got.id, &stayed), [false; 4], "sodium is downloaded again");
        assert!(!part_path(&file).exists());
    }

    #[test]
    fn what_was_not_chosen_does_not_go() {
        let (_temp, dirs, file) = setup();
        let sent = full(&dirs);
        export(&dirs, &sent, &[Part::Mods], &file, &no_progress()).unwrap();
        let got = bring(&dirs, &file).unwrap();
        assert_eq!((got.extra_mods.len(), got.extra_shaders.len()), (1, 0));
        assert_eq!(there(&dirs, &got.id, &["mods/meu.jar", ICON_FILE]), [true; 2]);
        let absent = ["shaderpacks", "resourcepacks", "saves", "servers.dat", "options.txt", "config", LOCK_FILE];
        assert_eq!(there(&dirs, &got.id, &absent), [false; 7], "the lock answers for the shaders too");
    }

    fn zip(path: &Path, files: &[(&str, &str)]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for (name, content) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn a_file_from_outside_reaches_nothing_but_its_folder() {
        let (temp, dirs, file) = setup();
        let json = r#"{"format":1,"name":"  \n ","minecraft":"26.4","extra_mods":["ok","../x"],"jvm_args":"-Dx","memory_mb":16384}"#;
        let lock = r#"{"mc_version":"26.4","inputs":[],"entries":[{"project_id":"a","title":"a","version_id":"","version_number":"","filename":"../../a.jar","sha1":"","url":"https://x","from_pack":false}]}"#;
        zip(&file, &[("instance.json", json), (LOCK_FILE, lock), ("mods/../../../fora.txt", "x"), ("..\\fora.txt", "x"), ("mods/bom.jar", "x"), ("natives/x.dll", "x"), ("mods/C:x", "x")]);
        let got = bring(&dirs, &file).unwrap();
        assert_eq!((got.name.as_str(), &got.extra_mods[..], got.jvm_args.as_str(), got.memory_mb), ("26.4", &["ok".to_string()][..], "", None));
        assert_eq!(there(&dirs, &got.id, &["mods/bom.jar", "natives", LOCK_FILE]), [true, false, false]);
        assert_eq!(std::fs::read_dir(dirs.instance(&got.id).join("mods")).unwrap().count(), 1);
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 2, "the launcher's folder and the zip");
    }

    #[test]
    fn a_file_exported_with_the_pack_arrives_without_it() {
        let (_temp, dirs, file) = setup();
        let json = r#"{"format":1,"name":"Velha","minecraft":"26.4","removed_mods":["x"],"removed_server":"exemplo.com"}"#;
        let entry = |project: &str, filename: &str| {
            format!(r#"{{"project_id":"{project}","title":"Screen","version_id":"","version_number":"","filename":"{filename}","sha1":"","url":"https://x","from_pack":true}}"#)
        };
        let entries = [entry("9eGKb6K1", "voz.jar"), entry("url:screen-0.5.0.jar", "screen-0.5.0.jar"), entry("../../x", "x.jar")].join(",");
        let lock = format!(r#"{{"mc_version":"26.4","inputs":["pack:simple-voice-chat"],"entries":[{entries}]}}"#);
        zip(&file, &[("instance.json", json), (LOCK_FILE, &lock)]);
        let got = bring(&dirs, &file).unwrap();
        assert_eq!(got.extra_mods, ["9eGKb6K1"]);
        let lock = Lock::load(&dirs.instance(&got.id)).unwrap();
        assert!(lock.entries.iter().all(|entry| !entry.from_pack && !entry.project_id.starts_with("url:")));
    }

    #[test]
    fn a_file_that_is_no_instance_leaves_nothing_behind() {
        let (_temp, dirs, file) = setup();
        std::fs::write(&file, "not a zip").unwrap();
        assert!(matches!(bring(&dirs, &file), Err(ShareError::NotAnInstance)));
        zip(&file, &[("mods/a.jar", "x")]);
        assert!(matches!(bring(&dirs, &file), Err(ShareError::NotAnInstance)));
        zip(&file, &[("instance.json", r#"{"format":1,"name":"a","minecraft":"9.9"}"#)]);
        assert!(matches!(bring(&dirs, &file), Err(ShareError::UnknownVersion(version)) if version == "9.9"));
        assert!(!dirs.instances().exists());
    }

    #[test]
    fn a_long_name_still_gets_a_number() {
        assert_eq!(clean_name(&"a".repeat(60), "26.4").len(), NAME_MAX - 4);
        assert_eq!(clean_name(" b\u{7} ", "26.4"), "b");
    }
}
