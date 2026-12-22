//! The first part of an opened instance: its worlds and its servers side by
//! side, each one click away from the game.

use chrono::{DateTime, Local};
use eframe::egui::{self, Align, Layout, Margin};
use launcher::{
    backend::Command,
    instances::{Instance, World},
    servers::Edit,
};

use super::{App, instances::{NO_WORLDS, show_log}, picture, play as home, servers::{self, Row}};
use crate::theme;

const PLAY: f32 = 34.0;
const PICTURE: f32 = 44.0;
/// The picture and the height of a card with room for a message beside the picture.
const LARGE: f32 = 64.0;
const TALL: f32 = 72.0;
const TITLE: f32 = 24.0;
const CARD_GAP: f32 = 2.0;
/// The least room a message is put in beside the picture.
const MESSAGE: f32 = 400.0;
const ARROW: egui::Vec2 = egui::vec2(24.0, 21.0);
/// Room for the players and the ping of a server.
pub(super) const STATS: f32 = 66.0;

/// What this part keeps between frames.
#[derive(Default)]
pub(super) struct Quickplay {
    /// The instance whose worlds and servers were asked for. Any other one
    /// on screen has its own asked for first.
    asked: Option<String>,
    query: String,
}

pub(super) fn show(app: &mut App, ui: &mut egui::Ui, instance: &Instance, asked: &mut Vec<Command>) {
    if app.quickplay.asked.as_ref() != Some(&instance.id) {
        app.quickplay = Quickplay { asked: Some(instance.id.clone()), query: String::new() };
        app.servers = Default::default();
        asked.push(Command::LoadWorlds(instance.id.clone()));
        asked.push(app.servers.load(instance));
    }
    let account = match home::play_command(app) {
        Some(Command::Play { account, .. }) => Some(account),
        _ => None,
    };
    let (mut world, mut server) = (None, None);
    ui.columns(2, |columns| {
        world = worlds(app, &mut columns[0], instance, account.is_some());
        server = servers(app, &mut columns[1], instance, account.is_some(), asked);
    });
    let Some(account) = account else { return };
    let instance = instance.id.clone();
    if let Some(folder) = world {
        asked.push(Command::PlayWorld { account, instance, folder });
        show_log(app);
    } else if let Some(address) = server {
        asked.push(Command::Join { account, instance, address });
        show_log(app);
    }
}

fn search(ui: &mut egui::Ui, title: &str, hint: &str, query: &mut String) {
    ui.label(theme::bold(title, 18.0));
    ui.add_space(2.0);
    ui.add_sized([ui.available_width(), 32.0], egui::TextEdit::singleline(query).hint_text(hint));
    ui.add_space(6.0);
}

/// The worlds column. Answers with the folder of the one to play.
fn worlds(app: &mut App, ui: &mut egui::Ui, instance: &Instance, ready: bool) -> Option<String> {
    search(ui, "Mundos", "Buscar mundos", &mut app.quickplay.query);
    // An answer about another instance says nothing about this one.
    let Some(listed) = app.model.worlds.as_ref().filter(|worlds| worlds.instance == instance.id) else {
        ui.spinner();
        return None;
    };
    let query = app.quickplay.query.trim().to_lowercase();
    let mut all = listed.worlds.iter().filter(|world| world.playable).peekable();
    if all.peek().is_none() {
        ui.label(theme::muted(NO_WORLDS, 14.0));
        return None;
    }
    let found: Vec<&World> =
        all.filter(|world| world.name.to_lowercase().contains(&query) || world.folder.to_lowercase().contains(&query)).collect();
    if found.is_empty() {
        ui.label(theme::muted("Nenhum mundo encontrado.", 14.0));
        return None;
    }
    let mut chosen = None;
    egui::ScrollArea::vertical().id_salt("quickplay-mundos").auto_shrink(false).show(ui, |ui| {
        for world in found {
            ui.push_id(&world.folder, |ui| {
                card(ui, |ui| {
                    let icon = app.world_icons.get(&world.folder);
                    // As tall as the servers at its side.
                    let (side, height) = if beside(ui) < MESSAGE { (PICTURE, PICTURE) } else { (LARGE, TALL) };
                    if sized_row(ui, side, height, ready, icon, &world.name, &detail(world), 0.0, |_| {}) {
                        chosen = Some(world.folder.clone());
                    }
                });
            });
        }
    });
    chosen
}

/// The folder of a world and when it was last played.
fn detail(world: &World) -> String {
    match world.modified {
        Some(when) => format!("{} ({})", world.folder, DateTime::<Local>::from(when).format("%d/%m/%Y %H:%M")),
        None => world.folder.clone(),
    }
}

