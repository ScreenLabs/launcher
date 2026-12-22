//! Draws the launcher's icon: Péricles, a yellow slime. Each base size is
//! drawn pixel by pixel instead of shrunk, so the icon stays sharp in the
//! taskbar.

use image::{Rgba, RgbaImage, imageops};

const OUTLINE: [u8; 3] = [0x5a, 0x2a, 0x08];
/// The see-through skin around the body, where light passes.
const SHELL: [u8; 3] = [0xd8, 0xae, 0x4c];
const SHELL_LIGHT: [u8; 3] = [0xff, 0xe8, 0x9c];
/// The side away from the light, top to bottom, and the bubbles in it.
const SIDE: [[u8; 3]; 3] = [[0xc4, 0x8a, 0x24], [0xb8, 0x78, 0x20], [0xa8, 0x64, 0x1c]];
const BUBBLE: [u8; 3] = [0xd6, 0xa0, 0x3c];

/// Péricles at one canvas size: the side on the left, the face on the right.
struct Base {
    canvas: u32,
    /// The first column of the side, and how many it has.
    left: u32,
    side: u32,
    /// The top row at the edge between the two, and the bottom one.
    top: u32,
    bottom: u32,
    /// How far the top comes down by the far end of the side.
    fall: u32,
    /// The columns of the face where everything steps one pixel down. They
    /// sit between the eyes, so no eye is cut in two.
    steps: &'static [u32],
    /// Thickness of the skin.
    skin: u32,
    /// The face from its top down, before the steps: the right half of the
    /// mouth is one row up to end level. The last row repeats until the bottom.
    face: &'static [&'static str],
    /// Bubbles in the side: column, and row from the top.
    bubbles: &'static [(u32, u32)],
}

const BASES: [Base; 3] = [
    Base {
        canvas: 16,
        left: 1,
        side: 4,
        top: 2,
        bottom: 13,
        fall: 2,
        steps: &[9],
        skin: 1,
        face: &[
            "SSSSSSSSSS",
            "HLLLHLLLHS",
            "HDWDHDWDHS",
            "HDGDHDGDHS",
            "HCCCHCCCHS",
            "BBMBBBMBBS",
            "BBBMMMBBBS",
            "OBBBBBBBBS",
            "OOBBBBBOOS",
        ],
        bubbles: &[(2, 4)],
    },
    Base {
        canvas: 24,
        left: 2,
        side: 6,
        top: 3,
        bottom: 20,
        fall: 3,
        steps: &[6, 13],
        skin: 1,
        face: &[
            "SSSSSSSSSSSSSS",
            "HHHHHHHHHHHHHS",
            "HLLLLLHLLLLLHS",
            "HDAAADHDAAADHS",
            "HDWAADHDWAADHS",
            "HDAGGDHDAGGDHS",
            "HDDDDDHDDDDDHS",
            "HCCCCCHCCCCCHS",
            "BBBBBBBBMBBBBS",
            "BBBBMBMMBBBBBS",
            "BBBBBMBBBBBBBS",
            "OOBBBBBBBBBBBS",
            "OOOBBBBBBBBBOS",
            "OOOBBRRRBBBOOS",
        ],
        bubbles: &[(3, 4), (2, 8), (4, 11)],
    },
    Base {
        canvas: 32,
        left: 2,
        side: 9,
        top: 3,
        bottom: 28,
        fall: 5,
        steps: &[9, 17],
        skin: 2,
        face: &[
            "TTTTSSSSSSSSSSSSSSS",
            "TTTSSSSSSSSSSSSSSSS",
            "HHHHHHHHHHHHHHHHHSS",
            "HLLLLLLLHLLLLLLLHSS",
            "HHlllllLHHlllllLHSS",
            "HHDAAAADHHDAAAADHSS",
            "HHDWWAADHHDWWAADHSS",
            "HHDWAAADHHDWAAADHSS",
            "HHDAGGGDHHDAGGGDHSS",
            "HHDDDDDDHHDDDDDDHSS",
            "HHCCCCCCHHCCCCCCHSS",
            "BBCCCCCCBBCCCCCCBSS",
            "BBBBBBBBBBBMBBBBBSS",
            "BBBBBBMBBMMBBBBBBSS",
            "BBBBBBBMMBBBBBBBBSS",
            "OOOBBBBBBBBBBBBBBSS",
            "OOOOBBBBBBBBBBBBOSS",
            "OOOOBBBBRRRBBBBOOSS",
            "OOOOBBRRRRRRBBOOOSS",
            "OOOORRRRRRRRROOOOSS",
        ],
        bubbles: &[(5, 4), (6, 4), (5, 5), (6, 5), (3, 10), (6, 14), (7, 14), (6, 15), (7, 15)],
    },
];

