//! The face of an account's skin, for the account selector.
//!
//! A Microsoft account's skin is asked from Mojang by the account's uuid. An
//! offline account has no skin of its own: it gets the skin of the paid
//! account with the same nick, when there is one, which is what a server
//! that restores skins shows for it. No skin at all means no head, and the
//! window keeps drawing the account's initial.
//!
//! Nothing here needs a login, and a failure is never the player's problem.

use std::{io, path::PathBuf};

use base64::Engine;
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    accounts::{Account, AccountKind},
    dirs::Dirs,
    http::DownloadError,
};

/// A head is `SIDE` by `SIDE` pixels, four bytes each (RGBA, opaque).
pub const SIDE: usize = 8;
const HEAD_BYTES: usize = SIDE * SIDE * 4;
/// A skin is a small PNG; anything bigger is not one.
const MAX_SKIN_BYTES: usize = 1 << 20;

/// Where the three questions are asked. Each is a base address the last path
/// segment is added to.
pub struct Mojang {
    /// `<names>/<nick>` answers with the paid account of that nick.
    pub names: String,
    /// `<session>/<uuid without dashes>` answers with the profile and its textures.
    pub session: String,
    /// `<textures>/<hash>` is the skin file.
    pub textures: String,
}

impl Mojang {
    pub fn official() -> Mojang {
        Mojang {
            names: "https://api.mojang.com/users/profiles/minecraft".into(),
            session: "https://sessionserver.mojang.com/session/minecraft/profile".into(),
            textures: "https://textures.minecraft.net/texture".into(),
        }
    }
}

/// Cuts the face out of a skin file and lays the hat layer over it.
/// `None` when the file is not a skin.
pub fn head_from_skin(png: &[u8]) -> Option<Vec<u8>> {
    let skin = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.to_rgba8();
    let legacy = skin.height() == 32;
    if skin.width() != 64 || !(legacy || skin.height() == 64) {
        return None;
    }
    let face = |x: u32, y: u32| skin.get_pixel(8 + x, 8 + y).0;
    let hat = |x: u32, y: u32| skin.get_pixel(40 + x, 8 + y).0;
    let pixels = || (0..SIDE as u32).flat_map(|y| (0..SIDE as u32).map(move |x| (x, y)));
    // Skins from before the hat layer could be see-through have it painted
    // solid; the game ignores such a layer, and so does this.
    let hat_counts = !legacy || pixels().any(|(x, y)| hat(x, y)[3] < 128);

    let mut head = Vec::with_capacity(HEAD_BYTES);
    for (x, y) in pixels() {
        let (under, over) = (face(x, y), hat(x, y));
        let alpha = if hat_counts { u32::from(over[3]) } else { 0 };
        for channel in 0..3 {
            let mixed = (u32::from(over[channel]) * alpha + u32::from(under[channel]) * (255 - alpha) + 127) / 255;
            head.push(mixed as u8);
        }
        head.push(255);
    }
    Some(head)
}

#[derive(Deserialize)]
struct Profile {
    #[serde(default)]
    properties: Vec<Property>,
}

#[derive(Deserialize)]
struct Property {
    name: String,
    value: String,
}

#[derive(Deserialize)]
struct Textures {
    textures: TextureList,
}

#[derive(Deserialize)]
struct TextureList {
    #[serde(rename = "SKIN")]
    skin: Option<Texture>,
}

#[derive(Deserialize)]
struct Texture {
    url: String,
}

#[derive(Deserialize)]
struct NameAnswer {
    id: String,
}

/// The name of the skin file in a profile answer. Only that name is taken
/// from the answer, never the address, so the file is always fetched from
/// the textures server. `None` when the profile uses the default skin.
fn skin_hash(profile_json: &str) -> Option<String> {
    let profile: Profile = serde_json::from_str(profile_json).ok()?;
    let property = profile.properties.iter().find(|property| property.name == "textures")?;
    let decoded = base64::engine::general_purpose::STANDARD.decode(property.value.trim()).ok()?;
    let textures: Textures = serde_json::from_slice(&decoded).ok()?;
    let url = textures.textures.skin?.url;
    let hash = url.rsplit('/').next()?;
    let plain = (8..=64).contains(&hash.len()) && hash.bytes().all(|byte| byte.is_ascii_hexdigit());
    plain.then(|| hash.to_string())
}