/// The servers column. Answers with the address of the one to join.
fn servers(app: &mut App, ui: &mut egui::Ui, instance: &Instance, ready: bool, asked: &mut Vec<Command>) -> Option<String> {
    let writable = servers::writable(app, instance);
    let list = &mut app.servers;
    search(ui, "Servidores", "Buscar servidores", &mut list.query);
    // While a change is being saved, the list stays on screen as it will be.
    if list.loading && list.rows.is_empty() {
        ui.spinner();
        return None;
    }
    if list.failed {
        ui.colored_label(theme::BAD, "Não foi possível ler a lista de servidores desta instância.");
        return None;
    }
    if list.rows.is_empty() {
        ui.label(theme::muted("Nenhum servidor salvo nesta instância.", 14.0));
        return None;
    }
    let query = list.query.trim().to_lowercase();
    let found: Vec<(usize, &Row)> = list.rows.iter().enumerate().filter(|(_, row)| row.matches(&query)).collect();
    if found.is_empty() {
        ui.label(theme::muted("Nenhum servidor encontrado.", 14.0));
        return None;
    }
    // The order is of the whole list: with a search there is no telling where a card would go.
    let movable = writable && query.is_empty() && list.rows.len() > 1;
    let cancelled = !movable || ui.input(|input| input.key_pressed(egui::Key::Escape));
    let mut held = list.held.take().filter(|_| !cancelled);
    let mut heights = std::mem::take(&mut list.heights);
    heights.resize(list.rows.len(), 0.0);
    let font = list.font(ui.ctx(), &app.dirs, instance);
    let (mut chosen, mut change) = (None, None);
    egui::ScrollArea::vertical().id_salt("quickplay-servidores").auto_shrink(false).show(ui, |ui| {
        let handle = |index: usize| egui::Id::unique(("quickplay-server", index));
        let slide = |index: usize| handle(index).with("slide");
        let gap = 2.0 * ui.spacing().item_spacing.y + CARD_GAP;
        // While one is held the others keep out of its way, each at its own place.
        let places = held.as_mut().map(|held| {
            let size = egui::vec2(ui.available_width(), heights.iter().map(|height| height + gap).sum());
            let mut corner = ui.allocate_exact_size(size, egui::Sense::hover()).0.min;
            let mut places = Vec::new();
            for height in &heights {
                places.push(egui::Rect::from_min_size(corner, egui::vec2(size.x, *height)));
                corner.y += height + gap;
            }
            let offset = held.follow(&places, ui.input(|input| input.pointer.interact_pos()));
            for (index, place) in places.iter_mut().enumerate() {
                let offset = if index == held.from {
                    offset
                } else {
                    ui.ctx().animate_value_with_time(slide(index), held.shift(index, heights[held.from] + gap), 0.12)
                };
                *place = place.translate(egui::vec2(0.0, offset));
            }
            ui.scroll_to_rect(places[held.from], None);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            places
        });
        let from = held.as_ref().map(|held| held.from);
        // The held one is drawn last, over the others.
        let (above, below): (Vec<_>, Vec<_>) = found.into_iter().partition(|(index, _)| Some(*index) == from);
        for (index, server) in below.into_iter().chain(above) {
            let mut draw = |ui: &mut egui::Ui| {
                let mut frame = card_frame();
                if Some(index) == from {
                    frame = frame.fill(theme::SURFACE_2).stroke(egui::Stroke::new(1.0, theme::PRIMARY));
                }
                if movable {
                    ui.style_mut().interaction.selectable_labels = false;
                    // The card is under its buttons, which are still clicked.
                    let card = ui.response();
                    if card.drag_stopped() {
                        if let Some(Held { from, to, .. }) = held.take().filter(|held| held.to != held.from) {
                            change = Some(Edit::Move { from, to });
                        }
                    } else if held.is_none() && card.dragged() {
                        // A press alone may still be a click on a button.
                        let pressed = ui.input(|input| input.pointer.press_origin().filter(|_| input.pointer.is_decidedly_dragging()));
                        let top = card.rect.top();
                        held = pressed.map(|at| Held { from: index, to: index, grip: at.y - top, top });
                    } else if from.is_none() && card.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    }
                }
                let shown = frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let last = index + 1 == list.rows.len();
                    let clicked = server_card(ui, ready, server, font, |ui| {
                        if let Some(to) = arrows(ui, index, last, movable) {
                            change = Some(Edit::Move { from: index, to });
                        }
                    });
                    if clicked {
                        chosen = Some(server.address.clone());
                    }
                });
                heights[index] = shown.response.rect.height();
            };
            // The same id wherever the card is drawn.
            let sense = if movable { egui::Sense::DRAG } else { egui::Sense::hover() };
            let builder = egui::UiBuilder::new().scope_id(handle(index)).sense(sense);
            match &places {
                Some(places) => draw(&mut ui.new_child(builder.max_rect(places[index]))),
                None => {
                    // The next time one is held, the others start from their places.
                    ui.ctx().animate_value_with_time(slide(index), 0.0, 0.0);
                    ui.scope_builder(builder, draw);
                    ui.add_space(gap - ui.spacing().item_spacing.y);
                },
            }
        }
    });
    list.held = held;
    list.heights = heights;
    if let Some(edit) = change {
        asked.push(list.edit(instance, edit));
    }
    chosen
}

