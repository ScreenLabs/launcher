//! Mods: the pack's and the player's extras, both from Modrinth.
//!
//! The pack and the config name Modrinth *projects*. For the chosen Minecraft
//! version they are resolved to files once and written to `pack.lock.json`
//! in the game folder. The lock is also the list of jars the launcher owns:
//! a jar in `mods/` that is not in the lock belongs to the player and is
//! never touched.

use std::{
    collections::{HashMap, HashSet, VecDeque},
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
    http::{self, DownloadError},
    install::{Progress, ProgressUpdate},
    pack::{Pack, PackModSource, is_plain_jar_name},
};

pub const LOCK_FILE: &str = "pack.lock.json";
const MODRINTH_API: &str = "https://api.modrinth.com/v2";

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
    /// Mods left out because `mods/` already has a file of the player's with
    /// that name. They are not installed, and the file is never touched.
    #[serde(default)]
    pub conflicts: Vec<LockEntry>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct LockEntry {
    pub project_id: String,
    pub title: String,
    pub version_id: String,
    pub version_number: String,
    pub filename: String,
    pub sha1: String,
    pub url: String,
    /// Part of the pack (or needed by it): cannot be removed by the player.
    pub from_pack: bool,
}

impl Lock {
    pub fn load(instance: &Path) -> Option<Lock> {
        read_json(&instance.join(LOCK_FILE))
    }

    pub fn save(&self, instance: &Path) -> io::Result<()> {
        write_json_atomic(&instance.join(LOCK_FILE), self)
    }
}

#[derive(thiserror::Error, Debug)]
pub enum ModsError {
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("o mod '{project}' do pack ainda não tem versão para o Minecraft {mc_version}")]
    PackModUnavailable { project: String, mc_version: String },
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("o Modrinth devolveu um nome de arquivo inválido: {0}")]
    UnsafeFilename(String),
    #[error("dois mods do pack usam o mesmo arquivo: {0}")]
    DuplicateFile(String),
}

/// Chooses the file to install among a project's versions (newest first, as
/// Modrinth lists them). With a pin, exactly that `version_number`. Without,
/// the newest release; a beta only when there is no release, never an alpha.
pub fn pick_version<'a>(
    versions: &'a [ModrinthProjectVersion],
    pin: Option<&str>,
) -> Option<&'a ModrinthProjectVersion> {
    if let Some(pin) = pin {
        return versions.iter().find(|version| version.version_number.as_deref() == Some(pin));
    }
    let newest_of = |kind| versions.iter().find(|version| version.version_type == Some(kind));
    newest_of(ModrinthVersionType::Release).or_else(|| newest_of(ModrinthVersionType::Beta))
}

/// Like [`pick_version`], but stays on the version already installed
/// (`kept_version_id`) while Modrinth still lists it. A pin wins over both.
pub fn pick_version_keeping<'a>(
    versions: &'a [ModrinthProjectVersion],
    pin: Option<&str>,
    kept_version_id: Option<&str>,
) -> Option<&'a ModrinthProjectVersion> {
    let kept = kept_version_id.filter(|_| pin.is_none()).and_then(|id| versions.iter().find(|version| &*version.id == id));
    kept.or_else(|| pick_version(versions, pin))
}

/// One requested project after asking Modrinth.
pub(crate) struct Resolved {
    /// Slug or id it was asked for by.
    pub request: String,
    pub from_pack: bool,
    pub version: Option<ModrinthProjectVersion>,
}

