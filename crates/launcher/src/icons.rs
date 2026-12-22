//! The icon of a Modrinth project, for the content screen.
//!
//! Whatever picture Modrinth has for a mod, a resource pack or a shader is
//! turned into one small square, kept in the data folder with the address it
//! came from, and shown from there the next time: at once and without
//! network.
//!
//! A project without an icon, or one whose picture cannot be had or read,
//! just has none. Nothing here is the player's problem.

use std::{
    io::{self, Cursor},
    path::PathBuf,
};

use futures_util::StreamExt;
use image::{RgbaImage, imageops};
use serde::Deserialize;

use crate::{
    curseforge::{self, CurseForge},
    dirs::Dirs,
    http::{self, DownloadError, part_path, sha1_bytes},
};

/// An icon is `SIDE` by `SIDE` pixels, four bytes each (RGBA, not premultiplied).
pub const SIDE: usize = 64;
const ICON_BYTES: usize = SIDE * SIDE * 4;
/// A picture wider or taller than this is not read at all.
const MAX_PICTURE_SIDE: u32 = 4096;
/// Modrinth's own icons are far smaller; anything bigger is not one.
const MAX_FILE_BYTES: usize = 2 << 20;
/// How many projects one question to Modrinth names.
const PROJECTS_PER_QUESTION: usize = 100;
const DOWNLOADS_AT_ONCE: usize = 4;

/// Where Modrinth is asked. `<api>/projects` answers with projects and the
/// address of each one's icon; pictures are only ever downloaded from an
/// address that starts with `cdn`.
pub struct Modrinth {
    pub api: String,
    pub cdn: String,
}

impl Modrinth {
    pub fn official() -> Modrinth {
        Modrinth { api: "https://api.modrinth.com/v2".into(), cdn: "https://cdn.modrinth.com/".into() }
    }
}

/// One icon to find. `project` is what the icon is kept and answered under:
/// a project id or a slug. `url` is the address of the picture when whoever
/// asks already has it (a search hit comes with it); without it Modrinth is
/// asked first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconRequest {
    pub project: String,
    pub url: Option<String>,
}

/// The little of a project this needs.
#[derive(Deserialize)]
struct Project {
    id: String,
    #[serde(default)]
    slug: Option<String>,
    #[serde(default)]
    icon_url: Option<String>,
}

impl Project {
    fn is(&self, asked: &str) -> bool {
        self.id == asked || self.slug.as_deref().is_some_and(|slug| slug.eq_ignore_ascii_case(asked))
    }
}

async fn projects(client: &reqwest::Client, modrinth: &Modrinth, asked: &[&str]) -> Result<Vec<Project>, DownloadError> {
    let url = format!("{}/projects", modrinth.api);
    let request_error = |source| DownloadError::Request { url: url.clone(), source };
    let ids = serde_json::to_string(asked).unwrap_or_default();
    let response = client.get(&url).query(&[("ids", ids)]).send().await.map_err(request_error)?;
    if !response.status().is_success() {
        return Err(DownloadError::Status { url, status: response.status() });
    }
    let text = response.text().await.map_err(request_error)?;
    serde_json::from_str(&text).map_err(|source| DownloadError::Json { url, source })
}

/// Downloads the picture at `url` and turns it into an icon. `Ok(None)`:
/// there is nothing there, or what is there is not a picture.
async fn fetch(client: &reqwest::Client, url: &str) -> Result<Option<Vec<u8>>, DownloadError> {
    let Some(file) = http::get_capped(client, url, MAX_FILE_BYTES).await? else {
        return Ok(None);
    };
    // Reading a picture takes a while: not on a thread that serves the network.
    Ok(tokio::task::spawn_blocking(move || icon_from_image(&file)).await.ok().flatten())
}