/// The color of a letter of a [`Base::face`].
fn ink(letter: u8) -> [u8; 3] {
    match letter {
        b'S' => SHELL,
        b'T' => SHELL_LIGHT,
        // The body, light to dark.
        b'H' => [0xff, 0xd2, 0x4a],
        b'B' => [0xff, 0xba, 0x32],
        b'R' => [0xff, 0xa4, 0x3c],
        b'O' => [0xec, 0x82, 0x1e],
        // The eyes: lid, frame, amber, the glow inside and the shine.
        b'L' => [0x7a, 0x44, 0x08],
        b'l' => [0x94, 0x58, 0x0a],
        b'D' => [0xa0, 0x68, 0x06],
        b'A' => [0xd0, 0x92, 0x08],
        b'G' => [0xfa, 0xc8, 0x08],
        b'W' => [0xff, 0xf2, 0xc8],
        b'C' => [0xff, 0xdc, 0x8c],
        b'M' => [0x8a, 0x4a, 0x0a],
        other => unreachable!("no color for {}", other as char),
    }
}

/// The icon at `size`, enlarged by a whole factor from the largest base that
/// divides it. `None` when no base does.
pub fn draw(size: u32) -> Option<RgbaImage> {
    let base = BASES.iter().rev().find(|base| size >= base.canvas && size.is_multiple_of(base.canvas))?;
    Some(imageops::resize(&slime(base, base.face), size, size, imageops::FilterType::Nearest))
}

/// The rows of the largest face with the eyes.
const EYES: std::ops::Range<usize> = 3..10;
/// Asleep, or in the middle of a blink: the lids are two hanging arcs.
const CLOSED: [&str; 7] = [
    "HHHHHHHHHHHHHHHHHSS",
    "HHHHHHHHHHHHHHHHHSS",
    "HHHHHHHHHHHHHHHHHSS",
    "HLHHHHHLHLHHHHHLHSS",
    "HHLLLLLHHHLLLLLHHSS",
    "HHHHHHHHHHHHHHHHHSS",
    "HHHHHHHHHHHHHHHHHSS",
];
/// Laughing: the same arcs, upside down.
const HAPPY: [&str; 7] = [
    "HHHHHHHHHHHHHHHHHSS",
    "HHHHHHHHHHHHHHHHHSS",
    "HHLLLLLHHHLLLLLHHSS",
    "HLLHHHLLHLLHHHLLHSS",
    "HLHHHHHLHLHHHHHLHSS",
    "HHHHHHHHHHHHHHHHHSS",
    "HHHHHHHHHHHHHHHHHSS",
];
/// Inside the frame of an eye that looks to the left, right, up and down: a
/// dark pupil with its shine on that side.
const GAZES: [[&str; 4]; 4] = [
    ["AAAA", "WLAA", "LLAG", "AAGG"],
    ["AAAA", "AAWL", "GALL", "GGAA"],
    ["AWLA", "ALLA", "AAAA", "GGGG"],
    ["AAAA", "AAAA", "AWLA", "GLLG"],
];

/// The faces the mod uses, in the order of its `SlimeMood.Face`: eyes open,
/// closed, looking left, right, up and down, and happy.
const FRAMES: u32 = 7;

/// What the mod draws in the game: the slime of 32 pixels with each face, side by side.
pub fn sheet() -> RgbaImage {
    let base = &BASES[2];
    let mut faces: Vec<Vec<String>> = vec![base.face.iter().map(|row| row.to_string()).collect(); FRAMES as usize];
    for (frame, eyes) in [(1, CLOSED), (6, HAPPY)] {
        for (row, drawn) in EYES.zip(eyes) {
            faces[frame][row] = drawn.to_string();
        }
    }
    for (frame, gaze) in (2..).zip(GAZES) {
        for (row, inside) in (EYES.start + 2..).zip(gaze) {
            for eye in [3..7, 11..15] {
                faces[frame][row].replace_range(eye, inside);
            }
        }
    }

    let mut sheet = RgbaImage::new(base.canvas * FRAMES, base.canvas);
    for (frame, face) in (0..).zip(&faces) {
        let rows: Vec<&str> = face.iter().map(String::as_str).collect();
        imageops::replace(&mut sheet, &slime(base, &rows), frame * i64::from(base.canvas), 0);
    }
    sheet
}

