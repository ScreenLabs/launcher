//! Draws the launcher's icon: a block with embers dripping where grass would
//! be. Each base size is drawn pixel by pixel instead of shrunk, so the icon
//! stays sharp in the taskbar.

use image::{Rgba, RgbaImage, imageops};

/// Embers, light to dark, sampled from the network's logo.
const EMBER: [[u8; 3]; 7] = [
    [0xff, 0xf0, 0xa0],
    [0xfc, 0xdc, 0x60],
    [0xfc, 0xc0, 0x40],
    [0xfc, 0x9c, 0x18],
    [0xf4, 0x7c, 0x14],
    [0xe4, 0x58, 0x0c],
    [0xc8, 0x3c, 0x08],
];
const DIRT: [[u8; 3]; 4] = [[0xa0, 0x50, 0x2a], [0x7c, 0x36, 0x1e], [0x5e, 0x24, 0x17], [0x45, 0x18, 0x11]];
const OUTLINE: [u8; 3] = [0x5a, 0x0c, 0x0a];

/// The block at one canvas size.
struct Base {
    canvas: u32,
    /// Half the width of the block, which is also the height of its sides.
    side: u32,
    top: u32,
    /// How far the embers run down each column of a side.
    drip: &'static [u32],
    /// Thickness of the dark tip of a drip.
    tip: u32,
    /// Whether the edge between the top and the sides catches light.
    rim: bool,
}

const BASES: [Base; 3] = [
    Base { canvas: 16, side: 7, top: 1, drip: &[2, 3, 2, 3, 2, 2, 3], tip: 1, rim: false },
    Base { canvas: 24, side: 10, top: 2, drip: &[4, 4, 5, 3, 3, 5, 5, 4, 3, 4], tip: 1, rim: true },
    Base { canvas: 32, side: 14, top: 2, drip: &[5, 5, 6, 6, 4, 4, 7, 7, 5, 5, 4, 4, 6, 6], tip: 2, rim: true },
];

/// The icon at `size`, enlarged by a whole factor from the largest base that
/// divides it. `None` when no base does.
pub fn draw(size: u32) -> Option<RgbaImage> {
    let base = BASES.iter().rev().find(|base| size >= base.canvas && size.is_multiple_of(base.canvas))?;
    Some(imageops::resize(&block(base), size, size, imageops::FilterType::Nearest))
}

/// Fixed speckle, so the same icon comes out every time.
fn speckle(column: u32, row: u32) -> u32 {
    (column * 7 + row * 13 + column * row * 3) % 11
}

fn block(base: &Base) -> RgbaImage {
    let mut picture = RgbaImage::new(base.canvas, base.canvas);
    let left = base.canvas / 2 - base.side;
    let mut put = |x: u32, y: u32, [r, g, b]: [u8; 3]| picture.put_pixel(x, y, Rgba([r, g, b, 255]));

    for column in 0..2 * base.side {
        let lit = column < base.side;
        let from_edge = if lit { column } else { 2 * base.side - 1 - column };
        let first = (base.side - 1 - from_edge) / 2;
        let last = base.side - 1 - first;

        for row in first..=last {
            let tone = match speckle(column / 2, row / 2) {
                _ if row == first => usize::from(!lit),
                0 => 1,
                1 | 2 => 4,
                3 | 4 => 2,
                _ => 3,
            };
            put(left + column, base.top + row, EMBER[tone]);
        }

        let across = if lit { column } else { column - base.side };
        let drip = base.drip[(across as usize + if lit { 0 } else { 3 }) % base.drip.len()];
        for down in 0..base.side {
            let color = if down == 0 && base.rim {
                EMBER[if lit { 2 } else { 3 }]
            } else if down < drip {
                EMBER[if lit { 4 } else { 5 } + usize::from(down + base.tip >= drip)]
            } else {
                let shade = if lit { 1 } else { 2 };
                DIRT[match speckle(across / 2, down / 2 + if lit { 0 } else { 5 }) {
                    0 => shade - 1,
                    4 => shade + 1,
                    _ => shade,
                }]
            };
            put(left + column, base.top + last + 1 + down, color);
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
    fn the_block_and_its_outline_fit_every_base() {
        for base in &BASES {
            let picture = block(base);
            let edge = base.canvas - 1;
            let filled = picture.pixels().filter(|pixel| pixel[3] > 0).count() as u32;
            assert!(filled > base.canvas * base.canvas / 2, "{}", base.canvas);
            // A block cut by the canvas would leave body colors on its border.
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
}
