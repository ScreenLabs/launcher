//! CurseForge, answered in the shapes the rest of the launcher already uses
//! for Modrinth. A project of CurseForge is told apart by its id, which
//! starts with [`PREFIX`].
//!
//! Their API only answers to a key. The launcher's own comes from
//! `SCREEN_CURSEFORGE_KEY` at build time; a debug build also reads it from the
//! environment it runs in. A build without one has no CurseForge.

use std::{collections::HashMap, sync::Arc};

use schema::modrinth::{
    ModrinthDependency, ModrinthDependencyType, ModrinthFile, ModrinthHashes, ModrinthHit, ModrinthProjectType,
    ModrinthProjectVersion, ModrinthSearchResult, ModrinthVersionType,
};
use serde::{Deserialize, de::DeserializeOwned};

use crate::{http::DownloadError, loader::Loader, mods::Kind};

pub const PREFIX: &str = "curseforge:";
/// Where the pictures of their projects are.
pub(crate) const PICTURES: &str = "https://media.forgecdn.net/";
const API: &str = "https://api.curseforge.com/v1";
const MINECRAFT: &str = "432";
const PAGE: usize = 20;
/// They answer nothing past this many results.
const LAST_RESULT: usize = 10_000;

/// An empty variable (a CI secret that is not set) counts as missing.
const OWN_KEY: Option<&str> = match option_env!("SCREEN_CURSEFORGE_KEY") {
    Some(key) if !key.is_empty() => Some(key),
    _ => None,
};

/// The number CurseForge knows the project by. `None`: it is not one of theirs.
pub fn id(project: &str) -> Option<u64> {
    project.strip_prefix(PREFIX)?.parse().ok()
}

fn named(id: u64) -> Arc<str> {
    format!("{PREFIX}{id}").into()
}

pub struct CurseForge {
    api: String,
    key: String,
}

/// Whether this build can ask CurseForge anything.
pub fn available() -> bool {
    CurseForge::configured().is_some()
}