/// A GET whose "there is no such thing" is an answer, not a failure.
async fn get(client: &reqwest::Client, url: String) -> Result<Option<Vec<u8>>, DownloadError> {
    let request_error = |source| DownloadError::Request { url: url.clone(), source };
    let response = client.get(&url).send().await.map_err(request_error)?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_FOUND || status == reqwest::StatusCode::NO_CONTENT {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(DownloadError::Status { url, status });
    }
    let body = response.bytes().await.map_err(request_error)?;
    Ok((body.len() <= MAX_SKIN_BYTES).then(|| body.to_vec()))
}

/// Asks Mojang for the head `account` should show. `Ok(None)`: there is no
/// skin to show (an offline nick nobody bought, or the default skin).
pub async fn fetch(client: &reqwest::Client, mojang: &Mojang, account: &Account) -> Result<Option<Vec<u8>>, DownloadError> {
    let id = match account.kind {
        AccountKind::Microsoft => account.uuid.simple().to_string(),
        AccountKind::Offline => {
            let Some(answer) = get(client, format!("{}/{}", mojang.names, account.name)).await? else {
                return Ok(None);
            };
            match serde_json::from_slice::<NameAnswer>(&answer) {
                Ok(answer) if answer.id.len() == 32 && answer.id.bytes().all(|byte| byte.is_ascii_hexdigit()) => answer.id,
                _ => return Ok(None),
            }
        },
    };
    let Some(profile) = get(client, format!("{}/{id}", mojang.session)).await? else {
        return Ok(None);
    };
    let Some(hash) = skin_hash(&String::from_utf8_lossy(&profile)) else {
        return Ok(None);
    };
    let Some(skin) = get(client, format!("{}/{hash}", mojang.textures)).await? else {
        return Ok(None);
    };
    Ok(head_from_skin(&skin))
}

fn file(dirs: &Dirs, uuid: Uuid) -> PathBuf {
    dirs.heads().join(format!("{}.rgba", uuid.simple()))
}

/// The head kept from the last time it was fetched, so it shows at once and
/// without network.
pub fn cached(dirs: &Dirs, uuid: Uuid) -> Option<Vec<u8>> {
    std::fs::read(file(dirs, uuid)).ok().filter(|head| head.len() == HEAD_BYTES)
}

pub fn store(dirs: &Dirs, uuid: Uuid, head: &[u8]) -> io::Result<()> {
    std::fs::create_dir_all(dirs.heads())?;
    std::fs::write(file(dirs, uuid), head)
}

