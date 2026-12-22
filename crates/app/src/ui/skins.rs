//! The skins and capes of the selected account: what it wears, turning
//! around, and what it can wear instead. Nothing changes on Mojang's side
//! until the player says so.

mod figure;

use std::{collections::HashMap, path::PathBuf};

use eframe::egui::{self, Align2, Color32, Layout, Sense, Stroke};
use launcher::{
    accounts::AccountKind,
    backend::{Command, Event},
    wardrobe::{self, Change, Wardrobe},
};
use uuid::Uuid;

use super::{App, Picked, heading, mods::bin, segmented_where};
use crate::theme;

const TILE: egui::Vec2 = egui::vec2(92.0, 138.0);
const PREVIEW: f32 = 236.0;
/// Seen from the front and from the back, a little to the side.
const FRONT: f32 = 0.45;
const BACK: f32 = std::f32::consts::PI + 0.45;

struct Card {
    id: String,
    slim: bool,
    texture: egui::TextureHandle,
}

/// What this screen keeps between frames.
#[derive(Default)]
pub(super) struct Closet {
    /// The account the wardrobe is of, or was asked for.
    account: Option<Uuid>,
    /// Something was asked and the answer did not come yet.
    busy: bool,
    wardrobe: Option<Wardrobe>,
    skins: Vec<Card>,
    capes: HashMap<String, egui::TextureHandle>,
    /// What the player picked and did not save yet.
    skin: Option<(String, bool)>,
    cape: Option<Option<String>>,
    /// The next skin to show up is one the player just added: it is picked.
    adding: bool,
    /// How far the figure was turned from [`FRONT`].
    turned: f32,
}

impl Closet {
    pub fn apply(&mut self, ctx: &egui::Context, event: &Event) {
        let load = |name: String, size: [usize; 2], pixels: &[u8]| {
            ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied(size, pixels), egui::TextureOptions::NEAREST)
        };
        match event {
            Event::Skins(skins) => {
                let mut before: HashMap<String, egui::TextureHandle> = self.skins.drain(..).map(|card| (card.id, card.texture)).collect();
                for skin in skins {
                    let known = before.remove(&skin.id);
                    if known.is_none() && std::mem::take(&mut self.adding) {
                        self.pick_skin(&skin.id, skin.slim);
                    }
                    let texture = known.unwrap_or_else(|| load(format!("skin-{}", skin.id), [wardrobe::SIDE; 2], &skin.pixels));
                    self.skins.push(Card { id: skin.id.clone(), slim: skin.slim, texture });
                }
                self.adding = false;
            },
            Event::Wardrobe { account, found } if self.account == Some(*account) => {
                self.busy = false;
                let Some(found) = found else { return };
                self.capes = found
                    .capes
                    .iter()
                    .filter_map(|cape| Some((cape.id.clone(), load(format!("cape-{}", cape.id), wardrobe::CAPE, cape.pixels.as_ref()?))))
                    .collect();
                self.wardrobe = Some(found.clone());
                (self.skin, self.cape) = (None, None);
            },
            _ => {},
        }
    }

    fn pick_skin(&mut self, id: &str, slim: bool) {
        self.skin = Some((id.to_string(), slim));
        self.turned = 0.0;
    }

    fn worn_skin(&self) -> Option<&(String, bool)> {
        self.wardrobe.as_ref()?.skin.as_ref()
    }

    fn worn_cape(&self) -> Option<&String> {
        self.wardrobe.as_ref()?.cape.as_ref()
    }

    /// What the picks change of what is worn. `None`: nothing.
    fn change(&self) -> Option<Change> {
        self.wardrobe.as_ref()?;
        let skin = self.skin.clone().filter(|skin| Some(skin) != self.worn_skin());
        let cape = self.cape.clone().filter(|cape| cape.as_ref() != self.worn_cape());
        (skin.is_some() || cape.is_some()).then_some(Change { skin, cape })
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    for command in screen(app, ui) {
        app.backend.send(command);
    }
}

