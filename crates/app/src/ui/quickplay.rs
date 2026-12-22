//! The first part of an opened instance: its worlds and its servers side by
//! side, each one click away from the game.

use chrono::{DateTime, Local};
use eframe::egui::{self, Align, Layout, Margin};
use launcher::{
    backend::Command,
    instances::{Instance, World},
    servers::Edit,
};

use super::{App, instances::{NO_WORLDS, show_log}, picture, play, servers::{self, Row}};
use crate::theme;

const PLAY: f32 = 34.0;
const PICTURE: f32 = 44.0;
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
    let account = match play::play_command(app) {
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
                    if row(ui, ready, icon, &world.name, &detail(world), 0.0, |_| {}) {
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
    if list.loading {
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
    let (mut chosen, mut change) = (None, None);
    egui::ScrollArea::vertical().id_salt("quickplay-servidores").auto_shrink(false).show(ui, |ui| {
        for (index, server) in found {
            ui.push_id(index, |ui| {
                card(ui, |ui| {
                    let right = STATS + ARROW.x + ui.spacing().item_spacing.x;
                    let last = index + 1 == list.rows.len();
                    let clicked = row(ui, ready, server.icon.as_ref(), &server.name, &server.address, right, |ui| {
                        if let Some(to) = arrows(ui, index, last, writable && query.is_empty()) {
                            change = Some(Edit::Move { from: index, to });
                        }
                        stats(ui, server);
                    });
                    if clicked {
                        chosen = Some(server.address.clone());
                    }
                    if let Some(status) = &server.status {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for line in servers::motd::lines(&status.description, 13.0) {
                            ui.add(egui::Label::new(line).truncate());
                        }
                    }
                });
            });
        }
    });
    if let Some(edit) = change {
        asked.push(list.edit(instance, edit));
    }
    chosen
}

pub(super) fn card(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    theme::card().inner_margin(Margin::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        contents(ui);
    });
    ui.add_space(2.0);
}

/// The line every card has: play, picture, name over a detail, and what
/// `right` draws, from the far end, in the `room` kept for it. True when
/// play was clicked.
pub(super) fn row(
    ui: &mut egui::Ui,
    ready: bool,
    icon: Option<&egui::TextureHandle>,
    name: &str,
    detail: &str,
    room: f32,
    right: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut clicked = false;
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), PICTURE), Layout::left_to_right(Align::Center), |ui| {
        clicked = ui
            .add_enabled(ready, |ui: &mut egui::Ui| play_button(ui, name))
            .on_disabled_hover_text("Confira a conta e os jogos abertos no Início.")
            .clicked();
        picture(ui, PICTURE, icon, name);
        let gap = if room > 0.0 { ui.spacing().item_spacing.x } else { 0.0 };
        let width = (ui.available_width() - room - gap).max(0.0);
        ui.allocate_ui_with_layout(egui::vec2(width, PICTURE), Layout::top_down(Align::Min), |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add_space(3.0);
            ui.add(egui::Label::new(theme::bold(name, 15.0)).truncate());
            ui.add(egui::Label::new(theme::muted(detail, 13.0)).truncate());
        });
        if room > 0.0 {
            ui.with_layout(Layout::right_to_left(Align::Center), right);
        }
    });
    clicked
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
