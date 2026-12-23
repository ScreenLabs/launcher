//! Mods, resource packs and shaders: what the player added to an instance,
//! from Modrinth or CurseForge.
//!
//! An instance names *projects*. For its Minecraft version they are resolved
//! to files once and written to `pack.lock.json`
//! in the game folder. The lock is also the list of files the launcher owns:
//! a file in `mods/`, `resourcepacks/` or `shaderpacks/` that is not in the
//! lock belongs to the player and is never touched.

use std::{
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    io,
    path::{Path, PathBuf},
};

use schema::modrinth::{
    MODRINTH_SEARCH_URL, ModrinthDependencyType, ModrinthProjectVersion, ModrinthProjectsResponse, ModrinthSearchResult,
    ModrinthVersionType,
};
use serde::{Deserialize, Serialize};

use crate::{
    config::{read_json, write_json_atomic},
    curseforge::{self, CurseForge},
    http::{self, DownloadError},
    install::{Progress, ProgressUpdate},
    instances::Instance,
    loader::Loader,
};

pub const LOCK_FILE: &str = "pack.lock.json";
/// What the name of a file that is turned off ends with.
pub const DISABLED: &str = ".disabled";
const MODRINTH_API: &str = "https://api.modrinth.com/v2";
/// Iris on Modrinth, the mod that draws shader packs. It is asked for by its
/// id, the way the player's own extras are, so the two are never taken for
/// different projects.
pub const IRIS_PROJECT: &str = "YL57xq9U";

/// Where a search looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Modrinth,
    CurseForge,
}

/// What a Modrinth project is, and so which folder of the game its file goes in.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Mod,
    Resourcepack,
    Shader,
}

/// A name that is just a file name ending in `extension`, with no folder in it.
fn is_plain_name(name: &str, extension: &str) -> bool {
    name.len() > extension.len() && name.ends_with(extension) && !name.starts_with('.') && !name.contains(['/', '\\', ':'])
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Mod, Kind::Resourcepack, Kind::Shader];

    /// The folder inside the game folder.
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Mod => "mods",
            Kind::Resourcepack => "resourcepacks",
            Kind::Shader => "shaderpacks",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Kind::Mod => ".jar",
            Kind::Resourcepack | Kind::Shader => ".zip",
        }
    }

    /// What Modrinth calls the thing that loads it.
    fn loader(self, loader: Loader) -> &'static str {
        match self {
            Kind::Mod => loader.slug(),
            Kind::Resourcepack => "minecraft",
            Kind::Shader => "iris",
        }
    }

    /// The search filter: only what works in this launcher's games.
    fn facets(self, mc_version: &str, loader: Loader) -> String {
        let kind = match self {
            Kind::Mod => format!(r#"["project_type:mod"],["categories:{}"]"#, loader.slug()),
            Kind::Resourcepack => r#"["project_type:resourcepack"]"#.to_string(),
            Kind::Shader => r#"["project_type:shader"],["categories:iris"]"#.to_string(),
        };
        format!("[{kind},[\"versions:{mc_version}\"]]")
    }

    fn downloading(self) -> &'static str {
        match self {
            Kind::Mod => "Baixando mods",
            Kind::Resourcepack => "Baixando texturas",
            Kind::Shader => "Baixando shaders",
        }
    }

    /// A name that is just a file of this kind, with no folder in it.
    pub(crate) fn owns_name(self, name: &str) -> bool {
        is_plain_name(name, self.extension())
    }

    fn is_mod(&self) -> bool {
        *self == Kind::Mod
    }
}

/// One file in the game folder: which folder, and its name there.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Placed {
    pub kind: Kind,
    pub filename: String,
}

impl Placed {
    fn of(entry: &LockEntry) -> Placed {
        Placed { kind: entry.kind, filename: entry.filename.clone() }.turned(!entry.disabled)
    }

    /// The same file turned on or off.
    fn turned(&self, on: bool) -> Placed {
        let name = self.name();
        let filename = if on { name.to_string() } else { format!("{name}{DISABLED}") };
        Placed { kind: self.kind, filename }
    }

    fn name(&self) -> &str {
        self.filename.strip_suffix(DISABLED).unwrap_or(&self.filename)
    }

    fn path(&self, instance: &Path) -> PathBuf {
        instance.join(self.kind.folder()).join(&self.filename)
    }
}

impl std::fmt::Display for Placed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.kind.folder(), self.filename)
    }
}

/// What the player put in an instance, as projects.
#[derive(Clone, Copy, Debug, Default)]
pub struct Extras<'a> {
    /// What the mods have to be made for.
    pub loader: Loader,
    pub mods: &'a [String],
    pub resourcepacks: &'a [String],
    pub shaders: &'a [String],
    /// Installed and turned off, by [`LockEntry::key`].
    pub disabled: &'a [String],
}