/// Draws the screen. What it asks for comes back instead of being sent, so
/// tests see it with nothing changed on anyone's account.
fn screen(app: &mut App, ui: &mut egui::Ui) -> Vec<Command> {
    let mut asked = Vec::new();
    let account = app.model.selected_account().cloned();
    let Some(account) = account.filter(|account| account.kind == AccountKind::Microsoft) else {
        heading(ui, "Skins", "A skin e as capas da sua conta do Minecraft.", |_| {});
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::bold("Entre com a conta Microsoft para ver e trocar a skin", 15.0));
            ui.label(theme::muted("Conta offline não tem skin nem capa próprias.", 13.5));
            if app.microsoft_login {
                ui.add_space(8.0);
                if ui.add(theme::primary_button("Entrar com Microsoft")).clicked() {
                    asked.push(Command::Login);
                }
            }
        });
        return asked;
    };

    if app.closet.account != Some(account.uuid) {
        let skins = std::mem::take(&mut app.closet.skins);
        app.closet = Closet { account: Some(account.uuid), busy: true, skins, ..Closet::default() };
        asked.push(Command::LoadWardrobe(account.uuid));
    }

    let mut add = false;
    let closet = &mut app.closet;
    heading(ui, "Skins", &format!("A skin e as capas de {}.", account.name), |ui| {
        add = ui.button("Adicionar skin").on_hover_text("Um PNG de 64 × 64. Dá para arrastar para cá também.").clicked();
    });

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(PREVIEW, ui.available_height()), Layout::top_down(egui::Align::Center), |ui| {
            preview(closet, ui, account.uuid, &mut asked);
        });
        ui.vertical(|ui| {
            egui::ScrollArea::vertical().id_salt("skins").auto_shrink(false).show(ui, |ui| {
                skins(closet, ui, &mut asked);
                ui.add_space(12.0);
                capes(closet, ui);
                ui.add_space(14.0);
            });
        });
    });

    let dropped: Vec<PathBuf> = ui.input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_owned()).collect());
    if !dropped.is_empty() && !ui.ctx().memory(|memory| memory.top_modal_layer().is_some()) {
        app.closet.adding = true;
        asked.push(Command::AddSkins(dropped));
    }
    if add {
        app.closet.adding = true;
        app.pick("Adicionar skin", &["png"], |paths| Picked::Send(Command::AddSkins(paths)));
    }
    asked
}

/// The figure with what is picked on, and the buttons that make it so.
fn preview(closet: &mut Closet, ui: &mut egui::Ui, account: Uuid, asked: &mut Vec<Command>) {
    let skin = closet.skin.as_ref().or(closet.worn_skin()).cloned();
    let cape = closet.cape.clone().unwrap_or_else(|| closet.worn_cape().cloned());
    theme::card().inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let height = (ui.available_height() - 130.0).clamp(150.0, 330.0);
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::drag());
        closet.turned += response.drag_delta().x * 0.012;
        let card = skin.as_ref().and_then(|(id, _)| closet.skins.iter().find(|card| &card.id == id));
        match (card, &skin) {
            (Some(card), Some((_, slim))) => {
                let cape = cape.as_ref().and_then(|cape| closet.capes.get(cape));
                figure::paint(ui, rect, &card.texture, *slim, cape, FRONT + closet.turned);
                response.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("Arraste para girar");
            },
            _ if closet.busy => {
                ui.put(rect, egui::Spinner::new());
            },
            _ => {
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Sem skin para mostrar", egui::FontId::proportional(13.5), theme::MUTED);
            },
        }

        let mut slim = skin.as_ref().is_some_and(|(_, slim)| *slim);
        let was = slim;
        ui.spacing_mut().button_padding.x = 10.0;
        let some = skin.is_some();
        ui.vertical_centered(|ui| segmented_where(ui, &mut slim, &[(false, "Braço largo"), (true, "Braço fino")], |_| some));
        if let Some((id, _)) = skin.filter(|_| slim != was) {
            closet.skin = Some((id, slim));
        }

        ui.add_space(4.0);
        if closet.wardrobe.is_none() && !closet.busy {
            if ui.add(theme::primary_button("Tentar de novo")).clicked() {
                closet.busy = true;
                asked.push(Command::LoadWardrobe(account));
            }
            return;
        }
        let change = closet.change();
        let label = if closet.busy && closet.wardrobe.is_some() { "Salvando…" } else { "Usar" };
        let width = ui.available_width();
        if ui.add_enabled(change.is_some() && !closet.busy, theme::primary_button(label).min_size(egui::vec2(width, 34.0))).clicked()
            && let Some(change) = change
        {
            closet.busy = true;
            asked.push(Command::Wear { account, change });
        }
    });
}

fn title(ui: &mut egui::Ui, title: &str, detail: &str) {
    ui.horizontal(|ui| {
        ui.label(theme::bold(title, 18.0));
        ui.label(theme::muted(detail, 13.0));
    });
    ui.add_space(2.0);
}

