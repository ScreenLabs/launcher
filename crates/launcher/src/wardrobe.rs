//! The skins and capes of the player's own account: what it wears, what it
//! has, and changing it. Mojang keeps one skin per account, so the ones the
//! player had before are kept here, in the `skins/` folder.

use std::{
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde::Deserialize;
use sha1::{Digest, Sha1};

use crate::{
    account::AccountError,
    dirs::Dirs,
    http::{self, DownloadError},
    launch::Session,
    skins::plain_hash,
};

/// A skin as it is kept for drawing: `SIDE` by `SIDE` pixels, RGBA.
pub const SIDE: usize = 64;
/// A cape as it is kept for drawing: the part of its file that is the cape.
pub const CAPE: [usize; 2] = [64, 32];
/// A skin or a cape is a small PNG; anything bigger is not one.
const MAX_BYTES: usize = 1 << 20;

/// A skin of the player's collection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skin {
    /// Of what it looks like, so the same skin is never kept twice.
    pub id: String,
    /// Arms three pixels wide instead of four.
    pub slim: bool,
    pub pixels: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cape {
    pub id: String,
    pub name: String,
    /// `None`: its picture did not come.
    pub pixels: Option<Vec<u8>>,
}

/// What an account wears and which capes it has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wardrobe {
    /// The id of the skin, which is in the collection, and its arms.
    pub skin: Option<(String, bool)>,
    /// The id of the cape.
    pub cape: Option<String>,
    pub capes: Vec<Cape>,
}

/// What the player chose to wear.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// A skin of the collection and its arms; `None` leaves it as it is.
    pub skin: Option<(String, bool)>,
    /// `Some(None)` takes the cape off; `None` leaves it as it is.
    pub cape: Option<Option<String>>,
}