impl<'a> Extras<'a> {
    /// Only mods, as before resource packs and shaders existed here.
    pub fn mods(mods: &'a [String]) -> Extras<'a> {
        Extras { mods, ..Extras::default() }
    }

    pub fn of(self, kind: Kind) -> &'a [String] {
        match kind {
            Kind::Mod => self.mods,
            Kind::Resourcepack => self.resourcepacks,
            Kind::Shader => self.shaders,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Lock {
    pub mc_version: String,
    /// What was asked for when this lock was made; a different list means
    /// the lock is stale.
    pub inputs: Vec<String>,
    pub entries: Vec<LockEntry>,
    /// Extras that have no build for `mc_version`.
    #[serde(default)]
    pub skipped: Vec<String>,
    /// Left out because the folder already has a file of the player's with
    /// that name. They are not installed, and the file is never touched.
    #[serde(default)]
    pub conflicts: Vec<LockEntry>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct LockEntry {
    pub project_id: String,
    pub title: String,
    pub version_id: String,
    pub version_number: String,
    pub filename: String,
    pub sha1: String,
    pub url: String,
    /// Came from the pack launchers up to 0.7 had: see [`keep_pack_mods`].
    #[serde(default)]
    pub from_pack: bool,
    /// Left out of the file for a mod, so a lock with only mods is the file
    /// older launchers wrote.
    #[serde(default, skip_serializing_if = "Kind::is_mod")]
    pub kind: Kind,
    /// Nobody asked for it by name: another mod needs it, or the shaders do.
    #[serde(default, skip_serializing_if = "is_false")]
    pub needed: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub disabled: bool,
    /// What that pack called it, when that was not its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl LockEntry {
    /// The name that stays when the mod is updated. The id of a file that
    /// pack hosted has the version in it, so that one goes by its title.
    pub fn key(&self) -> String {
        if self.project_id.starts_with("url:") { format!("url:{}", self.title) } else { self.project_id.clone() }
    }

    /// One of `names` is this entry's.
    pub fn is_in(&self, names: &[String]) -> bool {
        let key = self.key();
        names.iter().any(|name| *name == key || Some(name) == self.slug.as_ref())
    }
}

impl Lock {
    pub fn load(instance: &Path) -> Option<Lock> {
        read_json(&instance.join(LOCK_FILE))
    }

    pub fn save(&self, instance: &Path) -> io::Result<()> {
        write_json_atomic(&instance.join(LOCK_FILE), self)
    }

    /// The installed files of one kind.
    pub fn of(&self, kind: Kind) -> impl Iterator<Item = &LockEntry> {
        self.entries.iter().filter(move |entry| entry.kind == kind)
    }
}

#[derive(thiserror::Error, Debug)]
pub enum ModsError {
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("o Modrinth devolveu um nome de arquivo inválido: {0}")]
    UnsafeFilename(String),
    #[error("já existe um arquivo em {0}")]
    Taken(PathBuf),
    #[error("Esta versão do launcher não fala com o CurseForge.")]
    NoCurseForge,
}

/// Chooses the file to install among a project's versions (newest first, as
/// Modrinth lists them): the newest release; a beta only when there is no
/// release, never an alpha.
pub fn pick_version(versions: &[ModrinthProjectVersion]) -> Option<&ModrinthProjectVersion> {
    let newest_of = |kind| versions.iter().find(|version| version.version_type == Some(kind));
    newest_of(ModrinthVersionType::Release).or_else(|| newest_of(ModrinthVersionType::Beta))
}

/// Like [`pick_version`], but stays on the version already installed
/// (`kept_version_id`) while Modrinth still lists it.
pub fn pick_version_keeping<'a>(versions: &'a [ModrinthProjectVersion], kept_version_id: Option<&str>) -> Option<&'a ModrinthProjectVersion> {
    let kept = kept_version_id.and_then(|id| versions.iter().find(|version| &*version.id == id));
    kept.or_else(|| pick_version(versions))
}

/// One requested project after asking Modrinth.
pub(crate) struct Resolved {
    /// Slug or id it was asked for by.
    pub request: String,
    pub kind: Kind,
    pub needed: bool,
    pub version: Option<ModrinthProjectVersion>,
}

/// Turns what Modrinth answered into a lock. An extra without a build is only
/// left out and listed in `skipped`. So is a resource pack or a shader whose
/// file is not a plain `.zip`: the game opens without it.
pub(crate) fn assemble_lock(
    mc_version: &str,
    inputs: Vec<String>,
    resolved: Vec<Resolved>,
    titles: &HashMap<String, String>,
) -> Result<Lock, ModsError> {
    let mut lock = Lock { mc_version: mc_version.to_string(), inputs, entries: Vec::new(), skipped: Vec::new(), conflicts: Vec::new() };

    for Resolved { request, kind, needed, version } in resolved {
        let file = version.as_ref().and_then(|v| v.files.iter().find(|f| f.primary).or_else(|| v.files.first()));
        let (Some(version), Some(file)) = (&version, file) else {
            lock.skipped.push(request);
            continue;
        };
        if !kind.owns_name(&file.filename) {
            if kind.is_mod() {
                return Err(ModsError::UnsafeFilename(file.filename.to_string()));
            }
            log::warn!("{request}: o arquivo {} não é um .zip simples; ficou de fora", file.filename);
            lock.skipped.push(request);
            continue;
        }

        // The same project can be asked for twice: as an extra and as a
        // dependency, or as a dependency of two mods.
        if let Some(existing) = lock.entries.iter_mut().find(|entry| *entry.project_id == *version.project_id) {
            existing.needed &= needed;
            continue;
        }
        let title = titles.get(&*version.project_id).cloned().unwrap_or_else(|| request.clone());
        // The same mod can also come from the two sites, and Fabric refuses
        // to open with it twice: the first one stays.
        let from_curseforge = |project: &str| curseforge::id(project).is_some();
        let twin = lock.entries.iter().find(|entry| {
            entry.kind == kind
                && from_curseforge(&entry.project_id) != from_curseforge(&version.project_id)
                && (entry.filename.eq_ignore_ascii_case(&file.filename) || same_title(&entry.title, &title))
        });
        if let Some(twin) = twin {
            log::info!("{title} já vem de outro site como {}; fico com o que já estava", twin.filename);
            continue;
        }

        lock.entries.push(LockEntry {
            project_id: version.project_id.to_string(),
            title,
            version_id: version.id.to_string(),
            version_number: version.version_number.as_deref().unwrap_or_default().to_string(),
            filename: file.filename.to_string(),
            sha1: file.hashes.sha1.to_string(),
            url: file.url.to_string(),
            kind,
            needed,
            ..LockEntry::default()
        });
    }

    Ok(lock)
}

/// Two names of one project: only letters and digits count, and what comes in
/// brackets does not ("Sodium (Fabric)").
pub fn same_title(a: &str, b: &str) -> bool {
    let plain = |title: &str| -> String {
        let title = title.split(['(', '[']).next().unwrap_or_default();
        title.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect()
    };
    let a = plain(a);
    !a.is_empty() && a == plain(b)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SyncPlan {
    /// Files the launcher installed before and that are no longer wanted.
    pub remove: Vec<Placed>,
}

pub fn plan_sync(old: Option<&Lock>, new: &Lock) -> SyncPlan {
    let wanted: HashSet<Placed> = new.entries.iter().map(Placed::of).collect();
    let remove = old.into_iter().flat_map(|old| &old.entries).map(Placed::of).filter(|placed| !wanted.contains(placed)).collect();
    SyncPlan { remove }
}

/// Makes `mods/`, `resourcepacks/` and `shaderpacks/` match `new`: removes
/// what `old` installed and `new` dropped, downloads what is missing. Returns
/// the files it refused to overwrite because the player put a different one
/// with that name there.
///
/// A file is the launcher's to remove or replace only while it is still,
/// byte for byte, the one `old` recorded. Anything else in those folders is
/// the player's, whatever its name.
pub(crate) async fn apply(
    client: &reqwest::Client,
    instance: &Path,
    old: Option<&Lock>,
    new: &Lock,
    progress: &Progress,
) -> Result<Vec<Placed>, ModsError> {
    let mods = instance.join(Kind::Mod.folder());
    std::fs::create_dir_all(&mods).map_err(|source| ModsError::Io { path: mods.clone(), source })?;

    let installed_before: HashMap<Placed, &str> =
        old.into_iter().flat_map(|old| &old.entries).map(|entry| (Placed::of(entry), entry.sha1.as_str())).collect();
    let still_ours = |placed: &Placed, path: &Path| {
        installed_before.get(placed).is_some_and(|recorded| http::sha1_file(path).is_ok_and(|actual| actual.eq_ignore_ascii_case(recorded)))
    };

    // Turned on or off since: the file only changes its name.
    for placed in new.entries.iter().filter(|entry| entry.kind.owns_name(&entry.filename)).map(Placed::of) {
        let before = placed.turned(placed.filename.ends_with(DISABLED));
        let (from, to) = (before.path(instance), placed.path(instance));
        if from.exists() && !to.exists() && still_ours(&before, &from) {
            std::fs::rename(&from, &to).map_err(|source| ModsError::Io { path: from, source })?;
        }
    }

    for placed in plan_sync(old, new).remove {
        if !placed.kind.owns_name(placed.name()) {
            continue;
        }
        let path = placed.path(instance);
        if path.exists() && !still_ours(&placed, &path) {
            log::warn!("{placed} não é mais o arquivo que o launcher instalou; deixei como está");
            continue;
        }
        match std::fs::remove_file(&path) {
            Err(source) if source.kind() != io::ErrorKind::NotFound => return Err(ModsError::Io { path, source }),
            _ => {},
        }
    }

    let mut conflicts = Vec::new();
    let mut missing = Vec::new();
    for entry in &new.entries {
        if !entry.kind.owns_name(&entry.filename) {
            return Err(ModsError::UnsafeFilename(entry.filename.clone()));
        }
        let placed = Placed::of(entry);
        let dest = placed.path(instance);
        if dest.exists() {
            if http::sha1_file(&dest).is_ok_and(|actual| actual.eq_ignore_ascii_case(&entry.sha1)) {
                continue;
            }
            if !still_ours(&placed, &dest) && !still_ours(&placed.turned(entry.disabled), &dest) {
                conflicts.push(placed);
                continue;
            }
        }
        missing.push((entry, dest));
    }

    let total = missing.len() as u64;
    for (done, (entry, dest)) in missing.into_iter().enumerate() {
        progress(ProgressUpdate { label: entry.kind.downloading(), done: done as u64, total });
        if let Some(folder) = dest.parent() {
            std::fs::create_dir_all(folder).map_err(|source| ModsError::Io { path: folder.to_path_buf(), source })?;
        }
        http::download(client, &entry.url, &dest, Some(&entry.sha1)).await?;
    }
    Ok(conflicts)
}

/// Takes what `apply` refused to install out of the installed list, so the
/// lock never claims a file of the player's as the launcher's.
pub(crate) fn set_aside(lock: &mut Lock, conflicts: &[Placed]) {
    let (conflicting, installed) = std::mem::take(&mut lock.entries).into_iter().partition(|entry| conflicts.contains(&Placed::of(entry)));
    lock.entries = installed;
    lock.conflicts = conflicting;
}

/// Puts what was set aside last time back in line: the player may have
/// removed their own file since.
pub(crate) fn retry_conflicts(lock: &mut Lock) {
    lock.entries.append(&mut lock.conflicts);
}

/// What was asked for, as a list that changes whenever the answer could.
pub(crate) fn inputs(extras: Extras) -> Vec<String> {
    let loader = (!extras.loader.is_fabric()).then(|| format!("loader:{}", extras.loader.slug()));
    let extra = |kind: Kind, label: &'static str| extras.of(kind).iter().map(move |extra| format!("{label}:{extra}"));
    loader
        .into_iter()
        .chain(extra(Kind::Mod, "extra"))
        .chain(extra(Kind::Resourcepack, "resourcepack"))
        .chain(extra(Kind::Shader, "shader"))
        .collect()
}

/// What [`inputs`] had, up to 0.7, for what came from the launcher's own pack.
const PACK_INPUTS: [&str; 3] = ["pack:", "pack-url:", "removed:"];

/// Up to 0.7 the launcher came with a pack of mods for some instances. What
/// it installed becomes the player's: the Modrinth projects go to their list,
/// on the versions they have, and a file the pack hosted itself only leaves
/// the lock, so it stays in `mods/` as one of the player's own. Returns
/// whether there was anything of the pack. No file of the game is touched.
pub(crate) fn keep_pack_mods(instance: &mut Instance, lock: &mut Lock) -> bool {
    if !lock.entries.iter().chain(&lock.conflicts).any(|entry| entry.from_pack) {
        return false;
    }
    // What the lock answers for, once the pack's mods are asked for by the player.
    let mut answered: BTreeSet<String> =
        lock.inputs.iter().filter(|input| !PACK_INPUTS.iter().any(|label| input.starts_with(label))).cloned().collect();

    let hosted = |entry: &LockEntry| entry.project_id.starts_with("url:");
    for entry in lock.entries.iter_mut().chain(&mut lock.conflicts).filter(|entry| entry.from_pack) {
        entry.from_pack = false;
        let slug = entry.slug.take();
        if hosted(entry) {
            let key = entry.key();
            instance.disabled.retain(|name| *name != key);
            continue;
        }
        let is_it = |name: &String| *name == entry.project_id || Some(name) == slug.as_ref();
        for name in instance.disabled.iter_mut().filter(|name| is_it(name)) {
            name.clone_from(&entry.project_id);
        }
        if entry.needed {
            continue;
        }
        let known = instance.extra_mods.iter().find(|extra| is_it(extra)).cloned();
        let extra = known.unwrap_or_else(|| {
            instance.extra_mods.push(entry.project_id.clone());
            entry.project_id.clone()
        });
        answered.insert(format!("extra:{extra}"));
    }
    lock.entries.retain(|entry| !hosted(entry));
    lock.conflicts.retain(|entry| !hosted(entry));

    // Only then does the next game open without asking Modrinth again.
    // Otherwise the player had changed something the lock does not have yet.
    let asked = inputs(instance.extras());
    if asked.iter().cloned().collect::<BTreeSet<_>>() == answered {
        lock.inputs = asked;
    }
    true
}

/// One project to look up.
pub(crate) struct Request {
    pub project: String,
    pub kind: Kind,
    pub needed: bool,
}

/// What to ask Modrinth for: the player's extras. Shaders do nothing without
/// Iris, so one shader in the list asks for Iris as well.
pub(crate) fn requests(extras: Extras) -> Vec<Request> {
    let usable = move |kind: &Kind| extras.loader.has_mods() || !kind.is_mod();
    let extra = |kind: Kind| Some(kind).filter(usable).into_iter().flat_map(move |kind| extras.of(kind)).map(move |extra| Request { project: extra.clone(), kind, needed: false });
    let iris = (!extras.shaders.is_empty() && extras.loader.has_iris())
        .then(|| Request { project: IRIS_PROJECT.to_string(), kind: Kind::Mod, needed: true });
    extra(Kind::Mod).chain(iris).chain(extra(Kind::Resourcepack)).chain(extra(Kind::Shader)).collect()
}

async fn project_versions(
    client: &reqwest::Client,
    project: &str,
    mc_version: &str,
    loader: Loader,
    kind: Kind,
) -> Result<Vec<ModrinthProjectVersion>, DownloadError> {
    if let Some(id) = curseforge::id(project) {
        let Some(curseforge) = CurseForge::configured() else {
            log::warn!("{project} fica de fora: esta versão do launcher não fala com o CurseForge");
            return Ok(Vec::new());
        };
        return curseforge.versions(client, id, mc_version, loader, kind).await;
    }
    let url = format!("{MODRINTH_API}/project/{project}/version");
    let request_error = |source| DownloadError::Request { url: url.clone(), source };
    let response = client
        .get(&url)
        .query(&[("game_versions", format!("[\"{mc_version}\"]")), ("loaders", format!("[\"{}\"]", kind.loader(loader)))])
        .send()
        .await
        .map_err(request_error)?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    if !response.status().is_success() {
        return Err(DownloadError::Status { url, status: response.status() });
    }
    let text = response.text().await.map_err(request_error)?;
    serde_json::from_str(&text).map_err(|source| DownloadError::Json { url, source })
}

pub(crate) async fn project_titles(client: &reqwest::Client, ids: &[String]) -> HashMap<String, String> {
    let theirs: Vec<u64> = ids.iter().filter_map(|id| curseforge::id(id)).collect();
    let ids: Vec<String> = ids.iter().filter(|id| curseforge::id(id).is_none()).cloned().collect();
    let mut titles = modrinth_titles(client, &ids).await;
    if let Some(curseforge) = CurseForge::configured().filter(|_| !theirs.is_empty()) {
        titles.extend(curseforge.titles(client, &theirs).await);
    }
    titles
}

async fn modrinth_titles(client: &reqwest::Client, ids: &[String]) -> HashMap<String, String> {
    if ids.is_empty() {
        return HashMap::new();
    }
    let ids_json = serde_json::to_string(ids).unwrap_or_default();
    let response = client.get(format!("{MODRINTH_API}/projects")).query(&[("ids", ids_json)]).send().await;
    let Ok(response) = response else { return HashMap::new() };
    let Ok(ModrinthProjectsResponse(projects)) = response.json().await else { return HashMap::new() };
    projects.iter().filter_map(|p| Some((p.id.to_string(), p.title.as_ref()?.to_string()))).collect()
}

/// Asks which files the extras need for `mc_version`,
/// following the required dependencies of mods.
///
/// `keep` is the lock in effect: what is in it stays on the version it has,
/// so changing the list of extras does not update everything else.
pub async fn resolve(
    client: &reqwest::Client,
    extras: Extras<'_>,
    mc_version: &str,
    keep: Option<&Lock>,
) -> Result<Lock, ModsError> {
    let kept: HashMap<&str, &str> = keep
        .into_iter()
        .filter(|lock| lock.mc_version == mc_version)
        .flat_map(|lock| &lock.entries)
        .map(|entry| (entry.project_id.as_str(), entry.version_id.as_str()))
        .collect();

    let mut queue: VecDeque<Request> = requests(extras).into();

    let mut asked: HashSet<String> = HashSet::new();
    let mut resolved = Vec::new();
    while let Some(request) = queue.pop_front() {
        if !asked.insert(request.project.clone()) {
            continue;
        }
        let versions = project_versions(client, &request.project, mc_version, extras.loader, request.kind).await?;
        let kept_version = versions.first().and_then(|version| kept.get(&*version.project_id).copied());
        let version = pick_version_keeping(&versions, kept_version).cloned();
        if let Some(version) = &version {
            asked.insert(version.project_id.to_string());
            // Only a mod's dependencies are mods to install with it.
            let dependencies = version.dependencies.iter().flatten().filter(|_| request.kind.is_mod());
            for dependency in dependencies {
                if dependency.dependency_type == ModrinthDependencyType::Required
                    && let Some(project) = &dependency.project_id
                {
                    queue.push_back(Request { project: project.to_string(), kind: Kind::Mod, needed: true });
                }
            }
        }
        resolved.push(Resolved { request: request.project, kind: request.kind, needed: request.needed, version });
    }

    let ids: Vec<String> = resolved.iter().filter_map(|r| Some(r.version.as_ref()?.project_id.to_string())).collect();
    let titles = project_titles(client, &ids).await;
    assemble_lock(mc_version, inputs(extras), resolved, &titles)
}

/// Keeps what is installed and Modrinth does not list for this version and
/// loader, as with much of what a modpack brings: that says nothing against
/// the file that is already there. Only looking for updates (`refresh`)
/// changes it for another one.
fn keep_installed(old: &Lock, new: &mut Lock, refresh: bool) {
    let loader = |lock: &Lock| lock.inputs.iter().find(|input| input.starts_with("loader:")).cloned();
    if old.mc_version != new.mc_version || loader(old) != loader(new) {
        return;
    }
    let Lock { entries, skipped, .. } = new;
    for entry in entries.iter_mut().filter(|_| !refresh) {
        if let Some(kept) = old.entries.iter().find(|kept| kept.project_id == entry.project_id) {
            *entry = LockEntry { needed: entry.needed, ..kept.clone() };
        }
    }
    skipped.retain(|project| {
        let kept = old.entries.iter().find(|entry| entry.project_id == *project);
        let Some(kept) = kept.filter(|kept| !entries.iter().any(|entry| Placed::of(entry).name() == Placed::of(kept).name())) else {
            return true;
        };
        entries.push(kept.clone());
        false
    });
}

/// Brings the game folder's mods, resource packs and shaders up to date and
/// returns the lock in effect. The existing lock is reused unless the request
/// changed or `refresh` is set, so nothing updates behind the player's back.
pub async fn sync(
    client: &reqwest::Client,
    instance: &Path,
    extras: Extras<'_>,
    mc_version: &str,
    refresh: bool,
    progress: &Progress,
) -> Result<Lock, ModsError> {
    let old = Lock::load(instance);
    let wanted = inputs(extras);
    let reusable = old.as_ref().filter(|old| !refresh && old.mc_version == mc_version && old.inputs == wanted);

    let mut new = match reusable {
        Some(old) => old.clone(),
        None => {
            progress(ProgressUpdate { label: "Conferindo mods", done: 0, total: 0 });
            let mut new = resolve(client, extras, mc_version, old.as_ref().filter(|_| !refresh)).await?;
            if let Some(old) = &old {
                keep_installed(old, &mut new, refresh);
            }
            new
        },
    };

    retry_conflicts(&mut new);
    for entry in &mut new.entries {
        entry.disabled = entry.is_in(extras.disabled);
    }
    let conflicts = apply(client, instance, old.as_ref(), &new, progress).await?;
    for conflict in &conflicts {
        log::warn!("{conflict} já existe e não foi instalado pelo launcher; deixei como está");
    }
    set_aside(&mut new, &conflicts);
    new.save(instance).map_err(|source| ModsError::Io { path: instance.join(LOCK_FILE), source })?;
    Ok(new)
}

/// Turns what the launcher installed on or off, at once and without network:
/// only the file's name changes. `None`: nothing with that name is installed.
pub fn set_enabled(instance: &Path, key: &str, enabled: bool) -> Result<Option<Lock>, ModsError> {
    let Some(mut lock) = Lock::load(instance) else { return Ok(None) };
    let Some(entry) = lock.entries.iter_mut().find(|entry| entry.key() == key) else { return Ok(None) };
    if !entry.kind.owns_name(&entry.filename) {
        return Err(ModsError::UnsafeFilename(entry.filename.clone()));
    }
    let from = Placed::of(entry).path(instance);
    entry.disabled = !enabled;
    let to = Placed::of(entry).path(instance);
    if from != to && from.exists() {
        if to.exists() {
            return Err(ModsError::Taken(to));
        }
        std::fs::rename(&from, &to).map_err(|source| ModsError::Io { path: from, source })?;
    }
    lock.save(instance).map_err(|source| ModsError::Io { path: instance.join(LOCK_FILE), source })?;
    Ok(Some(lock))
}

/// Searches for projects of `kind` that have a build for
/// `mc_version`: mods for `loader`, resource packs, or shaders made for Iris.
pub async fn search(
    client: &reqwest::Client,
    source: Source,
    kind: Kind,
    query: &str,
    mc_version: &str,
    loader: Loader,
    offset: usize,
) -> Result<ModrinthSearchResult, ModsError> {
    if source == Source::CurseForge {
        let curseforge = CurseForge::configured().ok_or(ModsError::NoCurseForge)?;
        return Ok(curseforge.search(client, kind, query, mc_version, loader, offset).await?);
    }
    let url = MODRINTH_SEARCH_URL.to_string();
    let request_error = |source| DownloadError::Request { url: url.clone(), source };
    let facets = kind.facets(mc_version, loader);
    let index = if query.trim().is_empty() { "downloads" } else { "relevance" };
    let response = client
        .get(&url)
        .query(&[("query", query), ("facets", &facets), ("index", index), ("limit", "20"), ("offset", &offset.to_string())])
        .send()
        .await
        .map_err(request_error)?;
    if !response.status().is_success() {
        return Err(DownloadError::Status { url, status: response.status() }.into());
    }
    let text = response.text().await.map_err(request_error)?;
    Ok(serde_json::from_str(&text).map_err(|source| DownloadError::Json { url, source })?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{http::sha1_bytes, install::no_progress, instances::Instance};

    fn version(number: &str, kind: &str) -> ModrinthProjectVersion {
        serde_json::from_value(serde_json::json!({
            "id": format!("id-{number}"),
            "project_id": "proj",
            "version_number": number,
            "version_type": kind,
            "files": [{
                "hashes": { "sha1": format!("sha-{number}") },
                "url": format!("https://cdn.example.invalid/{number}.jar"),
                "filename": format!("mod-{number}.jar"),
                "primary": true,
                "size": 10
            }]
        }))
        .unwrap()
    }

    fn voicechat_fixture() -> Vec<ModrinthProjectVersion> {
        serde_json::from_str(include_str!("../tests/fixtures/modrinth-voicechat-versions.json")).unwrap()
    }

    #[test]
    fn pick_version_prefers_newest_release() {
        let versions = [version("3", "beta"), version("2", "release"), version("1", "release")];
        assert_eq!(pick_version(&versions).unwrap().version_number.as_deref(), Some("2"));
    }

    #[test]
    fn pick_version_takes_beta_when_there_is_no_release() {
        let versions = [version("3", "alpha"), version("2", "beta"), version("1", "beta")];
        assert_eq!(pick_version(&versions).unwrap().version_number.as_deref(), Some("2"));
    }

    #[test]
    fn pick_version_never_takes_alpha_by_itself() {
        assert!(pick_version(&[version("1", "alpha")]).is_none());
        assert!(pick_version(&[]).is_none());
    }

    #[test]
    fn keeping_stays_on_the_installed_version() {
        let versions = [version("3", "release"), version("2", "release"), version("1", "beta")];
        let picked = |kept| pick_version_keeping(&versions, kept).and_then(|v| v.version_number.as_deref());
        assert_eq!(picked(Some("id-2")), Some("2"));
        assert_eq!(picked(Some("id-1")), Some("1"));
        assert_eq!(picked(Some("id-gone")), Some("3"));
        assert_eq!(picked(None), Some("3"));
    }

    #[test]
    fn real_voicechat_answer_picks_a_release_jar() {
        let versions = voicechat_fixture();
        let picked = pick_version(&versions).unwrap();
        assert_eq!(picked.version_type, Some(ModrinthVersionType::Release));
        assert_eq!(picked.version_number.as_deref(), Some("fabric-1.21.11-2.6.22"));
        assert!(picked.files.iter().any(|f| f.primary && f.filename.ends_with(".jar")));
    }

    fn resolved(request: &str, version: Option<ModrinthProjectVersion>) -> Resolved {
        Resolved { request: request.into(), kind: Kind::Mod, needed: false, version }
    }

    fn jar(filename: &str) -> Placed {
        Placed { kind: Kind::Mod, filename: filename.into() }
    }

    #[test]
    fn lock_is_assembled_from_answers() {
        let titles = HashMap::from([("proj".to_string(), "Simple Voice Chat".to_string())]);
        let lock = assemble_lock(
            "1.21.11",
            vec!["extra:simple-voice-chat".into()],
            vec![resolved("simple-voice-chat", Some(version("2", "release")))],
            &titles,
        )
        .unwrap();

        assert_eq!(lock.mc_version, "1.21.11");
        assert_eq!(
            lock.entries,
            [LockEntry {
                project_id: "proj".into(),
                title: "Simple Voice Chat".into(),
                version_id: "id-2".into(),
                version_number: "2".into(),
                filename: "mod-2.jar".into(),
                sha1: "sha-2".into(),
                url: "https://cdn.example.invalid/2.jar".into(),
                ..LockEntry::default()
            }]
        );
        assert!(lock.skipped.is_empty());
    }

    #[test]
    fn extra_without_build_is_skipped() {
        let lock = assemble_lock("26.4.1", vec![], vec![resolved("sodium", None)], &HashMap::new()).unwrap();
        assert!(lock.entries.is_empty());
        assert_eq!(lock.skipped, ["sodium"]);
    }

    #[test]
    fn what_is_installed_stays_when_modrinth_lists_no_build_of_it() {
        // A modpack may bring a mod that was not made for this exact version.
        let mut old = lock(vec![entry("a.jar", b"a"), entry("b.jar", b"b")]);
        old.inputs = vec!["extra:a.jar".into(), "extra:b.jar".into()];
        let mut asked = lock(vec![]);
        asked.inputs = vec!["extra:a.jar".into(), "extra:novo".into()];
        asked.skipped = vec!["a.jar".into(), "novo".into()];

        let mut new = asked.clone();
        keep_installed(&old, &mut new, false);
        assert_eq!((names(&new.entries), &new.skipped[..]), (vec!["a.jar"], &["novo".to_string()][..]), "what was taken out does not come back");

        // Made for something else, it is of no use.
        for (minecraft, loader) in [("26.4", None), ("1.21.11", Some("loader:forge"))] {
            let mut new = Lock { mc_version: minecraft.into(), ..asked.clone() };
            new.inputs.extend(loader.map(String::from));
            keep_installed(&old, &mut new, false);
            assert!(new.entries.is_empty(), "{minecraft} {loader:?}");
            assert_eq!(new.skipped.len(), 2);
        }

        let mut new = Lock { entries: vec![LockEntry { filename: "a.jar".into(), ..entry("outro.jar", b"o") }], ..asked };
        keep_installed(&old, &mut new, false);
        assert_eq!(new.entries.len(), 1, "another one took its file");
    }

    #[test]
    fn only_looking_for_updates_changes_the_version_installed() {
        let old = lock(vec![entry("a.jar", b"a")]);
        // The one installed is not listed for this Minecraft, and another is.
        let newer = lock(vec![LockEntry { version_id: "v2".into(), needed: true, ..entry("a.jar", b"a2") }]);

        let mut new = newer.clone();
        keep_installed(&old, &mut new, false);
        assert_eq!(new.entries, [LockEntry { needed: true, ..entry("a.jar", b"a") }]);

        let mut new = newer.clone();
        keep_installed(&old, &mut new, true);
        assert_eq!(new, newer);
    }

    #[test]
    fn same_project_asked_twice_is_installed_once() {
        let lock = assemble_lock(
            "1.21.11",
            vec![],
            vec![
                resolved("proj", Some(version("2", "release"))),
                resolved("simple-voice-chat", Some(version("2", "release"))),
            ],
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(lock.entries.len(), 1);
        assert_eq!(lock.entries[0].title, "proj");
    }

    #[test]
    fn filename_that_is_a_path_is_refused() {
        let mut evil = version("2", "release");
        evil.files = serde_json::from_value(serde_json::json!([{
            "hashes": { "sha1": "x" }, "url": "https://cdn.example.invalid/x.jar",
            "filename": "../../startup/evil.jar", "primary": true, "size": 1
        }]))
        .unwrap();
        let result = assemble_lock("1.21.11", vec![], vec![resolved("proj", Some(evil))], &HashMap::new());
        assert!(matches!(result, Err(ModsError::UnsafeFilename(_))));
    }

    fn entry(filename: &str, content: &[u8]) -> LockEntry {
        LockEntry {
            project_id: filename.into(),
            title: filename.into(),
            version_id: "v".into(),
            version_number: "1".into(),
            filename: filename.into(),
            sha1: sha1_bytes(content),
            // Nothing listens on port 9: a test that reaches the network fails.
            url: "http://127.0.0.1:9/never".into(),
            ..LockEntry::default()
        }
    }

    fn lock(entries: Vec<LockEntry>) -> Lock {
        Lock { mc_version: "1.21.11".into(), inputs: vec![], entries, skipped: vec![], conflicts: vec![] }
    }

    #[test]
    fn plan_sync_never_removes_unlocked_files() {
        let old = lock(vec![entry("a.jar", b"a"), entry("kept.jar", b"k")]);
        let new = lock(vec![entry("b.jar", b"b"), entry("kept.jar", b"k")]);
        assert_eq!(plan_sync(Some(&old), &new), SyncPlan { remove: vec![jar("a.jar")] });
        assert_eq!(plan_sync(None, &new), SyncPlan::default());
    }

    #[tokio::test]
    async fn apply_removes_dropped_mod_and_keeps_manual_jar() {
        let temp = tempfile::tempdir().unwrap();
        let mods = temp.path().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("a.jar"), b"a").unwrap();
        std::fs::write(mods.join("kept.jar"), b"k").unwrap();
        std::fs::write(mods.join("manual.jar"), b"mine").unwrap();
        let old = lock(vec![entry("a.jar", b"a"), entry("kept.jar", b"k")]);
        let new = lock(vec![entry("kept.jar", b"k")]);

        let conflicts = apply(&http::client(), temp.path(), Some(&old), &new, &no_progress()).await.unwrap();

        assert!(conflicts.is_empty());
        assert!(!mods.join("a.jar").exists());
        assert_eq!(std::fs::read(mods.join("kept.jar")).unwrap(), b"k");
        assert_eq!(std::fs::read(mods.join("manual.jar")).unwrap(), b"mine");
    }

    #[tokio::test]
    async fn apply_does_not_overwrite_a_jar_the_player_put_there() {
        let temp = tempfile::tempdir().unwrap();
        let mods = temp.path().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("sodium.jar"), b"player build").unwrap();
        let new = lock(vec![entry("sodium.jar", b"modrinth build")]);

        let conflicts = apply(&http::client(), temp.path(), None, &new, &no_progress()).await.unwrap();

        assert_eq!(conflicts, [jar("sodium.jar")]);
        assert_eq!(std::fs::read(mods.join("sodium.jar")).unwrap(), b"player build");
    }

    fn names(entries: &[LockEntry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.filename.as_str()).collect()
    }

    /// A game folder whose `mods/` holds one file.
    fn folder_with(name: &str, content: &[u8]) -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let mods = temp.path().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join(name), content).unwrap();
        (temp, mods)
    }