/// One thing that can be worn. True when it was clicked.
fn tile(ui: &mut egui::Ui, name: &str, caption: &str, picked: bool, paint: impl FnOnce(&egui::Ui, egui::Rect)) -> (egui::Response, bool) {
    let (rect, response) = ui.allocate_exact_size(TILE, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, name));
    let fill = if response.hovered() { theme::SURFACE_2 } else { theme::SURFACE };
    let edge = if picked { Stroke::new(2.0, theme::PRIMARY) } else { Stroke::new(1.0, theme::HAIRLINE) };
    ui.painter().rect(rect, 14.0, fill, edge, egui::StrokeKind::Inside);
    let picture = egui::Rect::from_min_max(rect.min + egui::vec2(8.0, 10.0), rect.max - egui::vec2(8.0, 26.0));
    paint(ui, picture);
    let text = ui.painter().layout(caption.to_string(), egui::FontId::proportional(12.0), theme::MUTED, f32::INFINITY);
    let at = egui::pos2(rect.center().x - text.size().x.min(TILE.x - 12.0) / 2.0, rect.bottom() - 21.0);
    ui.painter().with_clip_rect(rect.shrink(6.0)).galley(at, text, theme::MUTED);
    let clicked = response.clicked();
    (response.on_hover_cursor(egui::CursorIcon::PointingHand), clicked)
}

fn skins(closet: &mut Closet, ui: &mut egui::Ui, asked: &mut Vec<Command>) {
    title(ui, "Minhas skins", "As que você já usou e as que adicionou.");
    if closet.skins.is_empty() {
        ui.label(theme::muted(if closet.busy { "Procurando…" } else { "Nenhuma skin ainda." }, 13.5));
        return;
    }
    let shown = closet.skin.as_ref().or(closet.worn_skin()).map(|(id, _)| id.clone());
    let worn = closet.worn_skin().cloned();
    let (mut picked, mut removed) = (None, None);
    ui.horizontal_wrapped(|ui| {
        for (index, card) in closet.skins.iter().enumerate() {
            let is_worn = worn.as_ref().is_some_and(|(id, _)| *id == card.id);
            let name = format!("Skin {}", index + 1);
            let paint = |ui: &egui::Ui, rect| figure::paint(ui, rect, &card.texture, card.slim, None, FRONT);
            let (response, clicked) = tile(ui, &name, if is_worn { "em uso" } else { "" }, shown.as_ref() == Some(&card.id), paint);
            if clicked {
                picked = Some((card.id.clone(), card.slim));
            }
            if !is_worn && response.contains_pointer() {
                let corner = egui::Rect::from_min_size(response.rect.right_top() + egui::vec2(-36.0, 4.0), egui::Vec2::splat(32.0));
                let mut over = ui.new_child(egui::UiBuilder::new().id_salt(&card.id).max_rect(corner));
                if bin(&mut over, true, &format!("Excluir {name}")) {
                    removed = Some(card.id.clone());
                }
            }
        }
    });
    if let Some(id) = removed {
        if closet.skin.as_ref().is_some_and(|(picked, _)| *picked == id) {
            closet.skin = None;
        }
        asked.push(Command::RemoveSkin(id));
    } else if let Some((id, slim)) = picked {
        closet.pick_skin(&id, slim);
    }
}