/// Finds the icon of each request and hands it to `found`, under the name
/// it was asked by: first the one kept from last time, at once, then a newer
/// one when the project's picture now has another address. A project
/// without an icon gets nothing, and neither does one whose picture cannot
/// be had: without network the kept icons are all there is.
pub async fn load(
    client: &reqwest::Client,
    dirs: &Dirs,
    modrinth: &Modrinth,
    requests: Vec<IconRequest>,
    found: &(dyn Fn(&str, Vec<u8>) + Sync),
) {
    struct Wanted {
        project: String,
        url: Option<String>,
        kept_url: Option<String>,
    }

    let mut wanted: Vec<Wanted> = requests
        .into_iter()
        .map(|IconRequest { project, url }| {
            let kept_url = cached(dirs, &project).map(|kept| {
                found(&project, kept.pixels);
                kept.url
            });
            Wanted { project, url, kept_url }
        })
        .collect();

    let theirs: Vec<u64> = wanted.iter().filter(|wanted| wanted.url.is_none()).filter_map(|wanted| curseforge::id(&wanted.project)).collect();
    if let Some(curseforge) = CurseForge::configured().filter(|_| !theirs.is_empty()) {
        let mut pictures = curseforge.pictures(client, &theirs).await;
        for wanted in wanted.iter_mut().filter(|wanted| wanted.url.is_none()) {
            wanted.url = pictures.remove(&wanted.project);
        }
    }

    let unknown: Vec<usize> = wanted.iter().enumerate().filter(|(_, wanted)| wanted.url.is_none() && curseforge::id(&wanted.project).is_none()).map(|(index, _)| index).collect();
    for question in unknown.chunks(PROJECTS_PER_QUESTION) {
        let asked: Vec<&str> = question.iter().map(|&index| wanted[index].project.as_str()).collect();
        let answer = match projects(client, modrinth, &asked).await {
            Ok(answer) => answer,
            Err(error) => {
                log::debug!("sem os ícones de {} projetos: {error}", asked.len());
                continue;
            },
        };
        for &index in question {
            let project = answer.iter().find(|project| project.is(&wanted[index].project));
            wanted[index].url = project.and_then(|project| project.icon_url.clone()).filter(|url| !url.is_empty());
        }
    }

    let downloads = wanted.into_iter().filter_map(|wanted| {
        let known = |url: &str| url.starts_with(&modrinth.cdn) || url.starts_with(curseforge::PICTURES);
        let url = wanted.url.filter(|url| wanted.kept_url.as_ref() != Some(url) && known(url))?;
        Some((wanted.project, url))
    });
    futures_util::stream::iter(downloads)
        .for_each_concurrent(DOWNLOADS_AT_ONCE, |(project, url)| async move {
            match fetch(client, &url).await {
                Ok(Some(pixels)) => {
                    if let Err(error) = store(dirs, &project, &pixels, &url) {
                        log::debug!("não consegui guardar o ícone de {project}: {error}");
                    }
                    found(&project, pixels);
                },
                Ok(None) => log::debug!("{url} não é uma imagem que eu saiba abrir"),
                Err(error) => log::debug!("sem o ícone de {project}: {error}"),
            }
        })
        .await;
}

/// Turns a picture file (PNG, WebP, JPEG, or the first frame of a GIF) into
/// an icon: scaled to fit whole, centred, with nothing around it when it is
/// not square. `None` when the file is not a picture this can read.
pub fn icon_from_image(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_PICTURE_SIDE);
    limits.max_image_height = Some(MAX_PICTURE_SIDE);
    reader.limits(limits);
    let picture = reader.decode().ok()?.to_rgba8();

    let side = SIDE as u32;
    let (width, height) = picture.dimensions();
    let longest = width.max(height);
    if longest == 0 {
        return None;
    }
    let scaled = |length: u32| (u64::from(length) * u64::from(side)).div_ceil(u64::from(longest)).clamp(1, u64::from(side)) as u32;
    // A small picture is pixel art more often than not: made bigger, its
    // pixels stay squares.
    let filter = if longest < side { imageops::FilterType::Nearest } else { imageops::FilterType::CatmullRom };
    let fitted = imageops::resize(&picture, scaled(width), scaled(height), filter);

    let mut icon = RgbaImage::new(side, side);
    let (left, top) = ((side - fitted.width()) / 2, (side - fitted.height()) / 2);
    imageops::replace(&mut icon, &fitted, i64::from(left), i64::from(top));
    Some(icon.into_raw())
}

/// An icon on disk: its pixels and the address they were downloaded from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub pixels: Vec<u8>,
    pub url: String,
}