    #[tokio::test]
    async fn a_jar_the_player_swapped_in_survives_the_mod_being_dropped() {
        // The lock says the launcher installed sodium.jar, but the file there now is another one.
        let (temp, mods) = folder_with("sodium.jar", b"player build");
        let old = lock(vec![entry("sodium.jar", b"modrinth build")]);

        apply(&http::client(), temp.path(), Some(&old), &lock(vec![]), &no_progress()).await.unwrap();

        assert_eq!(std::fs::read(mods.join("sodium.jar")).unwrap(), b"player build");
    }

    #[tokio::test]
    async fn a_jar_the_player_swapped_in_is_not_overwritten_by_an_update() {
        let (temp, mods) = folder_with("sodium.jar", b"player build");
        let old = lock(vec![entry("sodium.jar", b"old modrinth build")]);
        let new = lock(vec![entry("sodium.jar", b"new modrinth build")]);

        let conflicts = apply(&http::client(), temp.path(), Some(&old), &new, &no_progress()).await.unwrap();

        assert_eq!(conflicts, [jar("sodium.jar")]);
        assert_eq!(std::fs::read(mods.join("sodium.jar")).unwrap(), b"player build");
    }

    #[tokio::test]
    async fn the_launchers_own_old_build_is_replaced_by_an_update() {
        let (temp, mods) = folder_with("sodium.jar", b"old build");
        let (url, _) = crate::http::test_server::serve(crate::http::test_server::ok(b"new build")).await;
        let old = lock(vec![entry("sodium.jar", b"old build")]);
        let mut update = entry("sodium.jar", b"new build");
        update.url = url;

        let conflicts = apply(&http::client(), temp.path(), Some(&old), &lock(vec![update]), &no_progress()).await.unwrap();

        assert!(conflicts.is_empty());
        assert_eq!(std::fs::read(mods.join("sodium.jar")).unwrap(), b"new build");
    }

