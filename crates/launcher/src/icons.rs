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

use image::{RgbaImage, imageops};

use crate::{
    dirs::Dirs,
    http::{part_path, sha1_bytes},
};

/// An icon is `SIDE` by `SIDE` pixels, four bytes each (RGBA, not premultiplied).
pub const SIDE: usize = 64;
const ICON_BYTES: usize = SIDE * SIDE * 4;
/// A picture wider or taller than this is not read at all.
const MAX_PICTURE_SIDE: u32 = 4096;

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
    use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

    use super::*;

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
}