/// Drops the kept head: the account was removed, or has no skin any more.
pub fn forget(dirs: &Dirs, uuid: Uuid) {
    let _ = std::fs::remove_file(file(dirs, uuid));
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::*;
    use crate::{
        accounts::offline_uuid,
        http::{self, test_server},
    };

    const SKIN: [u8; 4] = [200, 150, 100, 255];
    const HAT: [u8; 4] = [10, 20, 30, 255];
    const HASH: &str = "7fd9ba42a7c81eeea22f1524271ae85a8e045ce0af5a6ae16c6406ae917e68b5";
    const PAID_ID: &str = "853c80ef3c3749fdaa49938b674adae6";

    fn png(image: &RgbaImage) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    /// A skin whose face is one colour, with whatever `hat` paints on the hat layer.
    fn skin(height: u32, hat: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let mut image = RgbaImage::from_pixel(64, height, Rgba([1, 2, 3, 255]));
        for y in 0..8 {
            for x in 0..8 {
                image.put_pixel(8 + x, 8 + y, Rgba(SKIN));
                image.put_pixel(40 + x, 8 + y, Rgba(hat(x, y)));
            }
        }
        png(&image)
    }

    fn pixel(head: &[u8], x: usize, y: usize) -> [u8; 4] {
        head[(y * SIDE + x) * 4..][..4].try_into().unwrap()
    }

    #[test]
    fn the_head_is_the_face_with_the_hat_over_it() {
        // The hat covers the top row, half covers one pixel, and leaves the rest clear.
        let head = head_from_skin(&skin(64, |x, y| match (x, y) {
            (_, 0) => HAT,
            (3, 4) => [0, 0, 0, 128],
            _ => [255, 255, 255, 0],
        }))
        .unwrap();

        assert_eq!(head.len(), SIDE * SIDE * 4);
        assert_eq!(pixel(&head, 5, 0), HAT);
        assert_eq!(pixel(&head, 5, 1), SKIN);
        assert_eq!(pixel(&head, 3, 4), [100, 75, 50, 255], "half of the face shows through");
    }

    #[test]
    fn an_old_skin_with_a_solid_hat_layer_shows_its_face() {
        let solid = head_from_skin(&skin(32, |_, _| [0, 0, 0, 255])).unwrap();
        assert_eq!(pixel(&solid, 0, 0), SKIN);

        let real_hat = head_from_skin(&skin(32, |x, _| if x == 0 { HAT } else { [0, 0, 0, 0] })).unwrap();
        assert_eq!((pixel(&real_hat, 0, 0), pixel(&real_hat, 1, 0)), (HAT, SKIN));
    }

    #[test]
    fn what_is_not_a_skin_gives_no_head() {
        assert_eq!(head_from_skin(b"not a png"), None);
        assert_eq!(head_from_skin(&png(&RgbaImage::new(32, 32))), None);
        assert_eq!(head_from_skin(&png(&RgbaImage::new(64, 48))), None);
    }

    /// A profile answer shaped like Mojang's, with `textures` as its textures.
    fn profile(textures: serde_json::Value) -> String {
        let inner = serde_json::json!({ "timestamp": 1, "profileId": PAID_ID, "profileName": "jeb_", "textures": textures });
        let value = base64::engine::general_purpose::STANDARD.encode(inner.to_string());
        serde_json::json!({ "id": PAID_ID, "name": "jeb_", "properties": [{ "name": "textures", "value": value }] }).to_string()
    }

    fn with_skin(url: &str) -> String {
        profile(serde_json::json!({ "SKIN": { "url": url }, "CAPE": { "url": "http://textures.minecraft.net/texture/9e50" } }))
    }

    #[test]
    fn only_the_name_of_the_skin_file_is_taken_from_the_profile() {
        assert_eq!(skin_hash(&with_skin(&format!("http://textures.minecraft.net/texture/{HASH}"))).as_deref(), Some(HASH));
        // Whatever server the answer names, the file is asked from the textures server.
        assert_eq!(skin_hash(&with_skin(&format!("https://evil.example/x/{HASH}"))).as_deref(), Some(HASH));
        assert_eq!(skin_hash(&with_skin("http://textures.minecraft.net/texture/../../etc/passwd")), None);
        assert_eq!(skin_hash(&with_skin("http://textures.minecraft.net/texture/abc")), None);
        assert_eq!(skin_hash(&profile(serde_json::json!({}))), None, "the default skin");
        assert_eq!(skin_hash(r#"{"id":"x","name":"y"}"#), None);
        assert_eq!(skin_hash("nope"), None);
    }

    fn account(name: &str, kind: AccountKind) -> Account {
        Account { uuid: offline_uuid(name), name: name.into(), kind }
    }

    /// Mojang's three servers on one local address.
    async fn mojang(routes: Vec<(&'static str, Vec<u8>)>) -> Mojang {
        let base = test_server::serve_paths(routes).await;
        Mojang { names: format!("{base}/names"), session: format!("{base}/session"), textures: format!("{base}/texture") }
    }

    fn leaked(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }

    #[tokio::test]
    async fn an_offline_account_gets_the_skin_of_the_paid_account_with_its_nick() {
        let skin_file = skin(64, |_, _| [0, 0, 0, 0]);
        let mojang = mojang(vec![
            ("/names/Alt_01", test_server::ok(format!(r#"{{"id":"{PAID_ID}","name":"Alt_01"}}"#).as_bytes())),
            (leaked(format!("/session/{PAID_ID}")), test_server::ok(with_skin(&format!("http://textures.minecraft.net/texture/{HASH}")).as_bytes())),
            (leaked(format!("/texture/{HASH}")), test_server::ok(&skin_file)),
        ])
        .await;
        let client = http::client();

        let head = fetch(&client, &mojang, &account("Alt_01", AccountKind::Offline)).await.unwrap().expect("a head");
        assert_eq!(pixel(&head, 4, 4), SKIN);

        // A nick nobody bought has no skin, and that is not an error.
        assert_eq!(fetch(&client, &mojang, &account("Ninguem_9", AccountKind::Offline)).await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_microsoft_account_is_asked_for_by_its_uuid() {
        let player = account("Jogador", AccountKind::Microsoft);
        let skin_file = skin(64, |_, _| HAT);
        let mojang = mojang(vec![
            (leaked(format!("/session/{}", player.uuid.simple())), test_server::ok(with_skin(&format!("http://textures.minecraft.net/texture/{HASH}")).as_bytes())),
            (leaked(format!("/texture/{HASH}")), test_server::ok(&skin_file)),
        ])
        .await;

        let head = fetch(&http::client(), &mojang, &player).await.unwrap().expect("a head");
        assert_eq!(pixel(&head, 0, 0), HAT);
    }

    #[tokio::test]
    async fn a_profile_with_the_default_skin_has_no_head() {
        let player = account("Jogador", AccountKind::Microsoft);
        let route = leaked(format!("/session/{}", player.uuid.simple()));
        let mojang = mojang(vec![(route, test_server::ok(profile(serde_json::json!({})).as_bytes()))]).await;
        assert_eq!(fetch(&http::client(), &mojang, &player).await.unwrap(), None);
    }

    #[test]
    fn a_head_is_kept_between_runs_and_forgotten_on_request() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().to_path_buf());
        let uuid = offline_uuid("Alt_01");
        assert_eq!(cached(&dirs, uuid), None);

        let head = vec![7_u8; SIDE * SIDE * 4];
        store(&dirs, uuid, &head).unwrap();
        assert_eq!(cached(&dirs, uuid), Some(head));
        assert_eq!(cached(&dirs, offline_uuid("Outro")), None);

        // A file cut short is not a head.
        std::fs::write(file(&dirs, uuid), [1, 2, 3]).unwrap();
        assert_eq!(cached(&dirs, uuid), None);

        forget(&dirs, uuid);
        assert!(!file(&dirs, uuid).exists());
        forget(&dirs, uuid);
    }

    #[tokio::test]
    #[ignore = "talks to Mojang"]
    async fn live_mojang_gives_a_head() {
        let client = http::client();
        let by_nick = fetch(&client, &Mojang::official(), &account("jeb_", AccountKind::Offline)).await.unwrap().expect("a head");
        assert_eq!(by_nick.len(), SIDE * SIDE * 4);

        let paid = Account { uuid: Uuid::parse_str(PAID_ID).unwrap(), name: "jeb_".into(), kind: AccountKind::Microsoft };
        let by_uuid = fetch(&client, &Mojang::official(), &paid).await.unwrap().expect("a head");
        assert_eq!(by_uuid, by_nick);
        for row in by_uuid.chunks(SIDE * 4) {
            println!("{}", row.chunks(4).map(|p| format!("{:02x}{:02x}{:02x}", p[0], p[1], p[2])).collect::<Vec<_>>().join(" "));
        }
    }
}