    #[test]
    fn set_aside_takes_conflicting_mods_out_of_the_installed_list() {
        let mut wanted = lock(vec![entry("a.jar", b"a"), entry("sodium.jar", b"m")]);
        set_aside(&mut wanted, &[jar("sodium.jar")]);
        assert_eq!(names(&wanted.entries), ["a.jar"]);
        assert_eq!(names(&wanted.conflicts), ["sodium.jar"]);

        retry_conflicts(&mut wanted);
        assert_eq!(names(&wanted.entries), ["a.jar", "sodium.jar"]);
        assert!(wanted.conflicts.is_empty());
    }

    #[tokio::test]
    async fn a_conflict_stays_the_players_file_on_every_later_sync() {
        let (temp, mods) = folder_with("sodium.jar", b"player build");
        let client = http::client();

        // The player adds the mod in the launcher: their file wins.
        let mut saved = lock(vec![entry("sodium.jar", b"modrinth build")]);
        let conflicts = apply(&client, temp.path(), None, &saved, &no_progress()).await.unwrap();
        set_aside(&mut saved, &conflicts);

        // Next launch, with the lock saved above as the record of what is installed.
        let mut next = saved.clone();
        retry_conflicts(&mut next);
        let conflicts = apply(&client, temp.path(), Some(&saved), &next, &no_progress()).await.unwrap();
        assert_eq!(conflicts, [jar("sodium.jar")]);
        assert_eq!(std::fs::read(mods.join("sodium.jar")).unwrap(), b"player build");

        // Then the player removes the mod in the launcher.
        apply(&client, temp.path(), Some(&saved), &lock(vec![]), &no_progress()).await.unwrap();
        assert_eq!(std::fs::read(mods.join("sodium.jar")).unwrap(), b"player build");
    }

