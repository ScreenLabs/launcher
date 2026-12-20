//! The Screen pack: which server, which Minecraft versions, which mods.

use std::path::PathBuf;

pub use manifest::pack::{
    PACK_URL, PACK_URL_ENV, Pack, PackError, PackMod, PackModSource, PackServer, SCREEN_MOD_NAME, SUPPORTED_FORMAT,
};
pub(crate) use manifest::pack::is_plain_name;

use crate::{
    dirs::Dirs,
    http::{self, DownloadError},
};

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