fn capes(closet: &mut Closet, ui: &mut egui::Ui) {
    let Some(wardrobe) = &closet.wardrobe else { return };
    title(ui, "Capas", if wardrobe.capes.is_empty() { "Sua conta ainda não tem nenhuma capa." } else { "As que a sua conta tem." });
    if wardrobe.capes.is_empty() {
        return;
    }
    let shown = closet.cape.clone().unwrap_or_else(|| wardrobe.cape.clone());
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        let none = |ui: &egui::Ui, rect: egui::Rect| {
            let (center, stroke) = (rect.center(), Stroke::new(2.0, theme::MUTED));
            ui.painter().circle_stroke(center, 14.0, stroke);
            ui.painter().line_segment([center + egui::vec2(-9.9, 9.9), center + egui::vec2(9.9, -9.9)], stroke);
        };
        if tile(ui, "Sem capa", "Sem capa", shown.is_none(), none).1 {
            picked = Some(None);
        }
        for cape in &wardrobe.capes {
            let paint = |ui: &egui::Ui, rect: egui::Rect| {
                if let Some(texture) = closet.capes.get(&cape.id) {
                    // The outer face: 10 by 16 of the file's pixels.
                    let size = egui::vec2(10.0, 16.0) * (rect.height() / 16.0).min(rect.width() / 10.0);
                    let uv = egui::Rect::from_min_max(egui::pos2(1.0 / 64.0, 1.0 / 32.0), egui::pos2(11.0 / 64.0, 17.0 / 32.0));
                    ui.painter().image(texture.id(), egui::Rect::from_center_size(rect.center(), size), uv, Color32::WHITE);
                }
            };
            let (response, clicked) = tile(ui, &cape.name, &cape.name, shown.as_ref() == Some(&cape.id), paint);
            response.on_hover_text(&cape.name);
            if clicked {
                picked = Some(Some(cape.id.clone()));
            }
        }
    });
    if let Some(cape) = picked {
        // It is seen from behind.
        closet.turned = if cape.is_some() { BACK - FRONT } else { 0.0 };
        closet.cape = Some(cape);
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use eframe::egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::Queryable};
    use launcher::wardrobe::{Cape, Skin};

    use super::*;
    use crate::ui::testing::{TestApp, app, button, count, harness, is_enabled, microsoft, offline, text, with_accounts};

    type Sent = Rc<RefCell<Vec<Command>>>;

    fn recording(setup: impl FnOnce(&mut App)) -> (Harness<'static, Option<TestApp>>, Sent) {
        let sent = Sent::default();
        let log = Rc::clone(&sent);
        let mut harness = harness(move |app, ui| log.borrow_mut().extend(screen(app, ui)), setup);
        harness.run_steps(2);
        (harness, sent)
    }

    fn skin(id: &str) -> Skin {
        Skin { id: id.into(), slim: false, pixels: vec![200; 64 * 64 * 4] }
    }

    fn dressed() -> (Harness<'static, Option<TestApp>>, Sent, Uuid) {
        let account = microsoft(1, "Jogador");
        let uuid = account.uuid;
        let (mut harness, sent) = recording(|app| with_accounts(app, &[account]));
        assert!(matches!(sent.borrow().as_slice(), [Command::LoadWardrobe(asked)] if *asked == uuid), "{:?}", sent.borrow());
        sent.borrow_mut().clear();
        let cape = |id: &str, name: &str| Cape { id: id.into(), name: name.into(), pixels: Some(vec![90; 64 * 32 * 4]) };
        let found = Wardrobe { skin: Some(("a".into(), false)), cape: Some("c1".into()), capes: vec![cape("c1", "Migrator"), cape("c2", "Vanilla")] };
        app(&mut harness).on_event(Event::Skins(vec![skin("a"), skin("b")]));
        app(&mut harness).on_event(Event::Wardrobe { account: uuid, found: Some(found) });
        harness.run_steps(2);
        (harness, sent, uuid)
    }

    #[test]
    fn an_offline_account_is_told_to_log_in() {
        let (mut harness, sent) = recording(|app| with_accounts(app, &[offline("Alt_01")]));
        assert!(sent.borrow().is_empty());
        button(&harness, "Entrar com Microsoft").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::Login]));
    }

    #[test]
    fn nothing_is_worn_before_the_player_says_so() {
        let (mut harness, sent, uuid) = dressed();
        text(&harness, "Minhas skins");
        assert!(!is_enabled(&button(&harness, "Usar")), "nothing was picked");
        button(&harness, "Skin 2").click();
        harness.run_steps(2);
        button(&harness, "Sem capa").click();
        harness.run_steps(2);
        button(&harness, "Braço fino").click();
        harness.run_steps(2);
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());

        button(&harness, "Usar").click();
        harness.run_steps(2);
        let change = Change { skin: Some(("b".into(), true)), cape: Some(None) };
        assert!(matches!(sent.borrow().as_slice(), [Command::Wear { account, change: asked }] if *account == uuid && *asked == change), "{:?}", sent.borrow());
        assert!(!is_enabled(&button(&harness, "Salvando…")));

        // Refused, the picks stay to be tried again.
        app(&mut harness).on_event(Event::Wardrobe { account: uuid, found: None });
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Usar")));
    }

    #[test]
    fn picking_what_is_worn_changes_nothing() {
        let (mut harness, _, _) = dressed();
        button(&harness, "Vanilla").click();
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Usar")));
        button(&harness, "Migrator").click();
        button(&harness, "Skin 1").click();
        harness.run_steps(2);
        assert!(!is_enabled(&button(&harness, "Usar")));
    }

    #[test]
    fn a_skin_just_added_is_picked_and_another_account_starts_over() {
        let (mut harness, sent, _) = dressed();
        app(&mut harness).closet.adding = true;
        app(&mut harness).on_event(Event::Skins(vec![skin("nova"), skin("a"), skin("b")]));
        harness.run_steps(2);
        assert_eq!(app(&mut harness).closet.skin, Some(("nova".into(), false)));

        let other = microsoft(2, "Outro");
        with_accounts(app(&mut harness), std::slice::from_ref(&other));
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::LoadWardrobe(asked)] if *asked == other.uuid));
        assert_eq!(app(&mut harness).closet.skin, None);
        app(&mut harness).on_event(Event::Wardrobe { account: other.uuid, found: None });
        harness.run_steps(2);
        assert!(harness.query_by_role_and_label(Role::Button, "Tentar de novo").is_some());
        assert_eq!(count(&harness, "Capas"), 0);
    }
}
