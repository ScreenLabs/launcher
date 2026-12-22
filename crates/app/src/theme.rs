//! Screen launcher palette, typography and artwork.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Rect, RichText, Stroke,
    TextStyle, TextureHandle, TextureOptions, Vec2,
};

pub const BG: Color32 = Color32::from_rgb(12, 12, 14);
pub const SURFACE: Color32 = Color32::from_rgb(21, 21, 24);
pub const SURFACE_2: Color32 = Color32::from_rgb(32, 32, 36);
pub const INK: Color32 = Color32::from_rgb(240, 240, 242);
pub const ON_INK: Color32 = Color32::from_rgb(17, 17, 19);
pub const MUTED: Color32 = Color32::from_rgb(156, 156, 166);
pub const TERMINAL: Color32 = Color32::from_rgb(8, 8, 10);
pub const PRIMARY: Color32 = Color32::from_rgb(255, 159, 26);
pub const GOOD: Color32 = Color32::from_rgb(74, 222, 128);
pub const BAD: Color32 = Color32::from_rgb(248, 113, 113);
pub const HAIRLINE: Color32 = white(0x14);
pub const HAIRLINE_2: Color32 = white(0x29);
pub const FILL_1: Color32 = white(0x08);
pub const FILL_2: Color32 = white(0x12);

/// White at the given opacity, for things that sit on a colored background.
pub const fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

/// `color` at the given opacity.
pub fn faded(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

const BOLD: &str = "bold";

pub fn text(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).size(size)
}

pub fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, FontFamily::Name(BOLD.into())))
}

pub fn muted(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).size(size).color(MUTED)
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(egui::Theme::Dark);

    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(INK);
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE_2;
    visuals.window_stroke = Stroke::new(1.0, HAIRLINE_2);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.extreme_bg_color = TERMINAL;
    visuals.text_edit_bg_color = Some(FILL_1);
    visuals.faint_bg_color = SURFACE;
    visuals.hyperlink_color = PRIMARY;
    visuals.error_fg_color = BAD;
    visuals.warn_fg_color = PRIMARY;
    visuals.selection.bg_fill = faded(PRIMARY, 70);
    visuals.selection.stroke = Stroke::new(1.0, INK);

    let radius = CornerRadius::same(10);
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = SURFACE;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, HAIRLINE);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, INK);
    widgets.noninteractive.corner_radius = radius;
    for (state, fill, border) in [
        (&mut widgets.inactive, FILL_2, HAIRLINE),
        (&mut widgets.hovered, HAIRLINE_2, HAIRLINE_2),
        (&mut widgets.active, HAIRLINE_2, PRIMARY),
        (&mut widgets.open, HAIRLINE_2, HAIRLINE_2),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, border);
        state.fg_stroke = Stroke::new(1.0, INK);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    ctx.set_visuals_of(egui::Theme::Dark, visuals);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(10.0, 8.0);
        style.spacing.button_padding = Vec2::new(14.0, 7.0);
        style.spacing.interact_size.y = 32.0;
        style.spacing.menu_margin = Margin::same(6);
        style.text_styles = [
            (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Heading, bold_font(36.0)),
            (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
        ]
        .into();
    });
}

/// Plus Jakarta Sans for text and JetBrains Mono for logs, as in the panel;
/// egui's own fonts stay behind them for symbols they do not have.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    };
    add("jakarta", include_bytes!("../assets/fonts/PlusJakartaSans-Medium.ttf"));
    add("jakarta-bold", include_bytes!("../assets/fonts/PlusJakartaSans-Bold.ttf"));
    add("jetbrains-mono", include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"));
    add("jersey", include_bytes!("../assets/fonts/Jersey10-Regular.ttf"));

    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    fonts.families.insert(FontFamily::Name("motd".into()), std::iter::once("jersey".to_string()).chain(fallback.clone()).collect());
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "jakarta".into());
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "jetbrains-mono".into());
    fonts.families.insert(FontFamily::Name(BOLD.into()), std::iter::once("jakarta-bold".to_string()).chain(fallback).collect());
    fonts
}

/// A block on the dark sheet: slightly lighter, with a hairline around it.
pub fn card() -> egui::Frame {
    egui::Frame::NONE
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, HAIRLINE))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::symmetric(20, 16))
}