/// A server being dragged to another place of the list.
pub(super) struct Held {
    from: usize,
    /// Where it stays if it is let go now.
    to: usize,
    /// How far below the top of the card it was taken.
    grip: f32,
    /// The top of the card, as the pointer has it.
    top: f32,
}

impl Held {
    /// Goes with the pointer, without leaving the list. `places` is where
    /// each card is when none is held; answers with how far from its own
    /// this one is.
    fn follow(&mut self, places: &[egui::Rect], pointer: Option<egui::Pos2>) -> f32 {
        if let Some(pointer) = pointer {
            self.top = pointer.y - self.grip;
        }
        let own = places[self.from];
        let lowest = places[places.len() - 1].bottom() - own.height();
        let top = self.top.clamp(places[0].top(), lowest.max(places[0].top()));
        // It takes the place of a card once it is past its middle.
        let passed_up = places[..self.from].iter().filter(|place| top < place.center().y).count();
        let passed_down = places[self.from + 1..].iter().filter(|place| top + own.height() > place.center().y).count();
        self.to = self.from - passed_up + passed_down;
        top - own.top()
    }

    /// How far another card goes to leave `room` for this one.
    fn shift(&self, index: usize, room: f32) -> f32 {
        if (self.from + 1..=self.to).contains(&index) {
            -room
        } else if (self.to..self.from).contains(&index) {
            room
        } else {
            0.0
        }
    }
}

fn card_frame() -> egui::Frame {
    theme::card().inner_margin(Margin::same(10))
}

pub(super) fn card(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        contents(ui);
    });
    ui.add_space(CARD_GAP);
}

/// The room beside the picture of a server's card, up to the arrows.
fn beside(ui: &egui::Ui) -> f32 {
    ui.available_width() - PLAY - LARGE - ARROW.x - 3.0 * ui.spacing().item_spacing.x
}

/// A server: play, picture, name and address over its message, and what
/// `order` draws at the far end. True when play was clicked.
fn server_card(ui: &mut egui::Ui, ready: bool, server: &Row, font: &servers::Font, order: impl FnOnce(&mut egui::Ui)) -> bool {
    let gap = ui.spacing().item_spacing.x;
    let width = beside(ui);
    if width < MESSAGE {
        // No room beside the picture: the message gets the whole card.
        let clicked = row(ui, ready, server.icon.as_ref(), &server.name, &server.address, STATS + ARROW.x + gap, |ui| {
            order(ui);
            stats(ui, server);
        });
        if let Some(status) = &server.status {
            font.show(ui, &status.description);
        }
        return clicked;
    }
    let mut clicked = false;
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), TALL), Layout::left_to_right(Align::Center), |ui| {
        clicked = play(ui, ready, &server.name);
        picture(ui, LARGE, server.icon.as_ref(), &server.name);
        ui.allocate_ui_with_layout(egui::vec2(width, TALL), Layout::top_down(Align::Min), |ui| {
            ui.set_width(width);
            if server.status.is_none() {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(14.0);
            }
            title(ui, server);
            if let Some(status) = &server.status {
                font.show(ui, &status.description);
            } else if server.checking {
                ui.label(theme::muted("Consultando…", 13.0));
            } else {
                ui.label(theme::text("Sem resposta", 13.0).color(theme::BAD));
            }
        });
        order(ui);
    });
    clicked
}

/// The name and the address on one line, with the players and the ping at its end.
fn title(ui: &mut egui::Ui, server: &Row) {
    let line = egui::vec2(ui.available_width(), TITLE);
    ui.allocate_ui_with_layout(line, Layout::right_to_left(Align::Center), |ui| {
        if let Some(status) = &server.status {
            let said = format!("{}/{}  ·  {} ms", status.online, status.max, status.latency_ms);
            ui.label(theme::text(said, 13.0).color(servers::ping_color(status.latency_ms))).on_hover_text(&status.version);
        }
        ui.allocate_ui_with_layout(ui.available_size(), Layout::left_to_right(Align::Center), |ui| {
            let name = ui.painter().layout_no_wrap(server.name.clone(), theme::bold_font(15.0), theme::INK).size().x;
            let room = egui::vec2(name.min(ui.available_width() * 0.56), line.y);
            ui.allocate_ui_with_layout(room, Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(theme::bold(&server.name, 15.0)).truncate());
            });
            ui.add(egui::Label::new(theme::muted(&server.address, 15.0)).truncate());
        });
    });
}

