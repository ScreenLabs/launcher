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

/// Update action in the sidebar.
pub fn menu_button(label: &str, width: f32) -> egui::Button<'static> {
    egui::Button::new(bold(label, 12.5).color(ON_INK))
        .fill(Color32::WHITE)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(width, 34.0))
        .corner_radius(CornerRadius::same(11))
}

/// The quieter one, for something the player may want but doesn't need.
pub fn menu_quiet_button(label: &str, width: f32) -> egui::Button<'static> {
    egui::Button::new(bold(label, 12.5).color(Color32::WHITE))
        .fill(white(0x30))
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(width, 34.0))
        .corner_radius(CornerRadius::same(11))
}

/// An orange button on the dark sheet.
pub fn primary_button(label: &str) -> egui::Button<'static> {
    egui::Button::new(bold(label, 14.0).color(ON_INK)).fill(PRIMARY).stroke(Stroke::NONE)
}

pub fn paint_texture(ui: &egui::Ui, texture: &TextureHandle, rect: Rect, radius: u8) {
    egui::Image::from_texture(texture).corner_radius(CornerRadius::same(radius)).paint_at(ui, rect);
}

/// Crop the portal around its central emblem without stretching it.
pub fn hero<R>(ui: &mut egui::Ui, texture: &TextureHandle, contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let background = ui.painter().add(egui::Shape::Noop);
    let shown = egui::Frame::NONE.inner_margin(Margin::symmetric(24, 20)).show(ui, |ui| {
        ui.visuals_mut().override_text_color = Some(Color32::WHITE);
        contents(ui)
    });
    let rect = shown.response.rect;
    let aspect = rect.aspect_ratio() / texture.aspect_ratio();
    let span = Vec2::new(aspect.min(1.0), aspect.recip().min(1.0));
    let uv = Rect::from_center_size(egui::pos2(0.5, 0.5), span);
    let image = egui::epaint::RectShape::filled(rect, CornerRadius::same(18), Color32::WHITE)
        .with_texture(texture.id(), uv);
    ui.painter().set(background, image);
    shown.inner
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

/// The pictures that are drawn once and reused every frame.
pub struct Art {
    pub frame: TextureHandle,
    pub hero: TextureHandle,
    pub logo: TextureHandle,
    /// The Screen mark, for what on a list is the network's own.
    pub mark: TextureHandle,
}

impl Art {
    pub fn load(ctx: &egui::Context) -> Art {
        let frame = gradient([256, 160], [16, 17, 23], &[Radial {
            center: [0.0, 0.0],
            radius: [0.36, 0.7],
            stops: &[(0.0, [56, 34, 26, 255]), (1.0, [16, 17, 23, 255])],
        }]);
        let mut portal = image::load_from_memory(include_bytes!(
            "../../../mod/src/main/resources/assets/screen/textures/gui/portal.png"
        )).expect("portal.png").into_rgb8();
        // Keep the sign bright and shade the left edge behind the pack title.
        let width = portal.width() as f32;
        for (x, _, pixel) in portal.enumerate_pixels_mut() {
            let t = (x as f32 / width * 2.0).min(1.0);
            for channel in &mut pixel.0 {
                *channel = (*channel as f32 * (0.16 + 0.84 * t.powi(3))) as u8;
            }
        }
        let hero = ColorImage::from_rgb([portal.width() as usize, portal.height() as usize], &portal);
        let logo = image::load_from_memory(include_bytes!("../assets/screen-logo.png"))
            .expect("o logo embutido é um PNG válido")
            .resize(360, 360, image::imageops::FilterType::CatmullRom)
            .to_rgba8();
        let logo = ColorImage::from_rgba_unmultiplied([logo.width() as usize, logo.height() as usize], &logo);

        let mark = image::load_from_memory(include_bytes!("../assets/screen-mark.png"))
            .expect("o símbolo embutido é um PNG válido")
            .resize(128, 128, image::imageops::FilterType::CatmullRom)
            .to_rgba8();
        let mark = ColorImage::from_rgba_unmultiplied([mark.width() as usize, mark.height() as usize], &mark);

        Art {
            frame: ctx.load_texture("frame", frame, TextureOptions::LINEAR),
            hero: ctx.load_texture("hero", hero, TextureOptions::LINEAR),
            logo: ctx.load_texture("logo", logo, TextureOptions::LINEAR),
            mark: ctx.load_texture("mark", mark, TextureOptions::LINEAR),
        }
    }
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

/// Window icon: the launcher's own block, so it is not mistaken for the panel,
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