/// Main launch action.
pub fn hero_button(label: &str, width: f32) -> egui::Button<'static> {
    egui::Button::new(bold(label, 17.0).color(ON_INK))
        .fill(PRIMARY)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(width, 50.0))
        .corner_radius(CornerRadius::same(14))
}

/// Secondary launch action.
pub fn hero_quiet_button(label: &str) -> egui::Button<'static> {
    egui::Button::new(bold(label, 14.0).color(Color32::WHITE))
        .fill(white(0x30))
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(0.0, 38.0))
        .corner_radius(CornerRadius::same(12))
}

/// An orange button on the dark sheet.
pub fn primary_button(label: &str) -> egui::Button<'static> {
    egui::Button::new(bold(label, 14.0).color(ON_INK)).fill(PRIMARY).stroke(Stroke::NONE)
}

pub fn paint_texture(ui: &egui::Ui, texture: &TextureHandle, rect: Rect, radius: u8) {
    egui::Image::from_texture(texture).corner_radius(CornerRadius::same(radius)).paint_at(ui, rect);
}

/// A thin bar that fills from the left.
pub fn progress_bar(ui: &mut egui::Ui, fraction: f32, width: f32, track: Color32, fill: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 8.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 4.0, track);
    let mut done = rect;
    done.set_width((rect.width() * fraction.clamp(0.0, 1.0)).max(8.0));
    ui.painter().rect_filled(done, 4.0, fill);
}

pub fn dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

/// The mark of an instance whose game is open: a green light with a halo.
pub fn playing_light(painter: &egui::Painter, center: egui::Pos2) {
    painter.circle_filled(center, 8.0, faded(GOOD, 40));
    painter.circle_filled(center, 4.0, GOOD);
}

/// The pictures that are drawn once and reused every frame.
pub struct Art {
    pub frame: TextureHandle,
    /// Péricles, the launcher's slime.
    pub slime: TextureHandle,
    /// The Screen mark, for what on a list is the network's own.
    pub mark: TextureHandle,
    /// The pictures an instance can wear without the player having one. The
    /// first is what it starts with.
    pub blocks: Vec<Block>,
}

impl Art {
    pub fn load(ctx: &egui::Context) -> Art {
        let frame = gradient([256, 160], [16, 17, 23], &[Radial {
            center: [0.0, 0.0],
            radius: [0.36, 0.7],
            stops: &[(0.0, [56, 34, 26, 255]), (1.0, [16, 17, 23, 255])],
        }]);
        let slime = image::load_from_memory(include_bytes!("../assets/launcher-icon.png"))
            .expect("o ícone embutido é um PNG válido")
            .resize(88, 88, image::imageops::FilterType::CatmullRom)
            .to_rgba8();
        let slime = ColorImage::from_rgba_unmultiplied([slime.width() as usize, slime.height() as usize], &slime);

        let mark = image::load_from_memory(include_bytes!("../assets/screen-mark.png"))
            .expect("o símbolo embutido é um PNG válido")
            .resize(128, 128, image::imageops::FilterType::CatmullRom)
            .to_rgba8();
        let mark = ColorImage::from_rgba_unmultiplied([mark.width() as usize, mark.height() as usize], &mark);

        Art {
            frame: ctx.load_texture("frame", frame, TextureOptions::LINEAR),
            slime: ctx.load_texture("slime", slime, TextureOptions::LINEAR),
            mark: ctx.load_texture("mark", mark, TextureOptions::LINEAR),
            blocks: BLOCKS.iter().map(|(name, paint)| Block::load(ctx, name, *paint)).collect(),
        }
    }
}

/// One of [`Art::blocks`].
pub struct Block {
    pub name: &'static str,
    /// [`BLOCK_SIDE`] by [`BLOCK_SIDE`], RGBA.
    pub pixels: Vec<u8>,
    pub texture: TextureHandle,
}