    #[tokio::test]
    async fn apply_downloads_what_is_missing() {
        let temp = tempfile::tempdir().unwrap();
        let (url, _) = crate::http::test_server::serve(crate::http::test_server::ok(b"hello")).await;
        let mut wanted = entry("voicechat.jar", b"hello");
        wanted.url = url;

        apply(&http::client(), temp.path(), None, &lock(vec![wanted]), &no_progress()).await.unwrap();

        assert_eq!(std::fs::read(temp.path().join("mods").join("voicechat.jar")).unwrap(), b"hello");
    }

    #[test]
    fn lock_roundtrip() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(Lock::load(temp.path()), None);
        let saved = lock(vec![entry("a.jar", b"a")]);
        saved.save(temp.path()).unwrap();
        assert_eq!(Lock::load(temp.path()), Some(saved));
    }

    fn zip(kind: Kind, filename: &str, content: &[u8]) -> LockEntry {
        LockEntry { kind, ..entry(filename, content) }
    }

    fn placed(kind: Kind, filename: &str) -> Placed {
        Placed { kind, filename: filename.into() }
    }

    #[test]
    fn a_lock_with_only_mods_is_the_file_older_launchers_wrote() {
        let json = serde_json::to_value(lock(vec![entry("a.jar", b"a")])).unwrap();
        assert_eq!(json["entries"][0].get("kind"), None);
        // And what an older launcher wrote is read as mods.
        let read: Lock = serde_json::from_value(json).unwrap();
        assert_eq!(read.entries[0].kind, Kind::Mod);

        let temp = tempfile::tempdir().unwrap();
        let saved = lock(vec![zip(Kind::Resourcepack, "faithful.zip", b"f"), zip(Kind::Shader, "bsl.zip", b"b")]);
        saved.save(temp.path()).unwrap();
        assert_eq!(Lock::load(temp.path()), Some(saved.clone()));
        assert_eq!(names(&saved.of(Kind::Shader).cloned().collect::<Vec<_>>()), ["bsl.zip"]);
        assert_eq!(saved.of(Kind::Mod).count(), 0);
    }

    #[test]
    fn inputs_name_resource_packs_and_shaders() {
        let (packs, shaders) = (["faithful".to_string()], ["bsl".to_string()]);
        let extras = Extras { mods: &[], resourcepacks: &packs, shaders: &shaders, ..Extras::default() };
        assert_eq!(inputs(extras), ["resourcepack:faithful", "shader:bsl"]);
        assert_ne!(inputs(Extras { shaders: &[], ..extras }), inputs(extras));
    }

    fn asked(extras: Extras) -> Vec<(String, Kind)> {
        requests(extras).into_iter().map(|r| (r.project, r.kind)).collect()
    }

    #[test]
    fn one_shader_asks_for_iris_too() {
        let (mods, packs, shaders) = (["sodium".to_string()], ["faithful".to_string()], ["bsl".to_string()]);

        let without = Extras { mods: &mods, resourcepacks: &packs, shaders: &[], ..Extras::default() };
        assert_eq!(asked(without), [("sodium".to_string(), Kind::Mod), ("faithful".to_string(), Kind::Resourcepack)]);

        let with = Extras { shaders: &shaders, ..without };
        assert_eq!(asked(with), [
            ("sodium".to_string(), Kind::Mod),
            (IRIS_PROJECT.to_string(), Kind::Mod),
            ("faithful".to_string(), Kind::Resourcepack),
            ("bsl".to_string(), Kind::Shader),
        ]);
    }

    fn zip_version(filename: &str) -> ModrinthProjectVersion {
        let mut version = version("2", "release");
        version.files = serde_json::from_value(serde_json::json!([{
            "hashes": { "sha1": "x" }, "url": "https://cdn.example.invalid/x", "filename": filename, "primary": true, "size": 1
        }]))
        .unwrap();
        version
    }

    #[test]
    fn a_resource_pack_is_locked_as_a_zip_of_its_kind() {
        let wanted = Resolved { request: "faithful".into(), kind: Kind::Resourcepack, needed: false, version: Some(zip_version("Faithful 32x.zip")) };
        let lock = assemble_lock("1.21.11", vec![], vec![wanted], &HashMap::new()).unwrap();
        assert_eq!((lock.entries[0].kind, lock.entries[0].filename.as_str()), (Kind::Resourcepack, "Faithful 32x.zip"));
    }

    #[test]
    fn a_shader_whose_file_is_not_a_plain_zip_is_left_out() {
        let shader = |filename| Resolved { request: "bsl".into(), kind: Kind::Shader, needed: false, version: Some(zip_version(filename)) };
        for filename in ["../../startup/evil.zip", "bsl.jar", ".zip"] {
            let lock = assemble_lock("1.21.11", vec![], vec![shader(filename)], &HashMap::new()).unwrap();
            assert!(lock.entries.is_empty(), "{filename}");
            assert_eq!(lock.skipped, ["bsl"], "{filename}");
        }
    }

    #[tokio::test]
    async fn resource_packs_and_shaders_go_to_their_own_folders() {
        let temp = tempfile::tempdir().unwrap();
        let (pack_url, _) = crate::http::test_server::serve(crate::http::test_server::ok(b"textures")).await;
        let (shader_url, _) = crate::http::test_server::serve(crate::http::test_server::ok(b"shader")).await;
        let wanted = lock(vec![
            LockEntry { url: pack_url, ..zip(Kind::Resourcepack, "faithful.zip", b"textures") },
            LockEntry { url: shader_url, ..zip(Kind::Shader, "bsl.zip", b"shader") },
        ]);

        let conflicts = apply(&http::client(), temp.path(), None, &wanted, &no_progress()).await.unwrap();

        assert!(conflicts.is_empty());
        assert_eq!(std::fs::read(temp.path().join("resourcepacks").join("faithful.zip")).unwrap(), b"textures");
        assert_eq!(std::fs::read(temp.path().join("shaderpacks").join("bsl.zip")).unwrap(), b"shader");
        assert!(!temp.path().join("mods").join("faithful.zip").exists());
    }

    #[tokio::test]
    async fn a_dropped_resource_pack_is_removed_and_the_players_own_stay() {
        let temp = tempfile::tempdir().unwrap();
        let packs = temp.path().join("resourcepacks");
        std::fs::create_dir_all(&packs).unwrap();
        std::fs::write(packs.join("faithful.zip"), b"textures").unwrap();
        std::fs::write(packs.join("mine.zip"), b"mine").unwrap();
        let old = lock(vec![zip(Kind::Resourcepack, "faithful.zip", b"textures")]);
        assert_eq!(plan_sync(Some(&old), &lock(vec![])).remove, [placed(Kind::Resourcepack, "faithful.zip")]);

        apply(&http::client(), temp.path(), Some(&old), &lock(vec![]), &no_progress()).await.unwrap();

        assert!(!packs.join("faithful.zip").exists());
        assert_eq!(std::fs::read(packs.join("mine.zip")).unwrap(), b"mine");
    }

    #[tokio::test]
    async fn the_same_zip_name_in_two_folders_is_two_files() {
        let temp = tempfile::tempdir().unwrap();
        let packs = temp.path().join("resourcepacks");
        std::fs::create_dir_all(&packs).unwrap();
        std::fs::write(packs.join("pack.zip"), b"the player's").unwrap();
        let (url, _) = crate::http::test_server::serve(crate::http::test_server::ok(b"shader")).await;
        let mut wanted = lock(vec![
            zip(Kind::Resourcepack, "pack.zip", b"modrinth's"),
            LockEntry { url, ..zip(Kind::Shader, "pack.zip", b"shader") },
        ]);

        let conflicts = apply(&http::client(), temp.path(), None, &wanted, &no_progress()).await.unwrap();
        assert_eq!(conflicts, [placed(Kind::Resourcepack, "pack.zip")]);
        assert_eq!(std::fs::read(packs.join("pack.zip")).unwrap(), b"the player's");
        assert_eq!(std::fs::read(temp.path().join("shaderpacks").join("pack.zip")).unwrap(), b"shader");

        set_aside(&mut wanted, &conflicts);
        assert_eq!(wanted.entries.iter().map(Placed::of).collect::<Vec<_>>(), [placed(Kind::Shader, "pack.zip")]);
        assert_eq!(wanted.conflicts.iter().map(Placed::of).collect::<Vec<_>>(), [placed(Kind::Resourcepack, "pack.zip")]);
    }

    #[test]
    fn each_loader_gets_what_it_can_use_and_vanilla_no_mods() {
        let (mods, shaders) = (vec!["sodium".to_string()], vec!["bsl".to_string()]);
        let asked = |loader| {
            let extras = Extras { loader, mods: &mods, shaders: &shaders, ..Extras::default() };
            (requests(extras).into_iter().map(|request| request.project).collect::<Vec<_>>(), inputs(extras))
        };
        assert_eq!(asked(Loader::Fabric).0, ["sodium", IRIS_PROJECT, "bsl"]);
        assert_eq!(asked(Loader::NeoForge).0, ["sodium", IRIS_PROJECT, "bsl"]);
        assert_eq!(asked(Loader::Forge).0, ["sodium", "bsl"]);
        assert_eq!(asked(Loader::Vanilla).0, ["bsl"]);
        assert_ne!(asked(Loader::Forge).1, asked(Loader::NeoForge).1, "the lock of one does not serve the other");
    }

    #[test]
    fn the_search_only_shows_what_this_launcher_can_use() {
        assert_eq!(Kind::Mod.facets("1.21.11", Loader::Fabric), r#"[["project_type:mod"],["categories:fabric"],["versions:1.21.11"]]"#);
        assert_eq!(Kind::Mod.facets("26.4", Loader::NeoForge), r#"[["project_type:mod"],["categories:neoforge"],["versions:26.4"]]"#);
        assert_eq!(Kind::Resourcepack.facets("26.4", Loader::Forge), r#"[["project_type:resourcepack"],["versions:26.4"]]"#);
        assert_eq!(Kind::Shader.facets("26.4.1", Loader::Fabric), r#"[["project_type:shader"],["categories:iris"],["versions:26.4.1"]]"#);
    }

    #[tokio::test]
    async fn a_mod_is_turned_off_and_on_by_its_name_alone() {
        let (temp, mods) = folder_with("a.jar", b"a");
        lock(vec![entry("a.jar", b"a")]).save(temp.path()).unwrap();

        let off = set_enabled(temp.path(), "a.jar", false).unwrap().unwrap();
        assert!(off.entries[0].disabled);
        assert!(mods.join("a.jar.disabled").is_file() && !mods.join("a.jar").exists());
        assert_eq!(Lock::load(temp.path()), Some(off.clone()));
        // The next sync finds it where it is; nothing is downloaded again.
        assert!(apply(&http::client(), temp.path(), Some(&off), &off, &no_progress()).await.unwrap().is_empty());
        assert!(mods.join("a.jar.disabled").is_file());

        // The other way round, asked for by the instance and done by a sync.
        let on = lock(vec![entry("a.jar", b"a")]);
        apply(&http::client(), temp.path(), Some(&off), &on, &no_progress()).await.unwrap();
        assert!(mods.join("a.jar").is_file() && !mods.join("a.jar.disabled").exists());
        assert_eq!(set_enabled(temp.path(), "nada", false).unwrap(), None);
    }

    #[tokio::test]
    async fn a_mod_that_is_off_stays_off_when_updated_and_leaves_when_removed() {
        let (temp, mods) = folder_with("a-1.jar.disabled", b"1");
        let (url, _) = crate::http::test_server::serve(crate::http::test_server::ok(b"2")).await;
        let old = lock(vec![LockEntry { disabled: true, ..entry("a-1.jar", b"1") }]);
        let new = lock(vec![LockEntry { disabled: true, url, ..entry("a-2.jar", b"2") }]);
        apply(&http::client(), temp.path(), Some(&old), &new, &no_progress()).await.unwrap();
        assert!(mods.join("a-2.jar.disabled").is_file() && !mods.join("a-1.jar.disabled").exists() && !mods.join("a-2.jar").exists());

        apply(&http::client(), temp.path(), Some(&new), &lock(vec![]), &no_progress()).await.unwrap();
        assert_eq!(std::fs::read_dir(&mods).unwrap().count(), 0);
    }

    #[test]
    fn the_same_mod_from_the_two_sites_goes_in_once() {
        let mut theirs = version("9", "release");
        theirs.project_id = "curseforge:7".into();
        let titles = HashMap::from([("proj".to_string(), "Fabric API".to_string()), ("curseforge:7".to_string(), "fabric-api (Fabric)".to_string())]);
        let lock = assemble_lock("26.4", vec![], vec![resolved("proj", Some(version("2", "release"))), resolved("curseforge:7", Some(theirs))], &titles).unwrap();
        assert_eq!(names(&lock.entries), ["mod-2.jar"]);
        assert!(!same_title("Sodium", "Sodium Extra") && !same_title("(a)", "(b)"));
    }


    /// An instance from when the launcher had a pack, and the lock it left:
    /// two of the pack's Modrinth mods, the file it hosted, one of the player's.
    fn from_the_pack() -> (Instance, Lock) {
        let of_pack = |project: &str, slug: Option<&str>, filename: &str| LockEntry {
            project_id: project.into(),
            from_pack: true,
            slug: slug.map(str::to_string),
            ..entry(filename, filename.as_bytes())
        };
        let hosted = LockEntry { title: "Screen".into(), ..of_pack("url:screen-0.5.0.jar", None, "screen-0.5.0.jar") };
        let mut old = lock(vec![
            of_pack("9eGKb6K1", Some("simple-voice-chat"), "voicechat.jar"),
            of_pack("P7dR8mSH", Some("fabric-api"), "fabric-api.jar"),
            hosted,
            LockEntry { project_id: "AANobbMI".into(), ..entry("sodium.jar", b"sodium.jar") },
        ]);
        old.inputs = ["pack:simple-voice-chat", "pack:fabric-api", "pack-url:screen-0.5.0.jar@0123", "extra:AANobbMI"].map(String::from).to_vec();
        let mut instance = Instance::new("a".into(), "A".into(), "1.21.11".into());
        instance.extra_mods = vec!["AANobbMI".into()];
        (instance, old)
    }

    #[test]
    fn what_the_pack_installed_becomes_the_players() {
        let (mut instance, mut lock) = from_the_pack();
        assert!(keep_pack_mods(&mut instance, &mut lock));
        assert_eq!(instance.extra_mods, ["AANobbMI", "9eGKb6K1", "P7dR8mSH"]);
        assert_eq!(names(&lock.entries), ["voicechat.jar", "fabric-api.jar", "sodium.jar"], "the hosted file is the player's now");
        assert!(lock.entries.iter().all(|entry| !entry.from_pack && entry.slug.is_none()));
        assert_eq!(lock.inputs, ["extra:AANobbMI", "extra:9eGKb6K1", "extra:P7dR8mSH"], "nothing to ask Modrinth again");
        assert!(!keep_pack_mods(&mut instance, &mut lock), "done once");
    }

    #[test]
    fn a_dependency_of_the_pack_does_not_become_an_extra() {
        let (mut instance, mut lock) = from_the_pack();
        lock.entries[1].needed = true;
        lock.entries[1].slug = None;
        assert!(keep_pack_mods(&mut instance, &mut lock));
        assert_eq!(instance.extra_mods, ["AANobbMI", "9eGKb6K1"]);
        assert!(lock.entries[1].needed && !lock.entries[1].from_pack);
    }

    #[test]
    fn a_pack_mod_turned_off_stays_off() {
        let (mut instance, mut lock) = from_the_pack();
        instance.disabled = vec!["simple-voice-chat".into(), "url:Screen".into()];
        keep_pack_mods(&mut instance, &mut lock);
        assert_eq!(instance.disabled, ["9eGKb6K1"]);
    }

    #[test]
    fn a_pending_change_is_still_asked_for() {
        let (mut instance, mut lock) = from_the_pack();
        instance.extra_mods.push("novo".into());
        assert!(keep_pack_mods(&mut instance, &mut lock));
        assert!(!lock.inputs.contains(&"extra:novo".to_string()), "the next sync has to look for it: {:?}", lock.inputs);
    }

    #[test]
    fn a_migration_cut_short_finishes() {
        let (mut instance, mut lock) = from_the_pack();
        let before = lock.clone();
        keep_pack_mods(&mut instance, &mut lock);
        // `instance.json` was written, the lock was not.
        let mut again = before;
        assert!(keep_pack_mods(&mut instance, &mut again));
        assert_eq!(instance.extra_mods, ["AANobbMI", "9eGKb6K1", "P7dR8mSH"]);
        assert_eq!(again.inputs, lock.inputs, "and still asks nobody");
    }
    #[tokio::test]
    #[ignore = "talks to Modrinth"]
    async fn live_modrinth_resolves_a_resource_pack_and_a_shader() {
        let client = http::client();
        for (kind, query) in [(Kind::Resourcepack, "faithful"), (Kind::Shader, "complementary")] {
            let found = search(&client, Source::Modrinth, kind, query, "1.21.11", Loader::Fabric, 0).await.unwrap();
            let hit = found.hits.first().expect("a hit");
            println!("{kind:?}: {} ({})", hit.title.as_deref().unwrap_or("?"), hit.project_id);
            let projects = [hit.project_id.to_string()];
            let extras = match kind {
                Kind::Resourcepack => Extras { resourcepacks: &projects, ..Extras::default() },
                _ => Extras { shaders: &projects, ..Extras::default() },
            };
            let lock = resolve(&client, extras, "1.21.11", None).await.unwrap();
            for entry in &lock.entries {
                println!("  {:?} {} -> {}/{}", entry.kind, entry.title, entry.kind.folder(), entry.filename);
            }
            assert!(lock.skipped.is_empty(), "{:?}", lock.skipped);
            assert_eq!(lock.of(kind).count(), 1);
            assert_eq!(lock.of(Kind::Mod).any(|entry| entry.project_id == IRIS_PROJECT), kind == Kind::Shader);
        }
    }
}
