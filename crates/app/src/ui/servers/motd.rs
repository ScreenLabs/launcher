//! Minecraft bitmap providers are read from the local client, never bundled.
use std::{collections::HashMap, fs::File, io::Read};

use eframe::egui::{self, Color32, Rect, pos2, vec2};
use launcher::dirs::Dirs;
use schema::text_component::{FlatTextComponent, TextComponentStyle};
use zip::ZipArchive;

const BIGGEST: f32 = 2.0;

#[derive(Default)]
pub(in crate::ui) struct Font {
    pages: Vec<egui::TextureHandle>,
    glyphs: HashMap<char, Glyph>,
}

struct Glyph {
    page: usize,
    uv: Rect,
    size: egui::Vec2,
    top: f32,
    advance: f32,
}

fn resource(jar: &mut ZipArchive<File>, name: &str) -> Option<Vec<u8>> {
    let file = jar.by_name(name).ok()?;
    let mut bytes = Vec::new();
    file.take(1 << 20).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// How big a pixel of the font is drawn: twice its size, as in the game's own
/// list, or less when the `widest` line does not fit in `width`. Below twice
/// it stops at whole pixels of the screen, so the letters stay sharp.
fn scale(widest: f32, width: f32, pixels_per_point: f32) -> f32 {
    if widest * BIGGEST <= width {
        return BIGGEST;
    }
    ((width / widest * pixels_per_point).floor() / pixels_per_point).clamp(1.0, BIGGEST)
}

impl Font {
    pub fn load(ctx: &egui::Context, dirs: &Dirs, version: &str) -> Self {
        let path = dirs.versions().join(version).join(format!("{version}.jar"));
        let mut font = Self::default();
        if let Some(mut jar) = File::open(path).ok().and_then(|f| ZipArchive::new(f).ok())
            && let Some(bytes) = resource(&mut jar, "assets/minecraft/font/include/default.json")
            && let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes)
            && let Some(providers) = json["providers"].as_array()
        {
            for provider in providers {
                font.add_page(ctx, &mut jar, provider);
            }
        }
        font
    }

    fn add_page(&mut self, ctx: &egui::Context, jar: &mut ZipArchive<File>, provider: &serde_json::Value) -> Option<()> {
        let name = provider["file"].as_str()?.strip_prefix("minecraft:font/")?;
        let rows = provider["chars"].as_array()?;
        let cols = rows.first()?.as_str()?.chars().count() as u32;
        let height = provider["height"].as_u64().unwrap_or(8) as f32;
        let top = 7.0 - provider["ascent"].as_i64()? as f32;
        let bytes = resource(jar, &format!("assets/minecraft/textures/font/{name}"))?;
        let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(1024);
        limits.max_image_height = Some(1024);
        reader.limits(limits);
        let image = reader.decode().ok()?.into_rgba8();
        let (w, h) = image.dimensions();
        let cw = w.checked_div(cols)?;
        let ch = h / rows.len() as u32;
        if cw == 0 || ch == 0 || !(1.0..=32.0).contains(&height) {
            return None;
        }
        let page = self.pages.len();
        let pixels = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &image);
        self.pages.push(ctx.load_texture(name, pixels, egui::TextureOptions::NEAREST));
        let scale = height / ch as f32;
        for (row, line) in rows.iter().enumerate() {
            for (col, c) in line.as_str()?.chars().take(cols as usize).enumerate() {
                if c == '\0' || c == ' ' {
                    continue;
                }
                let x = col as u32 * cw;
                let y = row as u32 * ch;
                let Some(last) = (0..cw).rev().find(|dx| (y..y + ch).any(|py| image.get_pixel(x + dx, py)[3] != 0)) else {
                    continue;
                };
                let uv = |x: u32, y: u32| pos2(x as f32 / w as f32, y as f32 / h as f32);
                self.glyphs.entry(c).or_insert(Glyph {
                    page,
                    top,
                    uv: Rect::from_min_max(uv(x, y), uv(x + cw, y + ch)),
                    size: vec2(cw as f32 * scale, height),
                    advance: ((last + 1) as f32 * scale).round() + 1.0,
                });
            }
        }
        Some(())
    }

    pub fn show(&self, ui: &mut egui::Ui, description: &FlatTextComponent) {
        let fallback = |scale: f32| egui::FontId::new(10.0 * scale, egui::FontFamily::Name("motd".into()));
        let mut runs = description.runs.iter().peekable();
        let plain = TextComponentStyle::default();
        let mut letters = Vec::new();
        for (index, c) in description.content.char_indices().take(1024).filter(|&(_, c)| c != '\r') {
            while runs.peek().is_some_and(|run| run.range.end <= index) {
                runs.next();
            }
            let style = runs.peek().filter(|run| run.range.contains(&index)).map_or(&plain, |run| &run.style);
            let advance = match c {
                ' ' => 4.0,
                '\n' => 0.0,
                _ => self.glyphs.get(&c).map_or_else(
                    || ui.painter().layout_no_wrap(c.to_string(), fallback(BIGGEST), Color32::WHITE).size().x / BIGGEST,
                    |g| g.advance,
                ),
            } + if style.bold == Some(true) { 1.0 } else { 0.0 };
            letters.push((c, style, advance));
        }
        let width = ui.available_width();
        let long = |line: &[(char, _, f32)]| line.iter().map(|&(_, _, advance)| advance).sum::<f32>();
        let widest = letters.split(|&(c, _, _)| c == '\n').take(2).map(long).fold(0.0, f32::max);
        let scale = scale(widest, width, ui.ctx().pixels_per_point());

        let (rect, response) = ui.allocate_exact_size(vec2(width, 20.0 * scale), egui::Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), &description.content));
        if !ui.is_rect_visible(rect) {
            return;
        }
        let painter = ui.painter_at(rect.expand2(vec2(0.0, 4.0)));
        let mut lines = [Vec::new(), Vec::new()];
        let mut line = 0;
        let mut x = 0.0;
        for (c, style, advance) in letters {
            if c == '\n' || (x + advance) * scale > width {
                if line == 1 {
                    break;
                }
                line = 1;
                x = 0.0;
                if c == '\n' || c == ' ' {
                    continue;
                }
                if let Some(space) = lines[0].iter().rposition(|&(_, ch, _, _)| ch == ' ') {
                    let tail = lines[0].split_off(space + 1);
                    for (_, ch, st, step) in tail {
                        lines[1].push((x, ch, st, step));
                        x += step;
                    }
                }
            }
            lines[line].push((x, c, style, advance));
            x += advance;
        }
        for shadow in [true, false] {
            for (row, chars) in lines.iter().enumerate() {
                for &(x, c, style, advance) in chars {
                    let [_, r, g, b] = style.colour.unwrap_or(0xaaaaaa).to_be_bytes();
                    let color = if shadow { Color32::from_rgb(r / 4, g / 4, b / 4) } else { Color32::from_rgb(r, g, b) };
                    let origin =
                        rect.min + vec2(x, 1.0 + row as f32 * 9.0) * scale + egui::Vec2::splat(if shadow { scale } else { 0.0 });
                    for copy in 0..=usize::from(style.bold == Some(true)) {
                        let pos = origin + vec2(copy as f32 * scale, 0.0);
                        if let Some(g) = self.glyphs.get(&c) {
                            let dst = Rect::from_min_size(pos + vec2(0.0, g.top * scale), g.size * scale);
                            let mut mesh = egui::Mesh::with_texture(self.pages[g.page].id());
                            mesh.add_rect_with_uv(dst, g.uv, color);
                            if style.italic == Some(true) {
                                for v in &mut mesh.vertices {
                                    v.pos.x += (pos.y + 4.0 * scale - v.pos.y) * 0.25;
                                }
                            }
                            painter.add(mesh);
                        } else if c != ' ' {
                            painter.text(pos - vec2(0.0, 1.5 * scale), egui::Align2::LEFT_TOP, c, fallback(scale), color);
                        }
                    }
                    for (enabled, y) in [(style.underlined, 8.0), (style.strikethrough, 4.0)] {
                        if enabled == Some(true) {
                            painter.rect_filled(
                                Rect::from_min_size(origin + vec2(0.0, y * scale), vec2(advance * scale, scale)),
                                0.0,
                                color,
                            );
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_place_gets_smaller_letters_and_not_a_cut_message() {
        assert_eq!(scale(258.0, 700.0, 1.0), 2.0, "never bigger than in the game's list");
        assert_eq!(scale(0.0, 300.0, 1.0), 2.0);
        assert_eq!(scale(258.0, 400.0, 1.0), 1.0);
        assert_eq!(scale(258.0, 400.0, 2.0), 1.5, "whole pixels of a screen with two per point");
        assert_eq!(scale(258.0, 100.0, 1.0), 1.0, "past that it wraps");
        for (width, pixels) in [(300.0, 1.0), (420.0, 1.25), (500.0, 1.5)] {
            assert!(scale(258.0, width, pixels) * 258.0 <= width);
        }
    }
}