#[derive(thiserror::Error, Debug)]
pub enum WardrobeError {
    #[error(transparent)]
    Account(#[from] AccountError),
    #[error("a Mojang pediu para esperar um pouco; tente de novo em um minuto")]
    TooMany,
    #[error("a Mojang recusou o pedido: {0}")]
    Refused(String),
    #[error("sem resposta da Mojang; confira a internet")]
    Network(#[source] reqwest::Error),
    #[error("não consegui baixar a skin: {0}")]
    Download(#[from] DownloadError),
    #[error("essa skin não está mais na sua coleção")]
    Missing,
    #[error("não consegui guardar a skin: {0}")]
    Io(#[from] io::Error),
}

/// Where Mojang answers. Each is a base address.
pub struct Services {
    pub profile: String,
    pub textures: String,
}

impl Services {
    pub fn official() -> Services {
        Services {
            profile: "https://api.minecraftservices.com/minecraft/profile".into(),
            textures: "https://textures.minecraft.net/texture".into(),
        }
    }
}

#[derive(Deserialize)]
struct Profile {
    #[serde(default)]
    skins: Vec<ProfileSkin>,
    #[serde(default)]
    capes: Vec<ProfileCape>,
}

#[derive(Deserialize)]
struct ProfileSkin {
    state: String,
    url: String,
    #[serde(default)]
    variant: String,
}

#[derive(Deserialize)]
struct ProfileCape {
    id: String,
    state: String,
    url: String,
    #[serde(default)]
    alias: String,
}

const ACTIVE: &str = "ACTIVE";

/// Reads a skin file into the layout of today's skins. `None`: not a skin.
pub fn read_skin(png: &[u8]) -> Option<Vec<u8>> {
    let file = decode(png)?;
    let old = file.height() == 32;
    if file.width() != 64 || !(old || file.height() == 64) {
        return None;
    }
    let mut skin = image::RgbaImage::new(64, 64);
    image::imageops::replace(&mut skin, &file, 0, 0);
    if old {
        // Skins from before 1.8 have one arm and one leg; the others are their mirror.
        for (from, to) in [((0, 16), (16, 48)), ((40, 16), (32, 48))] {
            // Each face of a limb: where it is, where its mirror goes, and its size.
            for (face, mirror, size) in
                [((4, 0), (4, 0), (4, 4)), ((8, 0), (8, 0), (4, 4)), ((0, 4), (8, 4), (4, 12)), ((4, 4), (4, 4), (4, 12)), ((8, 4), (0, 4), (4, 12)), ((12, 4), (12, 4), (4, 12))]
            {
                for y in 0..size.1 {
                    for x in 0..size.0 {
                        let pixel = *file.get_pixel(from.0 + face.0 + x, from.1 + face.1 + y);
                        skin.put_pixel(to.0 + mirror.0 + size.0 - 1 - x, to.1 + mirror.1 + y, pixel);
                    }
                }
            }
        }
        // A hat layer painted solid is no hat: the game ignores it.
        if (0..16).all(|y| (32..64).all(|x| file.get_pixel(x, y)[3] >= 128)) {
            for y in 0..16 {
                for x in 32..64 {
                    skin.put_pixel(x, y, image::Rgba([0; 4]));
                }
            }
        }
    }
    for (x, y, pixel) in skin.enumerate_pixels_mut() {
        // The layer under everything is never see-through in the game.
        if in_a_face(x, y) {
            pixel[3] = 255;
        } else if pixel[3] == 0 {
            // The colour of what is not seen says nothing about the skin.
            *pixel = image::Rgba([0; 4]);
        }
    }
    Some(skin.into_raw())
}

/// Whether that pixel is on a face of the body, under the outer layer, and
/// not in the corners no face uses.
fn in_a_face(x: u32, y: u32) -> bool {
    match (x, y) {
        (0..32, 0..16) => y >= 8 || (8..24).contains(&x),
        (0..16, 16..32) => y >= 20 || (4..12).contains(&x),
        (16..40, 16..32) => y >= 20 || (20..36).contains(&x),
        // The last columns of an arm are empty when it is a slim one.
        (40..54, 16..32) => y >= 20 || (44..50).contains(&x),
        (16..32, 48..64) => y >= 52 || (20..28).contains(&x),
        (32..46, 48..64) => y >= 52 || (36..42).contains(&x),
        _ => false,
    }
}

fn decode(png: &[u8]) -> Option<image::RgbaImage> {
    if png.len() > MAX_BYTES {
        return None;
    }
    let mut reader = image::ImageReader::with_format(io::Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    reader.limits(limits);
    Some(reader.decode().ok()?.to_rgba8())
}

fn read_cape(png: &[u8]) -> Option<Vec<u8>> {
    let file = decode(png)?;
    if file.width() < 22 || file.height() < 17 {
        return None;
    }
    let mut cape = image::RgbaImage::new(CAPE[0] as u32, CAPE[1] as u32);
    image::imageops::replace(&mut cape, &file, 0, 0);
    Some(cape.into_raw())
}

/// Slim skins leave the last two columns of the arm empty.
fn looks_slim(pixels: &[u8]) -> bool {
    (20..32).all(|y| (54..56).all(|x| pixels[(y * SIDE + x) * 4 + 3] == 0))
}

fn id_of(pixels: &[u8]) -> String {
    hex::encode(Sha1::digest(pixels))
}

fn file(dirs: &Dirs, id: &str, slim: bool) -> PathBuf {
    dirs.skins().join(format!("{id}{}.png", if slim { ".slim" } else { "" }))
}

fn is_id(id: &str) -> bool {
    id.len() == 40 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The file of a skin of the collection, whichever its arms.
fn find(dirs: &Dirs, id: &str) -> Option<PathBuf> {
    is_id(id).then(|| [false, true].map(|slim| file(dirs, id, slim)).into_iter().find(|path| path.is_file())).flatten()
}

/// The player's collection, the one added last first.
pub fn collection(dirs: &Dirs) -> Vec<Skin> {
    let mut skins: Vec<(SystemTime, Skin)> = std::fs::read_dir(dirs.skins())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".png")?;
            let (id, slim) = stem.strip_suffix(".slim").map_or((stem, false), |id| (id, true));
            if !is_id(id) {
                return None;
            }
            let pixels = read_skin(&std::fs::read(entry.path()).ok()?)?;
            let added = entry.metadata().and_then(|metadata| metadata.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            Some((added, Skin { id: id.to_string(), slim, pixels }))
        })
        .collect();
    skins.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    skins.into_iter().map(|(_, skin)| skin).collect()
}

/// Puts a skin in the collection; one that is there already stays as it is,
/// but for its arms when `slim` says. Answers with its id.
fn keep(dirs: &Dirs, png: &[u8], slim: Option<bool>) -> io::Result<Option<String>> {
    let Some(pixels) = read_skin(png) else { return Ok(None) };
    let id = id_of(&pixels);
    if let Some(there) = find(dirs, &id) {
        if let Some(slim) = slim {
            let wanted = file(dirs, &id, slim);
            if wanted != there {
                std::fs::rename(there, wanted)?;
            }
        }
        return Ok(Some(id));
    }
    std::fs::create_dir_all(dirs.skins())?;
    std::fs::write(file(dirs, &id, slim.unwrap_or_else(|| looks_slim(&pixels))), png)?;
    Ok(Some(id))
}

/// Adds skin files of the player's. Answers with the names of those that are
/// not skins.
pub fn add(dirs: &Dirs, paths: &[PathBuf]) -> io::Result<Vec<String>> {
    let mut refused = Vec::new();
    for path in paths {
        if !std::fs::metadata(path).is_ok_and(|file| file.is_file() && file.len() <= MAX_BYTES as u64)
            || keep(dirs, &std::fs::read(path)?, None)?.is_none()
        {
            refused.push(path.file_name().unwrap_or(Path::new("arquivo").as_os_str()).to_string_lossy().into_owned());
        }
    }
    Ok(refused)
}

/// Takes a skin out of the collection.
pub fn remove(dirs: &Dirs, id: &str) -> io::Result<()> {
    find(dirs, id).map_or(Ok(()), std::fs::remove_file)
}

/// What came of asking Mojang: the wardrobe, and the skin file being worn.
pub struct Found {
    pub wardrobe: Wardrobe,
    pub worn: Option<Vec<u8>>,
}

async fn ask(request: reqwest::RequestBuilder, session: &Session) -> Result<Profile, WardrobeError> {
    let answer = request.bearer_auth(&session.access_token).send().await.map_err(WardrobeError::Network)?;
    let status = answer.status();
    if status.is_success() {
        return answer.json().await.map_err(WardrobeError::Network);
    }
    Err(match status.as_u16() {
        401 => AccountError::SessionExpired.into(),
        429 => WardrobeError::TooMany,
        _ => {
            #[derive(Deserialize)]
            struct Refusal {
                #[serde(rename = "errorMessage")]
                message: String,
            }
            let message = answer.json::<Refusal>().await.map(|refusal| refusal.message).ok();
            WardrobeError::Refused(message.unwrap_or_else(|| status.to_string()))
        },
    })
}

/// What the account wears and has. The skin goes into the collection, so
/// changing it never loses it.
pub async fn load(client: &reqwest::Client, services: &Services, dirs: &Dirs, session: &Session) -> Result<Found, WardrobeError> {
    let profile = ask(client.get(&services.profile), session).await?;
    describe(client, services, dirs, profile).await
}

async fn describe(client: &reqwest::Client, services: &Services, dirs: &Dirs, profile: Profile) -> Result<Found, WardrobeError> {
    // Only the name of a file is taken from the answer, never its address.
    let texture = |url: String| async move {
        let Some(hash) = plain_hash(&url) else { return Ok(None) };
        http::get_capped(client, &format!("{}/{hash}", services.textures), MAX_BYTES).await
    };
    let mut wardrobe = Wardrobe::default();
    let mut worn = None;
    if let Some(skin) = profile.skins.into_iter().find(|skin| skin.state == ACTIVE) {
        let slim = skin.variant.eq_ignore_ascii_case("slim");
        if let Some(png) = texture(skin.url).await? {
            wardrobe.skin = keep(dirs, &png, Some(slim))?.map(|id| (id, slim));
            worn = Some(png);
        }
    }
    let texture = &texture;
    let capes = futures_util::future::join_all(profile.capes.into_iter().map(|cape| async move {
        let picture = texture(cape.url).await.ok().flatten();
        (cape.state == ACTIVE, Cape { id: cape.id, name: cape.alias, pixels: picture.and_then(|png| read_cape(&png)) })
    }))
    .await;
    wardrobe.cape = capes.iter().find(|(active, _)| *active).map(|(_, cape)| cape.id.clone());
    wardrobe.capes = capes.into_iter().map(|(_, cape)| cape).collect();
    Ok(Found { wardrobe, worn })
}

/// Changes what the account wears, for everyone to see, and answers with how
/// it ended up.
pub async fn wear(
    client: &reqwest::Client,
    services: &Services,
    dirs: &Dirs,
    session: &Session,
    change: Change,
) -> Result<Found, WardrobeError> {
    let mut profile = None;
    if let Some((id, slim)) = change.skin {
        let png = std::fs::read(find(dirs, &id).ok_or(WardrobeError::Missing)?)?;
        let part = reqwest::multipart::Part::bytes(png).file_name("skin.png").mime_str("image/png").map_err(WardrobeError::Network)?;
        let form = reqwest::multipart::Form::new().text("variant", if slim { "slim" } else { "classic" }).part("file", part);
        profile = Some(ask(client.post(format!("{}/skins", services.profile)).multipart(form), session).await?);
    }
    if let Some(cape) = change.cape {
        let address = format!("{}/capes/active", services.profile);
        let request = match cape {
            Some(id) => client.put(address).json(&serde_json::json!({ "capeId": id })),
            None => client.delete(address),
        };
        profile = Some(ask(request, session).await?);
    }
    match profile {
        Some(profile) => describe(client, services, dirs, profile).await,
        None => load(client, services, dirs, session).await,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use image::{Rgba, RgbaImage};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;
    use crate::{accounts::AccountKind, http::test_server};

    const HASH: &str = "7fd9ba42a7c81eeea22f1524271ae85a8e045ce0af5a6ae16c6406ae917e68b5";
    const CAPE_HASH: &str = "2340c0e03dd24a11b15a8b33c2a7e9e32abb2051b2481d0ba7defd635ca7a933";

    fn png(image: &RgbaImage) -> Vec<u8> {
        let mut bytes = io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    fn skin(colour: u8) -> RgbaImage {
        RgbaImage::from_pixel(64, 64, Rgba([colour, 20, 30, 255]))
    }

    fn dirs() -> (tempfile::TempDir, Dirs) {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().to_path_buf());
        (temp, dirs)
    }

    fn session() -> Session {
        Session { name: "Jogador".into(), uuid: uuid::Uuid::from_u128(1), access_token: "segredo".into(), kind: AccountKind::Microsoft }
    }

    #[test]
    fn a_skin_is_kept_once_whatever_its_file_says() {
        let (_temp, dirs) = dirs();
        let mut same = skin(1);
        // Seen nowhere: one saved it as clear red, the other as clear blue.
        same.put_pixel(0, 40, Rgba([255, 0, 0, 0]));
        let first = keep(&dirs, &png(&same), None).unwrap().unwrap();
        same.put_pixel(0, 40, Rgba([0, 0, 255, 0]));
        assert_eq!(keep(&dirs, &png(&same), None).unwrap().unwrap(), first);
        assert_eq!(collection(&dirs).len(), 1);

        // What Mojang says of its arms counts.
        assert!(!collection(&dirs)[0].slim);
        keep(&dirs, &png(&same), Some(true)).unwrap();
        assert!(collection(&dirs)[0].slim);
        assert_eq!(collection(&dirs).len(), 1);

        remove(&dirs, "../config").unwrap();
        remove(&dirs, &first).unwrap();
        assert!(collection(&dirs).is_empty());
    }

    #[test]
    fn files_that_are_not_skins_are_named_and_left_out() {
        let (temp, dirs) = dirs();
        let write = |name: &str, bytes: Vec<u8>| {
            let path = temp.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let mut slim = skin(3);
        for y in 20..32 {
            for x in 54..56 {
                slim.put_pixel(x, y, Rgba([0; 4]));
            }
        }
        let paths = [write("foto.png", png(&RgbaImage::new(100, 100))), write("a.png", png(&slim)), write("b.png", b"lixo".to_vec())];
        assert_eq!(add(&dirs, &paths).unwrap(), ["foto.png", "b.png"]);
        let kept = collection(&dirs);
        assert_eq!(kept.len(), 1);
        assert!(kept[0].slim, "the empty columns of the arm say so");
    }

    #[test]
    fn an_old_skin_gets_its_other_arm_and_leg() {
        let mut old = RgbaImage::from_pixel(64, 32, Rgba([9, 9, 9, 255]));
        old.put_pixel(4, 20, Rgba([200, 0, 0, 255]));
        old.put_pixel(40, 20, Rgba([0, 200, 0, 255]));
        let pixels = read_skin(&png(&old)).unwrap();
        let at = |x: usize, y: usize| &pixels[(y * SIDE + x) * 4..][..4];
        assert_eq!(at(23, 52), [200, 0, 0, 255], "the front of the leg, mirrored");
        assert_eq!(at(43, 52), [0, 200, 0, 255], "the outer side of the arm is the outer side of the other");
        assert_eq!(at(40, 8), [0; 4], "a solid hat is no hat");
    }

    /// Answers like Mojang and writes down each request.
    async fn mojang(profile: String) -> (Services, Arc<Mutex<Vec<String>>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buffer = [0_u8; 4096];
                loop {
                    let read = stream.read(&mut buffer).await.unwrap_or(0);
                    request.extend_from_slice(&buffer[..read]);
                    let text = String::from_utf8_lossy(&request).to_ascii_lowercase();
                    let length = text.split("content-length: ").nth(1).and_then(|rest| rest.split("\r\n").next()?.parse::<usize>().ok());
                    let body = request.windows(4).position(|four| four == b"\r\n\r\n").map(|at| request.len() - at - 4);
                    if read == 0 || body.is_some_and(|body| body >= length.unwrap_or(0)) {
                        break;
                    }
                }
                let request = String::from_utf8_lossy(&request).into_owned();
                let answer = if request.contains(HASH) {
                    test_server::ok(&png(&skin(7)))
                } else if request.contains(CAPE_HASH) {
                    test_server::ok(&png(&RgbaImage::from_pixel(64, 32, Rgba([5, 5, 5, 255]))))
                } else {
                    test_server::ok(profile.as_bytes())
                };
                log.lock().unwrap().push(request);
                let _ = stream.write_all(&answer).await;
                let _ = stream.shutdown().await;
            }
        });
        (Services { profile: format!("{base}/profile"), textures: format!("{base}/texture") }, seen)
    }

    fn profile() -> String {
        serde_json::json!({
            "id": "1", "name": "Jogador",
            "skins": [{ "id": "s", "state": "ACTIVE", "url": format!("http://textures.minecraft.net/texture/{HASH}"), "variant": "SLIM" }],
            "capes": [
                { "id": "c1", "state": "INACTIVE", "url": format!("http://textures.minecraft.net/texture/{CAPE_HASH}"), "alias": "Migrator" },
                { "id": "c2", "state": "ACTIVE", "url": "http://textures.minecraft.net/texture/nada", "alias": "Vanilla" },
            ],
        })
        .to_string()
    }

    #[tokio::test]
    async fn the_wardrobe_is_what_the_account_has_and_the_skin_is_kept() {
        let (_temp, dirs) = dirs();
        let (services, seen) = mojang(profile()).await;
        let found = load(&http::client(), &services, &dirs, &session()).await.unwrap();

        let kept = collection(&dirs);
        assert_eq!(found.wardrobe.skin, Some((kept[0].id.clone(), true)));
        assert_eq!(found.wardrobe.cape.as_deref(), Some("c2"));
        let capes: Vec<_> = found.wardrobe.capes.iter().map(|cape| (cape.name.as_str(), cape.pixels.is_some())).collect();
        assert_eq!(capes, [("Migrator", true), ("Vanilla", false)], "one without a picture is still there");
        for request in seen.lock().unwrap().iter() {
            let secret = request.contains("segredo");
            assert_eq!(secret, request.starts_with("GET /profile "), "the token goes only to the profile");
        }
    }

    #[tokio::test]
    async fn wearing_sends_the_skin_and_then_the_cape() {
        let (_temp, dirs) = dirs();
        let id = keep(&dirs, &png(&skin(1)), None).unwrap().unwrap();
        let (services, seen) = mojang(profile()).await;
        let client = http::client();
        wear(&client, &services, &dirs, &session(), Change { skin: Some((id, true)), cape: Some(Some("c1".into())) }).await.unwrap();
        wear(&client, &services, &dirs, &session(), Change { skin: None, cape: Some(None) }).await.unwrap();

        let seen = seen.lock().unwrap();
        let changes: Vec<_> = seen.iter().filter(|request| !request.starts_with("GET")).collect();
        assert_eq!(changes.len(), 3);
        assert!(changes[0].starts_with("POST /profile/skins ") && changes[0].contains("name=\"variant\"") && changes[0].contains("slim"));
        assert!(changes[0].contains("PNG"), "the file goes along");
        assert!(changes[1].starts_with("PUT /profile/capes/active ") && changes[1].contains(r#"{"capeId":"c1"}"#));
        assert!(changes[2].starts_with("DELETE /profile/capes/active "));

        let gone = Change { skin: Some(("0".repeat(40), false)), cape: None };
        assert!(matches!(wear(&client, &services, &dirs, &session(), gone).await, Err(WardrobeError::Missing)));
    }

    #[tokio::test]
    async fn refusals_say_why() {
        let (_temp, dirs) = dirs();
        for (status, expected) in [("401 Unauthorized", "a sessão expirou"), ("429 Too Many Requests", "esperar"), ("400 Bad Request", "imagem ruim")] {
            let body = r#"{"errorMessage":"imagem ruim"}"#;
            let answer = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            let (url, _) = test_server::serve(answer.into_bytes()).await;
            let services = Services { profile: url, textures: String::new() };
            let Err(error) = load(&http::client(), &services, &dirs, &session()).await else { panic!("{status}") };
            assert!(error.to_string().contains(expected), "{status}: {error}");
        }
    }
}