/// The file is named after a hash of what was asked for (a project id or a
/// slug), so nothing Modrinth says is ever part of a path.
fn file(dirs: &Dirs, project: &str) -> PathBuf {
    dirs.icons().join(format!("{}.icon", sha1_bytes(project.as_bytes())))
}

/// The icon kept from the last time it was fetched. A file cut short is no icon.
pub fn cached(dirs: &Dirs, project: &str) -> Option<Kept> {
    let mut pixels = std::fs::read(file(dirs, project)).ok()?;
    if pixels.len() <= ICON_BYTES {
        return None;
    }
    let url = String::from_utf8(pixels.split_off(ICON_BYTES)).ok()?;
    Some(Kept { pixels, url })
}

/// Keeps an icon: the pixels, then the address. Written under another name
/// first, so the file is either absent or whole.
pub fn store(dirs: &Dirs, project: &str, pixels: &[u8], url: &str) -> io::Result<()> {
    std::fs::create_dir_all(dirs.icons())?;
    let file = file(dirs, project);
    let part = part_path(&file);
    std::fs::write(&part, [pixels, url.as_bytes()].concat())?;
    std::fs::rename(part, file)
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    };

    use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

    use super::*;
    use crate::http::{self, test_server};

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    fn write(image: RgbaImage, format: ImageFormat) -> Vec<u8> {
        let image = match format {
            ImageFormat::Jpeg => DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(image).into_rgb8()),
            _ => DynamicImage::ImageRgba8(image),
        };
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    fn encoded(width: u32, height: u32, color: [u8; 4], format: ImageFormat) -> Vec<u8> {
        write(RgbaImage::from_pixel(width, height, Rgba(color)), format)
    }

    /// The left column red, the right one blue.
    fn two_by_two_png() -> Vec<u8> {
        write(RgbaImage::from_fn(2, 2, |x, _| Rgba(if x == 0 { RED } else { BLUE })), ImageFormat::Png)
    }

    fn pixel(icon: &[u8], x: usize, y: usize) -> [u8; 4] {
        let at = (y * SIDE + x) * 4;
        icon[at..at + 4].try_into().unwrap()
    }

    fn dirs() -> (tempfile::TempDir, Dirs) {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().to_path_buf());
        (temp, dirs)
    }

    type Found = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

    /// What `load` found, in the order it was found, and the callback that keeps it.
    fn found() -> (Found, impl Fn(&str, Vec<u8>) + Sync) {
        let got = Found::default();
        let kept = Arc::clone(&got);
        (got, move |project: &str, pixels: Vec<u8>| kept.lock().unwrap().push((project.to_string(), pixels)))
    }

    fn request(project: &str, url: Option<&str>) -> IconRequest {
        IconRequest { project: project.into(), url: url.map(str::to_string) }
    }

    /// A server standing in for Modrinth's image server: it answers every
    /// request with `body` and counts them. Comes with the address of a
    /// picture on it. Nothing answers where the project list would be.
    async fn cdn(body: Vec<u8>) -> (Modrinth, String, Arc<AtomicUsize>) {
        let (url, hits) = test_server::serve(test_server::ok(&body)).await;
        let base = url.trim_end_matches("file").to_string();
        (Modrinth { api: "http://127.0.0.1:9".into(), cdn: base }, url, hits)
    }

    #[tokio::test]
    async fn an_icon_is_downloaded_once_and_then_comes_from_disk() {
        let (_temp, dirs) = dirs();
        let (modrinth, url, hits) = cdn(encoded(96, 96, RED, ImageFormat::Png)).await;
        for _ in 0..2 {
            let (got, on_found) = found();
            load(&http::client(), &dirs, &modrinth, vec![request("AAA", Some(&url))], &on_found).await;
            let got = got.lock().unwrap();
            assert_eq!(got.len(), 1);
            assert_eq!((got[0].0.as_str(), got[0].1.len()), ("AAA", SIDE * SIDE * 4));
        }
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(cached(&dirs, "AAA").unwrap().url, url);
    }

    #[tokio::test]
    async fn a_new_address_replaces_the_kept_icon() {
        let (_temp, dirs) = dirs();
        let (modrinth, url, _) = cdn(encoded(96, 96, RED, ImageFormat::Png)).await;
        store(&dirs, "AAA", &vec![7; SIDE * SIDE * 4], &format!("{}old", modrinth.cdn)).unwrap();
        let (got, on_found) = found();

        load(&http::client(), &dirs, &modrinth, vec![request("AAA", Some(&url))], &on_found).await;

        let got = got.lock().unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].1, vec![7; SIDE * SIDE * 4]);
        assert_eq!(pixel(&got[1].1, 32, 32), RED);
        assert_eq!(cached(&dirs, "AAA").unwrap().url, url);
    }

    #[tokio::test]
    async fn only_modrinths_own_server_is_downloaded_from() {
        let (_temp, dirs) = dirs();
        let (_, elsewhere, hits) = cdn(encoded(96, 96, RED, ImageFormat::Png)).await;
        let (got, on_found) = found();

        load(&http::client(), &dirs, &Modrinth::official(), vec![request("AAA", Some(&elsewhere))], &on_found).await;

        assert!(got.lock().unwrap().is_empty());
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn what_the_server_sends_that_is_no_picture_is_not_kept() {
        let (_temp, dirs) = dirs();
        let (modrinth, url, hits) = cdn(b"<html>502</html>".to_vec()).await;
        let (got, on_found) = found();

        load(&http::client(), &dirs, &modrinth, vec![request("AAA", Some(&url))], &on_found).await;

        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(got.lock().unwrap().is_empty());
        assert_eq!(cached(&dirs, "AAA"), None);
    }

    #[tokio::test]
    async fn a_project_without_an_address_is_looked_up_by_id_or_slug() {
        let (_temp, dirs) = dirs();
        let (pictures, url, _) = cdn(encoded(96, 96, RED, ImageFormat::Png)).await;
        let projects = serde_json::json!([
            { "id": "AAA", "slug": "sodium", "icon_url": url },
            { "id": "BBB", "slug": "bare", "icon_url": null },
        ]);
        let api = test_server::serve_paths(vec![("/projects", test_server::ok(projects.to_string().as_bytes()))]).await;
        let modrinth = Modrinth { api, cdn: pictures.cdn };
        let (got, on_found) = found();

        let asked = ["AAA", "Sodium", "BBB", "ghost"].map(|project| request(project, None)).to_vec();
        load(&http::client(), &dirs, &modrinth, asked, &on_found).await;

        let mut names: Vec<String> = got.lock().unwrap().iter().map(|(project, _)| project.clone()).collect();
        names.sort();
        assert_eq!(names, ["AAA", "Sodium"], "each under the name it was asked by");
        assert_eq!(cached(&dirs, "Sodium").unwrap().url, url);
        assert_eq!(cached(&dirs, "BBB"), None);
    }

    #[tokio::test]
    async fn without_network_the_kept_icon_still_shows() {
        let (_temp, dirs) = dirs();
        store(&dirs, "AAA", &vec![7; SIDE * SIDE * 4], "https://cdn.modrinth.com/a.png").unwrap();
        let nowhere = Modrinth { api: "http://127.0.0.1:9".into(), cdn: "http://127.0.0.1:9/".into() };
        let (got, on_found) = found();

        load(&http::client(), &dirs, &nowhere, vec![request("AAA", None), request("BBB", None)], &on_found).await;

        assert_eq!(*got.lock().unwrap(), [("AAA".to_string(), vec![7; SIDE * SIDE * 4])]);
    }

    #[test]
    fn every_format_modrinth_serves_becomes_an_icon() {
        for format in [ImageFormat::Png, ImageFormat::WebP, ImageFormat::Jpeg, ImageFormat::Gif] {
            let icon = icon_from_image(&encoded(96, 96, RED, format)).unwrap_or_else(|| panic!("{format:?}"));
            assert_eq!(icon.len(), SIDE * SIDE * 4);
            let [r, g, b, a] = pixel(&icon, 32, 32);
            assert!(r > 240 && g < 16 && b < 16 && a == 255, "{format:?}: {:?}", [r, g, b, a]);
        }
    }

    #[test]
    fn a_wide_picture_fits_whole_with_nothing_around_it() {
        // 200 by 50 becomes 64 by 16, on rows 24 to 39.
        let icon = icon_from_image(&encoded(200, 50, RED, ImageFormat::Png)).unwrap();
        assert_eq!(pixel(&icon, 32, 32), RED);
        assert_eq!(pixel(&icon, 32, 4)[3], 0);
        assert_eq!(pixel(&icon, 32, 60)[3], 0);
    }

    #[test]
    fn a_tiny_picture_is_made_bigger_without_blur() {
        let icon = icon_from_image(&two_by_two_png()).unwrap();
        assert_eq!(pixel(&icon, 31, 32), RED);
        assert_eq!(pixel(&icon, 32, 32), BLUE);
    }

    #[test]
    fn what_is_not_a_picture_or_is_too_big_is_no_icon() {
        assert_eq!(icon_from_image(b""), None);
        assert_eq!(icon_from_image(b"<html>502 Bad Gateway</html>"), None);
        assert_eq!(icon_from_image(&encoded(5000, 1, RED, ImageFormat::Png)), None);
    }

    #[test]
    fn an_icon_is_kept_with_where_it_came_from() {
        let (_temp, dirs) = dirs();
        let pixels = vec![7; SIDE * SIDE * 4];
        assert_eq!(cached(&dirs, "AANobbMI"), None);
        store(&dirs, "AANobbMI", &pixels, "https://cdn.modrinth.com/data/a.webp").unwrap();
        assert_eq!(cached(&dirs, "AANobbMI"), Some(Kept { pixels, url: "https://cdn.modrinth.com/data/a.webp".into() }));
        assert_eq!(cached(&dirs, "aanobbmi"), None, "another request, another file");
    }

    #[test]
    fn nothing_modrinth_says_becomes_a_file_name() {
        let (_temp, dirs) = dirs();
        store(&dirs, "../../evil\\name?", &vec![0; SIDE * SIDE * 4], "u").unwrap();
        let names: Vec<String> =
            std::fs::read_dir(dirs.icons()).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names.len(), 1);
        let name = &names[0];
        assert!(name.len() == 45 && name.ends_with(".icon") && name[..40].bytes().all(|byte| byte.is_ascii_hexdigit()), "{names:?}");
    }

    #[test]
    fn a_file_cut_short_is_not_an_icon() {
        let (_temp, dirs) = dirs();
        store(&dirs, "p", &vec![0; SIDE * SIDE * 4], "u").unwrap();
        let file = std::fs::read_dir(dirs.icons()).unwrap().next().unwrap().unwrap().path();
        // Empty, half the pixels, the pixels with no address.
        for cut in [0, 100, SIDE * SIDE * 4] {
            std::fs::write(&file, vec![0; cut]).unwrap();
            assert_eq!(cached(&dirs, "p"), None, "{cut} bytes");
        }
    }

    #[tokio::test]
    #[ignore = "talks to Modrinth"]
    async fn live_modrinth_gives_icons() {
        use crate::mods::{self, Kind};

        let (_temp, dirs) = dirs();
        let client = http::client();
        let mut requests = vec![request("simple-voice-chat", None)];
        for (kind, query) in [(Kind::Mod, "sodium"), (Kind::Resourcepack, "faithful"), (Kind::Shader, "complementary")] {
            let hits = mods::search(&client, mods::Source::Modrinth, kind, query, "1.21.11", crate::loader::Loader::Fabric, 0).await.unwrap().hits;
            let hit = hits.first().expect("a hit");
            println!("{kind:?}: {} -> {:?}", hit.project_id, hit.icon_url);
            requests.push(request(&hit.project_id, hit.icon_url.as_deref()));
        }
        let (got, on_found) = found();

        load(&client, &dirs, &Modrinth::official(), requests.clone(), &on_found).await;

        let got = got.lock().unwrap();
        for request in &requests {
            let icon = got.iter().find(|(project, _)| *project == request.project);
            assert_eq!(icon.map(|(_, pixels)| pixels.len()), Some(SIDE * SIDE * 4), "{}", request.project);
        }
    }
}