impl Block {
    fn load(ctx: &egui::Context, name: &'static str, paint: Paint) -> Block {
        let pixels = block(paint);
        let image = ColorImage::from_rgba_unmultiplied([BLOCK_SIDE, BLOCK_SIDE], &pixels);
        Block { name, texture: ctx.load_texture(format!("block-{name}"), image, TextureOptions::LINEAR), pixels }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    Top,
    Side,
}

/// The color of one square of a face, eight by eight, before the light.
type Paint = fn(Face, usize, usize) -> [f32; 3];

const BLOCKS: [(&str, Paint); 5] = [("Pedra", stone), ("Grama", grass), ("Madeira", wood), ("Cristal", crystal), ("Lava", lava)];

/// The side of a block's picture.
const BLOCK_SIDE: usize = 64;

/// Always the same unevenness, from -1 to 1, for each square.
fn grain(face: Face, x: usize, y: usize) -> f32 {
    let mixed = (x as u32 * 73 + y as u32 * 151 + if face == Face::Top { 17 } else { 0 }).wrapping_mul(2_654_435_761);
    (mixed >> 24) as f32 / 127.5 - 1.0
}

fn toned(color: [f32; 3], by: f32) -> [f32; 3] {
    color.map(|channel| channel + by)
}

fn stone(face: Face, x: usize, y: usize) -> [f32; 3] {
    toned([196.0, 196.0, 206.0], grain(face, x, y) * 7.0)
}

fn grass(face: Face, x: usize, y: usize) -> [f32; 3] {
    /// How far the grass comes down each column of a side.
    const FRINGE: [usize; 8] = [2, 1, 3, 2, 1, 2, 3, 1];
    let noise = grain(face, x, y) * 12.0;
    if face == Face::Top || y < FRINGE[x] { toned([112.0, 196.0, 74.0], noise) } else { toned([176.0, 122.0, 80.0], noise) }
}

fn wood(face: Face, x: usize, y: usize) -> [f32; 3] {
    match face {
        // Rings, from the bark in.
        Face::Top => match x.min(y).min(7 - x).min(7 - y) {
            0 => [150.0, 104.0, 62.0],
            1 | 3 => [226.0, 180.0, 114.0],
            _ => [196.0, 146.0, 86.0],
        },
        Face::Side => toned(if [1, 4, 6].contains(&x) { [132.0, 90.0, 54.0] } else { [176.0, 124.0, 76.0] }, grain(face, x, y) * 8.0),
    }
}

fn crystal(face: Face, x: usize, y: usize) -> [f32; 3] {
    // Two bands of shine across the face, and a brighter edge.
    let shine = match (x + y) % 9 {
        3 => 70.0,
        4 => 34.0,
        _ => grain(face, x, y) * 8.0,
    };
    let edge = if x == 0 || y == 0 || x == 7 || y == 7 { 26.0 } else { 0.0 };
    toned([84.0, 196.0, 226.0], shine.max(edge))
}

fn lava(face: Face, x: usize, y: usize) -> [f32; 3] {
    const CRACKS: [&[u8; 8]; 8] = [b"..#....#", b".##...##", b".#..###.", b"###.#...", b"..###...", b"...#.##.", b".###..##", b"##.....#"];
    let glowing = CRACKS[y][x] == b'#';
    if glowing { toned([255.0, 150.0, 40.0], grain(face, x, y) * 22.0) } else { toned([92.0, 62.0, 66.0], grain(face, x, y) * 8.0) }
}

/// A block seen from a corner, lit from above.
fn block(paint: Paint) -> Vec<u8> {
    const SIDE: usize = BLOCK_SIDE;
    /// Each pixel is the average of this many by this many points.
    const POINTS: usize = 4;
    const LEFT: f32 = 0.70;
    const RIGHT: f32 = 0.50;
    let square = |share: f32| ((share * 8.0) as usize).min(7);
    let lit = |color: [f32; 3], light: f32| color.map(|channel| (channel * light).clamp(0.0, 255.0));
    // Half the width, half the height of the top, and how tall the sides are.
    let (wide, half, tall) = (26.0, 14.0, 29.0);
    let color_at = |x: f32, y: f32| {
        let (x, y) = (x - 32.0, y - (32.0 - tall / 2.0));
        let edge = half * (1.0 - x.abs() / wide);
        match () {
            () if edge < 0.0 || y < -edge || y > edge + tall => None,
            () if y <= edge => {
                let (along, across) = (x / wide, y / half);
                Some(lit(paint(Face::Top, square((across + along + 1.0) / 2.0), square((across - along + 1.0) / 2.0)), 1.0))
            },
            () => {
                let light = if x < 0.0 { LEFT } else { RIGHT };
                let across = if x < 0.0 { x / wide + 1.0 } else { x / wide };
                Some(lit(paint(Face::Side, square(across), square((y - edge) / tall)), light))
            },
        }
    };
    let mut pixels = Vec::with_capacity(SIDE * SIDE * 4);
    for index in 0..SIDE * SIDE {
        let (mut sum, mut inside) = ([0.0; 3], 0.0);
        for point in 0..POINTS * POINTS {
            let at = |pixel: usize, point: usize| pixel as f32 + (point as f32 + 0.5) / POINTS as f32;
            if let Some(color) = color_at(at(index % SIDE, point % POINTS), at(index / SIDE, point / POINTS)) {
                inside += 1.0;
                for channel in 0..3 {
                    sum[channel] += color[channel];
                }
            }
        }
        pixels.extend(sum.map(|channel| if inside > 0.0 { (channel / inside) as u8 } else { 0 }));
        pixels.push((inside * 255.0 / (POINTS * POINTS) as f32) as u8);
    }
    pixels
}

/// One CSS `radial-gradient`: an ellipse around `center`, sizes as a share of
/// the picture, and colors along the way out.
struct Radial {
    center: [f32; 2],
    radius: [f32; 2],
    stops: &'static [(f32, [u8; 4])],
}

impl Radial {
    fn color_at(&self, u: f32, v: f32) -> [f32; 4] {
        let distance = ((u - self.center[0]) / self.radius[0]).hypot((v - self.center[1]) / self.radius[1]);
        let last = self.stops.len() - 1;
        let after = self.stops.iter().position(|(at, _)| distance <= *at).unwrap_or(last).max(1);
        let ((from_at, from), (to_at, to)) = (self.stops[after - 1], self.stops[after]);
        let mix = ((distance - from_at) / (to_at - from_at)).clamp(0.0, 1.0);
        std::array::from_fn(|channel| from[channel] as f32 + (to[channel] as f32 - from[channel] as f32) * mix)
    }
}

/// Paints the layers over `base`, the first one at the bottom.
fn gradient(size: [usize; 2], base: [u8; 3], layers: &[Radial]) -> ColorImage {
    let mut pixels = Vec::with_capacity(size[0] * size[1] * 4);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let (u, v) = ((x as f32 + 0.5) / size[0] as f32, (y as f32 + 0.5) / size[1] as f32);
            let mut color = base.map(f32::from);
            for layer in layers {
                let over = layer.color_at(u, v);
                let alpha = over[3] / 255.0;
                for channel in 0..3 {
                    color[channel] += (over[channel] - color[channel]) * alpha;
                }
            }
            pixels.extend(color.map(|channel| channel.round() as u8));
            pixels.push(255);
        }
    }
    ColorImage::from_rgba_unmultiplied(size, &pixels)
}