fn slime(base: &Base, face: &[&str]) -> RgbaImage {
    let mut picture = RgbaImage::new(base.canvas, base.canvas);
    let mut put = |x: u32, y: u32, [r, g, b]: [u8; 3]| picture.put_pixel(x, y, Rgba([r, g, b, 255]));

    for column in 0..base.side {
        let away = base.side - 1 - column;
        let top = base.top + (away * base.fall).div_ceil(base.side - 1);
        let bottom = base.bottom - u32::from(away > base.side / 2);
        for y in top..=bottom {
            let edge = column < base.skin || y < top + base.skin || y + base.skin > bottom;
            let color = if edge {
                SHELL
            } else if base.bubbles.contains(&(column, y - top)) {
                BUBBLE
            } else {
                SIDE[((y - top) * 3 / (bottom - top + 1)) as usize]
            };
            put(base.left + column, y, color);
        }
    }

    let width = face[0].len() as u32;
    for column in 0..width {
        let top = base.top + base.steps.iter().filter(|step| column >= **step).count() as u32;
        let bottom = base.bottom - u32::from(column > width / 2);
        for y in top..=bottom {
            let row = ((y - top) as usize).min(face.len() - 1);
            let color = if y + base.skin > bottom { SHELL } else { ink(face[row].as_bytes()[column as usize]) };
            put(base.left + base.side + column, y, color);
        }
    }

    outline(&mut picture);
    picture
}

/// Paints the empty pixels that touch the drawing.
fn outline(picture: &mut RgbaImage) {
    let drawing = picture.clone();
    let filled = |x: u32, y: u32| drawing.get_pixel_checked(x, y).is_some_and(|pixel| pixel[3] > 0);
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        if !filled(x, y) && (filled(x + 1, y) || filled(x, y + 1) || filled(x.wrapping_sub(1), y) || filled(x, y.wrapping_sub(1))) {
            *pixel = Rgba([OUTLINE[0], OUTLINE[1], OUTLINE[2], 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_of_a_face_is_as_wide_as_the_first() {
        for base in &BASES {
            assert!(base.face.iter().all(|row| row.len() == base.face[0].len()), "{}", base.canvas);
        }
    }

    #[test]
    fn the_slime_and_its_outline_fit_every_base() {
        for base in &BASES {
            let picture = slime(base, base.face);
            let edge = base.canvas - 1;
            let filled = picture.pixels().filter(|pixel| pixel[3] > 0).count() as u32;
            assert!(filled > base.canvas * base.canvas / 2, "{}", base.canvas);
            // A slime cut by the canvas would leave body colors on its border.
            for (x, y, pixel) in picture.enumerate_pixels() {
                if x == 0 || y == 0 || x == edge || y == edge {
                    assert!(pixel[3] == 0 || pixel.0[..3] == OUTLINE, "{}: {x},{y}", base.canvas);
                }
            }
        }
    }

    #[test]
    fn a_size_no_base_divides_has_no_icon() {
        assert!(draw(20).is_none());
        assert!(draw(0).is_none());
    }

    #[test]
    fn the_picture_in_the_launcher_is_the_one_drawn_here() {
        let shipped = image::load_from_memory(include_bytes!("../../app/assets/launcher-icon.png")).unwrap().into_rgba8();
        assert!(shipped == draw(256).unwrap(), "rode `cargo run -p xtask -- icon` de novo");
    }

    #[test]
    fn the_faces_in_the_sheet_only_change_the_eyes() {
        let sheet = sheet();
        assert_eq!(sheet.dimensions(), (32 * FRAMES, 32));
        let frames: Vec<RgbaImage> = (0..FRAMES).map(|frame| imageops::crop_imm(&sheet, frame * 32, 0, 32, 32).to_image()).collect();
        assert!(frames[0] == draw(32).unwrap());
        for (index, frame) in frames.iter().enumerate().skip(1) {
            let changed: Vec<u32> = frames[0].enumerate_pixels().filter(|(x, y, pixel)| frame.get_pixel(*x, *y) != *pixel).map(|(_, y, _)| y).collect();
            // The eyes are rows 3 to 9 of the face, which starts at 3 and steps down twice.
            assert!(changed.iter().all(|y| (6..=14).contains(y)), "{index}");
            assert!(frames[..index].iter().all(|before| before != frame), "{index}");
        }
    }

    #[test]
    fn the_art_in_the_mod_is_the_one_drawn_here() {
        let shipped = |name: &str| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mod/src/main/resources/assets/screen").join(name);
            image::open(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())).into_rgba8()
        };
        assert!(shipped("icon.png") == draw(128).unwrap(), "rode `cargo run -p xtask -- mod-art` de novo");
        assert!(shipped("textures/gui/pericles.png") == sheet(), "rode `cargo run -p xtask -- mod-art` de novo");
    }
}