#[derive(Deserialize)]
struct Answer<T> {
    data: T,
    pagination: Option<Pagination>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pagination {
    total_count: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    id: u64,
    name: String,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    download_count: f64,
    #[serde(default)]
    links: Option<Links>,
    #[serde(default)]
    authors: Vec<Author>,
    #[serde(default)]
    logo: Option<Logo>,
    /// False when the author only lets it be downloaded from the site.
    #[serde(default)]
    allow_mod_distribution: Option<bool>,
}

impl Project {
    fn picture(&self) -> Option<&str> {
        self.logo.as_ref()?.thumbnail_url.as_deref().filter(|url| !url.is_empty())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Links {
    website_url: Option<String>,
}

#[derive(Deserialize)]
struct Author {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Logo {
    thumbnail_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    id: u64,
    mod_id: u64,
    display_name: String,
    file_name: String,
    release_type: u8,
    file_date: String,
    #[serde(default)]
    file_length: usize,
    /// Missing when the author only lets it be downloaded from the site.
    download_url: Option<String>,
    #[serde(default)]
    hashes: Vec<Hash>,
    #[serde(default)]
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Hash {
    value: String,
    algo: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dependency {
    mod_id: u64,
    relation_type: u8,
}

impl File {
    /// `None` for a file that can't be downloaded and checked.
    fn version(self) -> Option<ModrinthProjectVersion> {
        const SHA1: u8 = 1;
        const REQUIRED: u8 = 3;
        let url = self.download_url.filter(|url| !url.is_empty())?;
        let sha1 = self.hashes.into_iter().find(|hash| hash.algo == SHA1)?.value;
        let name = self.display_name.trim();
        let name = name.strip_suffix(".jar").or_else(|| name.strip_suffix(".zip")).unwrap_or(name);
        let needs = self.dependencies.iter().filter(|dependency| dependency.relation_type == REQUIRED);
        Some(ModrinthProjectVersion {
            game_versions: None,
            loaders: None,
            id: self.id.to_string().into(),
            project_id: named(self.mod_id),
            name: None,
            version_number: Some(name.into()),
            date_published: Some(self.file_date.into()),
            dependencies: Some(
                needs
                    .map(|dependency| ModrinthDependency {
                        version_id: None,
                        project_id: Some(named(dependency.mod_id)),
                        file_name: None,
                        dependency_type: ModrinthDependencyType::Required,
                    })
                    .collect(),
            ),
            version_type: Some(match self.release_type {
                1 => ModrinthVersionType::Release,
                2 => ModrinthVersionType::Beta,
                _ => ModrinthVersionType::Alpha,
            }),
            status: None,
            files: [ModrinthFile {
                hashes: ModrinthHashes { sha1: sha1.into(), sha512: None },
                url: url.into(),
                filename: self.file_name.into(),
                primary: true,
                size: self.file_length,
            }]
            .into(),
        })
    }
}

fn hit(project: Project, kind: Kind) -> ModrinthHit {
    let page = project.links.as_ref().and_then(|links| links.website_url.as_deref());
    ModrinthHit {
        icon_url: project.picture().map(Into::into),
        page_only: page.filter(|page| project.allow_mod_distribution == Some(false) && page.starts_with("https://")).map(Into::into),
        title: Some(project.name.into()),
        description: project.summary.map(Into::into),
        client_side: None,
        server_side: None,
        project_type: match kind {
            Kind::Mod => ModrinthProjectType::Mod,
            Kind::Resourcepack => ModrinthProjectType::Resourcepack,
            Kind::Shader => ModrinthProjectType::Shader,
        },
        downloads: project.download_count as u64,
        project_id: named(project.id),
        author: project.authors.into_iter().next().map(|author| author.name).unwrap_or_default().into(),
        display_categories: None,
    }
}

impl CurseForge {
    pub fn configured() -> Option<CurseForge> {
        let at_run = || std::env::var("SCREEN_CURSEFORGE_KEY").ok().filter(|key| cfg!(debug_assertions) && !key.is_empty());
        let key = OWN_KEY.map(str::to_string).or_else(at_run)?;
        Some(CurseForge { api: API.into(), key })
    }

    #[cfg(test)]
    pub(crate) fn at(api: String) -> CurseForge {
        CurseForge { api, key: "key".into() }
    }

    async fn ask<T: DeserializeOwned>(&self, url: String, request: reqwest::RequestBuilder) -> Result<T, DownloadError> {
        let request_error = |source| DownloadError::Request { url: url.clone(), source };
        let response = request.header("x-api-key", &self.key).send().await.map_err(request_error)?;
        if !response.status().is_success() {
            return Err(DownloadError::Status { url, status: response.status() });
        }
        let text = response.text().await.map_err(request_error)?;
        serde_json::from_str(&text).map_err(|source| DownloadError::Json { url, source })
    }

    pub(crate) async fn search(
        &self,
        client: &reqwest::Client,
        kind: Kind,
        query: &str,
        mc_version: &str,
        loader: Loader,
        offset: usize,
    ) -> Result<ModrinthSearchResult, DownloadError> {
        let class = match kind {
            Kind::Mod => "6",
            Kind::Resourcepack => "12",
            Kind::Shader => "6552",
        };
        let (index, page) = (offset.to_string(), PAGE.to_string());
        // Most popular first, which is also the best match for a name.
        let mut asked = vec![
            ("gameId", MINECRAFT),
            ("classId", class),
            ("gameVersion", mc_version),
            ("searchFilter", query),
            ("sortField", "2"),
            ("sortOrder", "desc"),
            ("index", &index),
            ("pageSize", &page),
        ];
        if let Some(loader) = loader.curseforge().filter(|_| kind == Kind::Mod) {
            asked.push(("modLoaderType", loader));
        }
        let url = format!("{}/mods/search", self.api);
        let found: Answer<Vec<Project>> = self.ask(url.clone(), client.get(&url).query(&asked)).await?;
        let total = found.pagination.map_or(0, |pagination| pagination.total_count).min(LAST_RESULT);
        Ok(ModrinthSearchResult { hits: found.data.into_iter().map(|project| hit(project, kind)).collect(), offset, limit: PAGE, total_hits: total })
    }

    /// The builds of a project for that Minecraft, newest first. None when
    /// the project is gone or only downloads from the site.
    pub(crate) async fn versions(
        &self,
        client: &reqwest::Client,
        project: u64,
        mc_version: &str,
        loader: Loader,
        kind: Kind,
    ) -> Result<Vec<ModrinthProjectVersion>, DownloadError> {
        let mut asked = vec![("gameVersion", mc_version), ("pageSize", "50")];
        if let Some(loader) = loader.curseforge().filter(|_| kind == Kind::Mod) {
            asked.push(("modLoaderType", loader));
        }
        let url = format!("{}/mods/{project}/files", self.api);
        let mut files = match self.ask::<Answer<Vec<File>>>(url.clone(), client.get(&url).query(&asked)).await {
            Ok(answer) => answer.data,
            Err(DownloadError::Status { status, .. }) if status == reqwest::StatusCode::NOT_FOUND => Vec::new(),
            Err(error) => return Err(error),
        };
        files.sort_by(|a, b| b.file_date.cmp(&a.file_date));
        Ok(files.into_iter().filter_map(File::version).collect())
    }

    async fn projects(&self, client: &reqwest::Client, ids: &[u64]) -> Vec<Project> {
        if ids.is_empty() {
            return Vec::new();
        }
        let url = format!("{}/mods", self.api);
        let request = client.post(&url).json(&serde_json::json!({ "modIds": ids }));
        match self.ask::<Answer<Vec<Project>>>(url, request).await {
            Ok(answer) => answer.data,
            Err(error) => {
                log::debug!("sem os dados de {} projetos do CurseForge: {error}", ids.len());
                Vec::new()
            },
        }
    }

    pub(crate) async fn titles(&self, client: &reqwest::Client, ids: &[u64]) -> HashMap<String, String> {
        self.projects(client, ids).await.into_iter().map(|project| (named(project.id).to_string(), project.name)).collect()
    }

    pub(crate) async fn pictures(&self, client: &reqwest::Client, ids: &[u64]) -> HashMap<String, String> {
        let projects = self.projects(client, ids).await;
        projects.iter().filter_map(|project| Some((named(project.id).to_string(), project.picture()?.to_string()))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{self, test_server};

    #[test]
    fn a_project_is_theirs_by_its_prefix() {
        assert_eq!(id("curseforge:394468"), Some(394468));
        assert_eq!(id("AANobbMI"), None);
        assert_eq!(id("curseforge:../x"), None);
    }

    #[tokio::test]
    async fn a_search_becomes_hits() {
        let found = br#"{"data":[
            {"id":1,"name":"Livre","summary":"s","downloadCount":1234.0,"links":{"websiteUrl":"https://www.curseforge.com/a"},
             "authors":[{"id":9,"name":"alguem"}],"logo":{"thumbnailUrl":"https://media.forgecdn.net/a.png"},"allowModDistribution":true},
            {"id":2,"name":"Preso","links":{"websiteUrl":"https://www.curseforge.com/b"},"authors":[],"logo":null,"allowModDistribution":false}
        ],"pagination":{"index":0,"pageSize":20,"resultCount":2,"totalCount":50000}}"#;
        let base = test_server::serve_paths(vec![("/mods/search", test_server::ok(found))]).await;
        let result = CurseForge::at(base).search(&http::client(), Kind::Mod, "x", "26.4", Loader::Fabric, 0).await.unwrap();

        assert_eq!(result.total_hits, LAST_RESULT);
        let [free, held] = &result.hits[..] else { panic!("two hits") };
        assert_eq!((&*free.project_id, &*free.author, free.page_only.as_deref()), ("curseforge:1", "alguem", None));
        assert_eq!(free.icon_url.as_deref(), Some("https://media.forgecdn.net/a.png"));
        assert_eq!(held.page_only.as_deref(), Some("https://www.curseforge.com/b"));
    }

    #[tokio::test]
    async fn files_become_versions_newest_first_without_those_held_by_the_site() {
        let files = br#"{"data":[
            {"id":10,"modId":1,"displayName":"mod-1.jar","fileName":"mod-1.jar","releaseType":1,"fileDate":"2026-01-01T00:00:00Z","fileLength":5,
             "downloadUrl":"https://edge.forgecdn.net/1.jar","hashes":[{"value":"md5","algo":2},{"value":"aa","algo":1}],
             "dependencies":[{"modId":7,"relationType":3},{"modId":8,"relationType":2}]},
            {"id":12,"modId":1,"displayName":"Mod 3","fileName":"mod-3.jar","releaseType":1,"fileDate":"2026-03-01T00:00:00Z","downloadUrl":null,"hashes":[{"value":"cc","algo":1}]},
            {"id":11,"modId":1,"displayName":"Mod 2","fileName":"mod-2.jar","releaseType":2,"fileDate":"2026-02-01T00:00:00Z",
             "downloadUrl":"https://edge.forgecdn.net/2.jar","hashes":[{"value":"bb","algo":1}]}
        ]}"#;
        let base = test_server::serve_paths(vec![("/mods/1/files", test_server::ok(files))]).await;
        let curse = CurseForge::at(base);
        let versions = curse.versions(&http::client(), 1, "26.4", Loader::Fabric, Kind::Mod).await.unwrap();

        let names: Vec<_> = versions.iter().filter_map(|version| version.version_number.as_deref()).collect();
        assert_eq!(names, ["Mod 2", "mod-1"]);
        assert_eq!(&*versions[1].files[0].hashes.sha1, "aa");
        let needs: Vec<_> = versions[1].dependencies.iter().flatten().filter_map(|need| need.project_id.as_deref()).collect();
        assert_eq!(needs, ["curseforge:7"]);
        assert_eq!(crate::mods::pick_version(&versions).unwrap().version_number.as_deref(), Some("mod-1"));

        assert!(curse.versions(&http::client(), 2, "26.4", Loader::Fabric, Kind::Mod).await.unwrap().is_empty(), "gone");
    }
}