/// Window icon: Péricles, the launcher's slime, so it is not mistaken for the panel,
/// which uses the network's "S".
pub fn icon() -> egui::IconData {
    let icon = image::load_from_memory(include_bytes!("../assets/launcher-icon.png")).expect("o ícone embutido é um PNG válido").to_rgba8();
    egui::IconData { width: icon.width(), height: icon.height(), rgba: icon.into_raw() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_starts_at_the_first_color_and_ends_at_the_base() {
        // The panel frame: light orange in the top right corner, deep orange far from it.
        let image = gradient([64, 64], [0xc2, 0x41, 0x0c], &[Radial {
            center: [1.0, 0.0],
            radius: [0.9, 1.2],
            stops: &[(0.0, [0xff, 0xc0, 0x67, 255]), (0.45, [0xf9, 0x73, 0x16, 255]), (1.0, [0xc2, 0x41, 0x0c, 255])],
        }]);
        let top_right = image.pixels()[63];
        let bottom_left = image.pixels()[63 * 64];
        assert!(top_right.r() >= 0xfe && top_right.g() >= 0xbc, "{top_right:?}");
        assert_eq!(bottom_left, Color32::from_rgb(0xc2, 0x41, 0x0c));
    }

    #[test]
    fn a_layer_that_fades_out_leaves_the_base_showing() {
        let image = gradient([64, 64], [0xee, 0x6a, 0x10], &[Radial {
            center: [0.0, 1.0],
            radius: [0.9, 0.8],
            stops: &[(0.0, [0xb9, 0x3c, 0x04, 255]), (0.7, [0xb9, 0x3c, 0x04, 0])],
        }]);
        assert_eq!(image.pixels()[63], Color32::from_rgb(0xee, 0x6a, 0x10), "top right is far from the layer");
        let bottom_left = image.pixels()[63 * 64];
        assert!(bottom_left.r() < 0xc0 && bottom_left.g() < 0x45, "{bottom_left:?}");
    }
}