/// Turns what Modrinth answered into a lock. A pack mod without a build is
/// an error, because the pack is not usable without it; an extra without a
/// build is only left out and listed in `skipped`.
pub(crate) fn assemble_lock(
    mc_version: &str,
    inputs: Vec<String>,
    resolved: Vec<Resolved>,
    titles: &HashMap<String, String>,
) -> Result<Lock, ModsError> {
    let mut lock = Lock { mc_version: mc_version.to_string(), inputs, entries: Vec::new(), skipped: Vec::new(), conflicts: Vec::new() };

    for Resolved { request, from_pack, version } in resolved {
        let file = version.as_ref().and_then(|v| v.files.iter().find(|f| f.primary).or_else(|| v.files.first()));
        let (Some(version), Some(file)) = (&version, file) else {
            if from_pack {
                return Err(ModsError::PackModUnavailable { project: request, mc_version: mc_version.to_string() });
            }
            lock.skipped.push(request);
            continue;
        };
        if !is_plain_jar_name(&file.filename) {
            return Err(ModsError::UnsafeFilename(file.filename.to_string()));
        }

        // The same project can be asked for twice: as a pack mod and as an
        // extra, or as a dependency of two mods.
        if let Some(existing) = lock.entries.iter_mut().find(|entry| *entry.project_id == *version.project_id) {
            existing.from_pack |= from_pack;
            continue;
        }

        lock.entries.push(LockEntry {
            project_id: version.project_id.to_string(),
            title: titles.get(&*version.project_id).cloned().unwrap_or(request),
            version_id: version.id.to_string(),
            version_number: version.version_number.as_deref().unwrap_or_default().to_string(),
            filename: file.filename.to_string(),
            sha1: file.hashes.sha1.to_string(),
            url: file.url.to_string(),
            from_pack,
        });
    }

    Ok(lock)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SyncPlan {
    /// Jars the launcher installed before and that are no longer wanted.
    pub remove: Vec<String>,
}

pub fn plan_sync(old: Option<&Lock>, new: &Lock) -> SyncPlan {
    let wanted: HashSet<&str> = new.entries.iter().map(|entry| entry.filename.as_str()).collect();
    let remove = old
        .into_iter()
        .flat_map(|old| &old.entries)
        .filter(|entry| !wanted.contains(entry.filename.as_str()))
        .map(|entry| entry.filename.clone())
        .collect();
    SyncPlan { remove }
}

/// Makes `mods/` match `new`: removes what `old` installed and `new` dropped,
/// downloads what is missing. Returns the file names it refused to overwrite
/// because the player put a different jar with that name there.
///
/// A file is the launcher's to remove or replace only while it is still,
/// byte for byte, the one `old` recorded. Anything else in `mods/` is the
/// player's, whatever its name.
pub(crate) async fn apply(
    client: &reqwest::Client,
    instance: &Path,
    old: Option<&Lock>,
    new: &Lock,
    progress: &Progress,
) -> Result<Vec<String>, ModsError> {
    let mods = instance.join("mods");
    std::fs::create_dir_all(&mods).map_err(|source| ModsError::Io { path: mods.clone(), source })?;

    let installed_before: HashMap<&str, &str> =
        old.into_iter().flat_map(|old| &old.entries).map(|entry| (entry.filename.as_str(), entry.sha1.as_str())).collect();
    let still_ours = |name: &str, path: &Path| {
        installed_before.get(name).is_some_and(|recorded| http::sha1_file(path).is_ok_and(|actual| actual.eq_ignore_ascii_case(recorded)))
    };

    for name in plan_sync(old, new).remove {
        if !is_plain_jar_name(&name) {
            continue;
        }
        let path = mods.join(&name);
        if path.exists() && !still_ours(&name, &path) {
            log::warn!("{name} em mods/ não é mais o arquivo que o launcher instalou; deixei como está");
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
        if !is_plain_jar_name(&entry.filename) {
            return Err(ModsError::UnsafeFilename(entry.filename.clone()));
        }
        let dest = mods.join(&entry.filename);
        if dest.exists() {
            if http::sha1_file(&dest).is_ok_and(|actual| actual.eq_ignore_ascii_case(&entry.sha1)) {
                continue;
            }
            if !still_ours(&entry.filename, &dest) {
                conflicts.push(entry.filename.clone());
                continue;
            }
        }
        missing.push((entry, dest));
    }

    let total = missing.len() as u64;
    for (done, (entry, dest)) in missing.into_iter().enumerate() {
        progress(ProgressUpdate { label: "Baixando mods", done: done as u64, total });
        http::download(client, &entry.url, &dest, Some(&entry.sha1)).await?;
    }
    Ok(conflicts)
}

/// Takes the mods `apply` refused to install out of the installed list, so
/// the lock never claims a file of the player's as the launcher's.
pub(crate) fn set_aside(lock: &mut Lock, conflicts: &[String]) {
    let (conflicting, installed) = std::mem::take(&mut lock.entries).into_iter().partition(|entry| conflicts.contains(&entry.filename));
    lock.entries = installed;
    lock.conflicts = conflicting;
}

/// Puts the mods set aside last time back in line: the player may have
/// removed their own file since.
pub(crate) fn retry_conflicts(lock: &mut Lock) {
    lock.entries.append(&mut lock.conflicts);
}

/// What was asked for in `mc_version`, as a list that changes whenever the
/// answer could.
pub(crate) fn inputs(pack: &Pack, extras: &[String], mc_version: &str) -> Vec<String> {
    let pack_mods = pack.mods.iter().filter(|m| m.applies_to(mc_version)).map(|m| match &m.source {
        PackModSource::Modrinth { modrinth, version: Some(version) } => format!("pack:{modrinth}@{version}"),
        PackModSource::Modrinth { modrinth, version: None } => format!("pack:{modrinth}"),
        PackModSource::Url { filename, sha1, .. } => format!("pack-url:{filename}@{sha1}"),
    });
    pack_mods.chain(extras.iter().map(|extra| format!("extra:{extra}"))).collect()
}

/// One Modrinth project to look up.
pub(crate) struct Request {
    pub project: String,
    pub pin: Option<String>,
    pub from_pack: bool,
}

/// What to ask Modrinth for in `mc_version`: the pack's Modrinth mods that
/// are for this version, then the player's extras.
pub(crate) fn requests(pack: &Pack, extras: &[String], mc_version: &str) -> Vec<Request> {
    let pack_mods = pack.mods.iter().filter(|m| m.applies_to(mc_version)).filter_map(|m| match &m.source {
        PackModSource::Modrinth { modrinth, version } => Some(Request { project: modrinth.clone(), pin: version.clone(), from_pack: true }),
        PackModSource::Url { .. } => None,
    });
    pack_mods.chain(extras.iter().map(|extra| Request { project: extra.clone(), pin: None, from_pack: false })).collect()
}

/// The pack's mods that come from a fixed address, as lock entries. There is
/// nothing to ask anyone: the pack already says which file and which hash.
pub(crate) fn direct_entries(pack: &Pack, mc_version: &str) -> Vec<LockEntry> {
    let entry = |m: &crate::pack::PackMod| match &m.source {
        PackModSource::Url { url, sha1, filename, name, version } => Some(LockEntry {
            project_id: format!("url:{filename}"),
            title: name.clone().unwrap_or_else(|| filename.trim_end_matches(".jar").to_string()),
            version_id: sha1.clone(),
            version_number: version.clone().unwrap_or_default(),
            filename: filename.clone(),
            sha1: sha1.clone(),
            url: url.clone(),
            from_pack: true,
        }),
        PackModSource::Modrinth { .. } => None,
    };
    pack.mods.iter().filter(|m| m.applies_to(mc_version)).filter_map(entry).collect()
}

/// Adds the fixed-address mods to a lock. Two mods writing the same file in
/// `mods/` is a mistake in the pack, not something to pick a winner for.
pub(crate) fn merge_direct(lock: &mut Lock, direct: Vec<LockEntry>) -> Result<(), ModsError> {
    for entry in direct {
        if lock.entries.iter().any(|existing| existing.filename.eq_ignore_ascii_case(&entry.filename)) {
            return Err(ModsError::DuplicateFile(entry.filename));
        }
        lock.entries.push(entry);
    }
    Ok(())
}

async fn project_versions(
    client: &reqwest::Client,
    project: &str,
    mc_version: &str,
) -> Result<Vec<ModrinthProjectVersion>, DownloadError> {
    let url = format!("{MODRINTH_API}/project/{project}/version");
    let request_error = |source| DownloadError::Request { url: url.clone(), source };
    let response = client
        .get(&url)
        .query(&[("game_versions", format!("[\"{mc_version}\"]")), ("loaders", "[\"fabric\"]".to_string())])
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

async fn project_titles(client: &reqwest::Client, ids: &[String]) -> HashMap<String, String> {
    if ids.is_empty() {
        return HashMap::new();
    }
    let ids_json = serde_json::to_string(ids).unwrap_or_default();
    let response = client.get(format!("{MODRINTH_API}/projects")).query(&[("ids", ids_json)]).send().await;
    let Ok(response) = response else { return HashMap::new() };
    let Ok(ModrinthProjectsResponse(projects)) = response.json().await else { return HashMap::new() };
    projects.iter().filter_map(|p| Some((p.id.to_string(), p.title.as_ref()?.to_string()))).collect()
}

/// Asks Modrinth which files the pack and the extras need for `mc_version`,
/// following required dependencies.
///
/// `keep` is the lock in effect: mods in it stay on the version they have,
/// so changing the list of extras does not update everything else.
pub async fn resolve(
    client: &reqwest::Client,
    pack: &Pack,
    extras: &[String],
    mc_version: &str,
    keep: Option<&Lock>,
) -> Result<Lock, ModsError> {
    let kept: HashMap<&str, &str> = keep
        .into_iter()
        .filter(|lock| lock.mc_version == mc_version)
        .flat_map(|lock| &lock.entries)
        .map(|entry| (entry.project_id.as_str(), entry.version_id.as_str()))
        .collect();

    let mut queue: VecDeque<Request> = requests(pack, extras, mc_version).into();

    let mut asked: HashSet<String> = HashSet::new();
    let mut resolved = Vec::new();
    while let Some(request) = queue.pop_front() {
        if !asked.insert(request.project.clone()) {
            continue;
        }
        let versions = project_versions(client, &request.project, mc_version).await?;
        let kept_version = versions.first().and_then(|version| kept.get(&*version.project_id).copied());
        let version = pick_version_keeping(&versions, request.pin.as_deref(), kept_version).cloned();
        if let Some(version) = &version {
            asked.insert(version.project_id.to_string());
            for dependency in version.dependencies.iter().flatten() {
                if dependency.dependency_type == ModrinthDependencyType::Required
                    && let Some(project) = &dependency.project_id
                {
                    queue.push_back(Request { project: project.to_string(), pin: None, from_pack: request.from_pack });
                }
            }
        }
        resolved.push(Resolved { request: request.project, from_pack: request.from_pack, version });
    }

    let ids: Vec<String> = resolved.iter().filter_map(|r| Some(r.version.as_ref()?.project_id.to_string())).collect();
    let titles = project_titles(client, &ids).await;
    let mut lock = assemble_lock(mc_version, inputs(pack, extras, mc_version), resolved, &titles)?;
    merge_direct(&mut lock, direct_entries(pack, mc_version))?;
    Ok(lock)
}

/// Brings the game folder's mods up to date and returns the lock in effect.
/// The existing lock is reused unless the request changed or `refresh` is
/// set, so mods do not update behind the player's back.
pub async fn sync(
    client: &reqwest::Client,
    instance: &Path,
    pack: &Pack,
    extras: &[String],
    mc_version: &str,
    refresh: bool,
    progress: &Progress,
) -> Result<Lock, ModsError> {
    let old = Lock::load(instance);
    let wanted = inputs(pack, extras, mc_version);
    let reusable = old.as_ref().filter(|old| !refresh && old.mc_version == mc_version && old.inputs == wanted);

    let mut new = match reusable {
        Some(old) => old.clone(),
        None => {
            progress(ProgressUpdate { label: "Conferindo mods", done: 0, total: 0 });
            resolve(client, pack, extras, mc_version, old.as_ref().filter(|_| !refresh)).await?
        },
    };

    retry_conflicts(&mut new);
    let conflicts = apply(client, instance, old.as_ref(), &new, progress).await?;
    for conflict in &conflicts {
        log::warn!("{conflict} já existe em mods/ e não foi instalado pelo launcher; deixei como está");
    }
    set_aside(&mut new, &conflicts);
    new.save(instance).map_err(|source| ModsError::Io { path: instance.join(LOCK_FILE), source })?;
    Ok(new)
}

/// Searches Fabric mods on Modrinth that have a build for `mc_version`.
pub async fn search(
    client: &reqwest::Client,
    query: &str,
    mc_version: &str,
    offset: usize,
) -> Result<ModrinthSearchResult, ModsError> {
    let url = MODRINTH_SEARCH_URL.to_string();
    let request_error = |source| DownloadError::Request { url: url.clone(), source };
    let facets = format!("[[\"project_type:mod\"],[\"categories:fabric\"],[\"versions:{mc_version}\"]]");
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
    use crate::{http::sha1_bytes, install::no_progress};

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
        assert_eq!(pick_version(&versions, None).unwrap().version_number.as_deref(), Some("2"));
    }

    #[test]
    fn pick_version_takes_beta_when_there_is_no_release() {
        let versions = [version("3", "alpha"), version("2", "beta"), version("1", "beta")];
        assert_eq!(pick_version(&versions, None).unwrap().version_number.as_deref(), Some("2"));
    }

    #[test]
    fn pick_version_never_takes_alpha_by_itself() {
        assert!(pick_version(&[version("1", "alpha")], None).is_none());
        assert!(pick_version(&[], None).is_none());
    }

    #[test]
    fn pick_version_honours_pin() {
        let versions = [version("3", "release"), version("2", "alpha"), version("1", "release")];
        assert_eq!(pick_version(&versions, Some("2")).unwrap().version_number.as_deref(), Some("2"));
    }

    #[test]
    fn keeping_stays_on_the_installed_version() {
        let versions = [version("3", "release"), version("2", "release"), version("1", "beta")];
        let picked = |pin, kept| pick_version_keeping(&versions, pin, kept).and_then(|v| v.version_number.as_deref());
        assert_eq!(picked(None, Some("id-2")), Some("2"));
        assert_eq!(picked(None, Some("id-1")), Some("1"));
        assert_eq!(picked(None, Some("id-gone")), Some("3"));
        assert_eq!(picked(None, None), Some("3"));
        assert_eq!(picked(Some("3"), Some("id-2")), Some("3"));
    }

    #[test]
    fn pick_version_none_when_pin_missing() {
        assert!(pick_version(&[version("3", "release")], Some("9")).is_none());
    }

    #[test]
    fn real_voicechat_answer_picks_a_release_jar() {
        let versions = voicechat_fixture();
        let picked = pick_version(&versions, None).unwrap();
        assert_eq!(picked.version_type, Some(ModrinthVersionType::Release));
        assert_eq!(picked.version_number.as_deref(), Some("fabric-1.21.11-2.6.22"));
        assert!(picked.files.iter().any(|f| f.primary && f.filename.ends_with(".jar")));
    }

    fn resolved(request: &str, from_pack: bool, version: Option<ModrinthProjectVersion>) -> Resolved {
        Resolved { request: request.into(), from_pack, version }
    }

    #[test]
    fn lock_is_assembled_from_answers() {
        let titles = HashMap::from([("proj".to_string(), "Simple Voice Chat".to_string())]);
        let lock = assemble_lock(
            "1.21.11",
            vec!["pack:simple-voice-chat".into()],
            vec![resolved("simple-voice-chat", true, Some(version("2", "release")))],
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
                from_pack: true,
            }]
        );
        assert!(lock.skipped.is_empty());
    }

    #[test]
    fn pack_mod_without_build_is_an_error() {
        let result = assemble_lock("26.4.1", vec![], vec![resolved("simple-voice-chat", true, None)], &HashMap::new());
        assert!(matches!(
            result,
            Err(ModsError::PackModUnavailable { project, mc_version }) if project == "simple-voice-chat" && mc_version == "26.4.1"
        ));
    }

    #[test]
    fn extra_without_build_is_skipped() {
        let lock = assemble_lock("26.4.1", vec![], vec![resolved("sodium", false, None)], &HashMap::new()).unwrap();
        assert!(lock.entries.is_empty());
        assert_eq!(lock.skipped, ["sodium"]);
    }

    #[test]
    fn same_project_asked_twice_is_installed_once_and_stays_pack_owned() {
        let lock = assemble_lock(
            "1.21.11",
            vec![],
            vec![
                resolved("proj", false, Some(version("2", "release"))),
                resolved("simple-voice-chat", true, Some(version("2", "release"))),
            ],
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(lock.entries.len(), 1);
        assert!(lock.entries[0].from_pack);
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
        let result = assemble_lock("1.21.11", vec![], vec![resolved("proj", false, Some(evil))], &HashMap::new());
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
            from_pack: false,
        }
    }

    fn lock(entries: Vec<LockEntry>) -> Lock {
        Lock { mc_version: "1.21.11".into(), inputs: vec![], entries, skipped: vec![], conflicts: vec![] }
    }

    #[test]
    fn plan_sync_never_removes_unlocked_files() {
        let old = lock(vec![entry("a.jar", b"a"), entry("kept.jar", b"k")]);
        let new = lock(vec![entry("b.jar", b"b"), entry("kept.jar", b"k")]);
        assert_eq!(plan_sync(Some(&old), &new), SyncPlan { remove: vec!["a.jar".into()] });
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

        assert_eq!(conflicts, ["sodium.jar"]);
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

        assert_eq!(conflicts, ["sodium.jar"]);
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
        set_aside(&mut wanted, &["sodium.jar".to_string()]);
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
        assert_eq!(conflicts, ["sodium.jar"]);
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

    fn pack_with(mods: serde_json::Value) -> Pack {
        let mut value: serde_json::Value = serde_json::from_str(include_str!("../../../pack/screen.json")).unwrap();
        value["mods"] = mods;
        Pack::parse(&value.to_string()).unwrap()
    }

    fn screen_mod(sha1: &str) -> serde_json::Value {
        serde_json::json!({ "url": "https://example.com/screen-0.1.0.jar", "sha1": sha1, "filename": "screen-0.1.0.jar",
                            "name": "Screen", "version": "0.1.0", "minecraft": ["1.21.11"] })
    }

    const SHA_A: &str = "0123456789abcdef0123456789abcdef01234567";
    const SHA_B: &str = "89abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn inputs_change_with_pin_and_extras() {
        let pack = pack_with(serde_json::json!([{ "modrinth": "simple-voice-chat" }]));
        let base = inputs(&pack, &[], "1.21.11");
        assert_eq!(base, ["pack:simple-voice-chat"]);
        assert_ne!(inputs(&pack, &["sodium".into()], "1.21.11"), base);
        let pinned = pack_with(serde_json::json!([{ "modrinth": "simple-voice-chat", "version": "fabric-1.21.11-2.6.22" }]));
        assert_eq!(inputs(&pinned, &[], "1.21.11"), ["pack:simple-voice-chat@fabric-1.21.11-2.6.22"]);
    }

    #[test]
    fn inputs_leave_out_mods_of_other_versions() {
        let pack = pack_with(serde_json::json!([
            { "modrinth": "simple-voice-chat" },
            { "modrinth": "fabric-api", "minecraft": ["1.21.11"] },
            screen_mod(SHA_A)
        ]));
        assert_eq!(inputs(&pack, &[], "26.4"), ["pack:simple-voice-chat"]);
        assert_eq!(
            inputs(&pack, &["sodium".into()], "1.21.11"),
            ["pack:simple-voice-chat", "pack:fabric-api", &format!("pack-url:screen-0.1.0.jar@{SHA_A}"), "extra:sodium"]
        );
    }

    #[test]
    fn inputs_change_when_a_url_mod_changes_its_sha1() {
        let before = inputs(&pack_with(serde_json::json!([screen_mod(SHA_A)])), &[], "1.21.11");
        let after = inputs(&pack_with(serde_json::json!([screen_mod(SHA_B)])), &[], "1.21.11");
        assert_ne!(before, after);
    }

    #[test]
    fn requests_skip_pack_mods_of_other_versions_and_url_mods() {
        let pack = pack_with(serde_json::json!([
            { "modrinth": "simple-voice-chat", "version": "fabric-1.21.11-2.6.22" },
            { "modrinth": "fabric-api", "minecraft": ["1.21.11"] },
            screen_mod(SHA_A)
        ]));
        let old: Vec<_> = requests(&pack, &["sodium".into()], "26.4").into_iter().map(|r| (r.project, r.pin, r.from_pack)).collect();
        assert_eq!(old, [
            ("simple-voice-chat".to_string(), Some("fabric-1.21.11-2.6.22".to_string()), true),
            ("sodium".to_string(), None, false)
        ]);
        assert_eq!(requests(&pack, &[], "1.21.11").len(), 2);
    }

    #[test]
    fn direct_entries_are_pack_mods_keyed_by_filename() {
        let pack = pack_with(serde_json::json!([screen_mod(SHA_A)]));
        let entries = direct_entries(&pack, "1.21.11");
        assert_eq!(entries.len(), 1);
        let entry = &entries[0];
        assert_eq!((entry.project_id.as_str(), entry.title.as_str(), entry.version_number.as_str()), ("url:screen-0.1.0.jar", "Screen", "0.1.0"));
        assert_eq!(
            (entry.filename.as_str(), entry.sha1.as_str(), entry.url.as_str()),
            ("screen-0.1.0.jar", SHA_A, "https://example.com/screen-0.1.0.jar")
        );
        assert!(entry.from_pack);
        assert!(direct_entries(&pack, "26.4").is_empty());
    }

    #[test]
    fn a_url_mod_without_a_name_is_called_by_its_file() {
        let mut nameless = screen_mod(SHA_A);
        nameless.as_object_mut().unwrap().remove("name");
        nameless.as_object_mut().unwrap().remove("version");
        let entry = direct_entries(&pack_with(serde_json::json!([nameless])), "1.21.11").remove(0);
        assert_eq!((entry.title.as_str(), entry.version_number.as_str()), ("screen-0.1.0", ""));
    }

    #[test]
    fn two_pack_mods_with_the_same_file_are_an_error() {
        let pack = pack_with(serde_json::json!([screen_mod(SHA_A)]));
        let mut lock = Lock { mc_version: "1.21.11".into(), entries: direct_entries(&pack, "1.21.11"), ..Lock::default() };
        let again = direct_entries(&pack, "1.21.11");
        assert!(matches!(merge_direct(&mut lock, again), Err(ModsError::DuplicateFile(name)) if name == "screen-0.1.0.jar"));
    }
}
