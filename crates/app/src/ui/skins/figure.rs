//! A player wearing a skin and a cape, drawn as the boxes the game makes it of.
//!
//! The drawing has no perspective, so each face is a flat piece of the skin
//! and egui's own meshes are enough: no 3D pipeline.

use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, epaint::Vertex, pos2};

/// Right, up and towards the viewer, in pixels of the skin, for a player
/// facing the viewer. The feet are at zero.
type Point = [f32; 3];

/// From a little above.
const PITCH: f32 = 0.17;
/// The player and the room its corners take when it turns.
const HEIGHT: f32 = 36.0;
const WIDTH: f32 = 19.0;

/// A box of the body: where it is, its size, where its picture starts in the
/// skin, and where the picture of the layer over it starts.
struct Part {
    at: Point,
    size: Point,
    skin: [f32; 2],
    over: [f32; 2],
    /// How much bigger the layer over it is, to each side.
    grow: f32,
}

fn parts(slim: bool) -> [Part; 6] {
    let arm = if slim { 3.0 } else { 4.0 };
    let part = |at, size, skin, over, grow| Part { at, size, skin, over, grow };
    [
        part([-4.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0.0, 16.0], [0.0, 32.0], 0.25),
        part([0.0, 0.0, -2.0], [4.0, 12.0, 4.0], [16.0, 48.0], [0.0, 48.0], 0.25),
        part([-4.0, 12.0, -2.0], [8.0, 12.0, 4.0], [16.0, 16.0], [16.0, 32.0], 0.25),
        part([-4.0 - arm, 12.0, -2.0], [arm, 12.0, 4.0], [40.0, 16.0], [40.0, 32.0], 0.25),
        part([4.0, 12.0, -2.0], [arm, 12.0, 4.0], [32.0, 48.0], [48.0, 48.0], 0.25),
        part([-4.0, 24.0, -4.0], [8.0, 8.0, 8.0], [0.0, 0.0], [32.0, 0.0], 0.5),
    ]
}

/// A face: its corners from the top left, clockwise as seen from outside,
/// its piece of the picture and how lit it is.
struct Face {
    corners: [Point; 4],
    picture: Rect,
    light: u8,
}

/// The faces of a box that can be seen from above, with the pictures laid out
/// as the game lays them from `start`.
fn faces(at: Point, size: Point, grow: f32, start: [f32; 2]) -> [Face; 5] {
    let ([w, h, d], [u, v]) = (size, start);
    let [x0, y0, z0] = at.map(|side| side - grow);
    let [x1, y1, z1] = [at[0] + w + grow, at[1] + h + grow, at[2] + d + grow];
    let picture = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(u + x, v + y), egui::vec2(w, h));
    let face = |corners, picture, light| Face { corners, picture, light };
    [
        face([[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]], picture(d, d, w, h), 240),
        face([[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]], picture(2.0 * d + w, d, w, h), 240),
        face([[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]], picture(0.0, d, d, h), 195),
        face([[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]], picture(d + w, d, d, h), 195),
        face([[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], picture(d, 0.0, w, d), 255),
    ]
}

/// The cape hangs from the shoulders, turned to the back.
fn cape() -> [Face; 5] {
    // Turned around, its front is what is seen from behind.
    let mut faces = faces([-5.0, 8.0, -1.0], [10.0, 16.0, 1.0], 0.0, [0.0, 0.0]);
    for corner in faces.iter_mut().flat_map(|face| &mut face.corners) {
        // Further from the back the lower it gets.
        let hang = (24.0 - corner[1]) * 0.16;
        *corner = [-corner[0], corner[1], -corner[2] - 3.2 - hang];
    }
    faces
}

struct Camera {
    turn: (f32, f32),
    tilt: (f32, f32),
    center: Pos2,
    scale: f32,
}

impl Camera {
    fn new(rect: Rect, yaw: f32) -> Camera {
        Camera { turn: yaw.sin_cos(), tilt: PITCH.sin_cos(), center: rect.center(), scale: (rect.height() / HEIGHT).min(rect.width() / WIDTH) }
    }