/// Play, picture, name over a detail, and what `right` draws, from the far
/// end, in the `room` kept for it. True when play was clicked.
pub(super) fn row(
    ui: &mut egui::Ui,
    ready: bool,
    icon: Option<&egui::TextureHandle>,
    name: &str,
    detail: &str,
    room: f32,
    right: impl FnOnce(&mut egui::Ui),
) -> bool {
    sized_row(ui, PICTURE, PICTURE, ready, icon, name, detail, room, right)
}

/// [`row`] with a picture of `side` on a line of that `height`.
#[allow(clippy::too_many_arguments)]
fn sized_row(
    ui: &mut egui::Ui,
    side: f32,
    height: f32,
    ready: bool,
    icon: Option<&egui::TextureHandle>,
    name: &str,
    detail: &str,
    room: f32,
    right: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut clicked = false;
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), height), Layout::left_to_right(Align::Center), |ui| {
        clicked = play(ui, ready, name);
        picture(ui, side, icon, name);
        let gap = if room > 0.0 { ui.spacing().item_spacing.x } else { 0.0 };
        let width = (ui.available_width() - room - gap).max(0.0);
        ui.allocate_ui_with_layout(egui::vec2(width, height), Layout::top_down(Align::Min), |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add_space((height - 38.0) / 2.0);
            ui.add(egui::Label::new(theme::bold(name, 15.0)).truncate());
            ui.add(egui::Label::new(theme::muted(detail, 13.0)).truncate());
        });
        if room > 0.0 {
            ui.with_layout(Layout::right_to_left(Align::Center), right);
        }
    });
    clicked
}

fn play(ui: &mut egui::Ui, ready: bool, name: &str) -> bool {
    ui.add_enabled(ready, |ui: &mut egui::Ui| play_button(ui, name))
        .on_disabled_hover_text("Confira a conta e os jogos abertos no Início.")
        .clicked()
}

/// The green round button with the triangle.
pub(super) fn play_button(ui: &mut egui::Ui, name: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(PLAY), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), format!("Jogar em {name}")));
    let fill = if response.hovered() || response.has_focus() { theme::GOOD } else { theme::faded(theme::GOOD, 0xd8) };
    let painter = ui.painter();
    painter.circle_filled(rect.center(), PLAY / 2.0, fill);
    let at = |x: f32, y: f32| rect.center() + egui::vec2(x, y);
    painter.add(egui::Shape::convex_polygon(vec![at(-4.5, -7.0), at(7.5, 0.0), at(-4.5, 7.0)], theme::ON_INK, egui::Stroke::NONE));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The players over the ping, or why there are none.
pub(super) fn stats(ui: &mut egui::Ui, server: &Row) {
    ui.allocate_ui_with_layout(egui::vec2(STATS, PICTURE), Layout::top_down(Align::Max), |ui| {
        ui.set_width(STATS);
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.add_space(4.0);
        let mut line = |text: egui::RichText| ui.add(egui::Label::new(text).truncate());
        if let Some(status) = &server.status {
            line(theme::text(format!("{}/{}", status.online, status.max), 13.0)).on_hover_text(&status.version);
            line(theme::text(format!("{} ms", status.latency_ms), 13.0).color(servers::ping_color(status.latency_ms)));
        } else if server.checking {
            line(theme::muted("…", 13.0)).on_hover_text("Consultando…");
        } else {
            line(theme::text("Offline", 13.0).color(theme::BAD)).on_hover_text("Sem resposta");
        }
    });
}

/// The two arrows that change the order. Answers with the new place.
fn arrows(ui: &mut egui::Ui, index: usize, last: bool, movable: bool) -> Option<usize> {
    let mut target = None;
    ui.allocate_ui_with_layout(egui::vec2(ARROW.x, PICTURE), Layout::top_down(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.y = PICTURE - 2.0 * ARROW.y;
        ui.spacing_mut().button_padding = egui::Vec2::ZERO;
        ui.spacing_mut().interact_size.y = ARROW.y;
        for (label, title, to) in
            [("↑", "Mover para cima", index.checked_sub(1)), ("↓", "Mover para baixo", (!last).then_some(index + 1))]
        {
            let button = egui::Button::new(theme::text(label, 13.0)).min_size(ARROW);
            if ui.add_enabled(movable && to.is_some(), button).on_hover_text(title).clicked() {
                target = to;
            }
        }
    });
    target
}