    /// Where the point is drawn, and how near it is.
    fn see(&self, [x, y, z]: Point) -> (Pos2, f32) {
        let ((sin, cos), (tilt_sin, tilt_cos)) = (self.turn, self.tilt);
        let (across, near, up) = (x * cos + z * sin, z * cos - x * sin, y - 16.0);
        let at = self.center + egui::vec2(across, near * tilt_sin - up * tilt_cos) * self.scale;
        (at, near * tilt_cos + up * tilt_sin)
    }
}

/// Adds the faces turned to the viewer, or, with `away`, the others.
fn add(mesh: &mut egui::Mesh, camera: &Camera, faces: &[Face], size: egui::Vec2, away: bool) {
    for face in faces {
        let corners = face.corners.map(|corner| camera.see(corner).0);
        let (top, side) = (corners[1] - corners[0], corners[2] - corners[1]);
        if (top.x * side.y - top.y * side.x > 0.0) == away {
            continue;
        }
        let first = mesh.vertices.len() as u32;
        // Short of the edges, so no neighbouring pixel of the skin shows.
        let picture = face.picture.shrink(0.02);
        for (pos, at) in corners.into_iter().zip([picture.left_top(), picture.right_top(), picture.right_bottom(), picture.left_bottom()]) {
            mesh.vertices.push(Vertex { pos, uv: pos2(at.x / size.x, at.y / size.y), color: Color32::from_gray(face.light) });
        }
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first, first + 2, first + 3);
    }
}

pub fn paint(ui: &egui::Ui, rect: Rect, skin: &TextureHandle, slim: bool, cape_texture: Option<&TextureHandle>, yaw: f32) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let camera = Camera::new(rect, yaw);
    // Each box whole, the furthest first: none goes through another.
    let mut drawn: Vec<(f32, egui::Mesh)> = parts(slim)
        .into_iter()
        .map(|part| {
            let mut mesh = egui::Mesh::with_texture(skin.id());
            let (under, over) = (faces(part.at, part.size, 0.0, part.skin), faces(part.at, part.size, part.grow, part.over));
            let size = egui::Vec2::splat(64.0);
            add(&mut mesh, &camera, &over, size, true);
            add(&mut mesh, &camera, &under, size, false);
            add(&mut mesh, &camera, &over, size, false);
            let center = std::array::from_fn(|axis| part.at[axis] + part.size[axis] / 2.0);
            (camera.see(center).1, mesh)
        })
        .collect();
    if let Some(texture) = cape_texture {
        let mut mesh = egui::Mesh::with_texture(texture.id());
        add(&mut mesh, &camera, &cape(), egui::vec2(64.0, 32.0), false);
        drawn.push((camera.see([0.0, 16.0, -4.0]).1, mesh));
    }
    drawn.sort_by(|a, b| a.0.total_cmp(&b.0));
    let painter = ui.painter();
    for (_, mesh) in drawn {
        painter.add(mesh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(faces: &[Face], yaw: f32) -> usize {
        let camera = Camera::new(Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 200.0)), yaw);
        let mut mesh = egui::Mesh::default();
        add(&mut mesh, &camera, faces, egui::Vec2::splat(64.0), false);
        mesh.vertices.len() / 4
    }

    #[test]
    fn each_side_is_seen_from_its_own_side() {
        let head = &parts(false)[5];
        let faces = faces(head.at, head.size, 0.0, head.skin);
        let one = |index: usize, yaw: f32| seen(&faces[index..=index], yaw) == 1;
        let behind = std::f32::consts::PI;
        assert!(one(0, 0.0) && !one(1, 0.0), "the face, from the front");
        assert!(one(1, behind) && !one(0, behind), "the back of the head, from behind");
        assert!(one(4, 0.0) && one(4, behind), "the top, always");
        assert_eq!(seen(&faces, 0.45), 3);
        let outside = &cape()[..1];
        assert_eq!((seen(outside, 0.0), seen(outside, behind)), (0, 1), "the picture of the cape is on its back");
    }

    #[test]
    fn it_fits_where_it_is_drawn_however_it_turns() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), egui::vec2(120.0, 220.0));
        for step in 0..24 {
            let camera = Camera::new(rect, step as f32 * std::f32::consts::TAU / 24.0);
            for corner in parts(false).iter().flat_map(|part| faces(part.at, part.size, part.grow, part.skin)).flat_map(|face| face.corners) {
                let at = camera.see(corner).0;
                assert!(rect.expand(1.0).contains(at), "{step}: {at:?}");
            }
        }
    }
}
