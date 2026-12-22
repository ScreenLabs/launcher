pub(super) mod motd;

use std::cell::OnceCell;

use eframe::egui;
use launcher::{
    backend::{Command, Event},
    instances::Instance,
    ping::PingResult,
    servers::{Edit, valid_address},
};
use uuid::Uuid;

use super::{App, picture, play};
use crate::theme;

#[derive(Default)]
pub(super) struct List {
    request: Uuid,
    pub query: String,
    pub loading: bool,
    pub failed: bool,
    pub rows: Vec<Row>,
    dialog: Option<Edit>,
    font: OnceCell<motd::Font>,
}

pub(super) struct Row {
    pub name: String,
    pub address: String,
    pub icon: Option<egui::TextureHandle>,
    pub checking: bool,
    pub status: Option<PingResult>,
}

impl Row {
    pub fn new(name: String, address: String) -> Row {
        Row { name, address, icon: None, checking: true, status: None }
    }

    /// Takes the answer of a ping. `picture` names the server's picture.
    pub fn answer(&mut self, ctx: &egui::Context, picture: String, status: &Option<PingResult>) {
        self.checking = false;
        self.status = status.clone();
        if let Some(pixels) = self.status.as_mut().and_then(|status| status.icon.take()) {
            let image = egui::ColorImage::from_rgba_unmultiplied([launcher::icons::SIDE; 2], &pixels);
            self.icon = Some(ctx.load_texture(picture, image, egui::TextureOptions::NEAREST));
        }
    }

    /// `query` in lower case, against the name and the address.
    pub fn matches(&self, query: &str) -> bool {
        self.name.to_lowercase().contains(query) || self.address.to_lowercase().contains(query)
    }
}

impl List {
    pub fn load(&mut self, instance: &Instance) -> Command {
        self.request = Uuid::new_v4();
        self.loading = true;
        self.failed = false;
        self.rows.clear();
        self.dialog = None;
        Command::LoadServers { instance: instance.id.clone(), request: self.request }
    }

    /// Asks for `edit`, on the list as it is on screen.
    pub fn edit(&mut self, instance: &Instance, edit: Edit) -> Command {
        let expected = self.rows.iter().map(|row| (row.name.clone(), row.address.clone())).collect();
        self.request = Uuid::new_v4();
        self.loading = true;
        if matches!(edit, Edit::Save { .. }) {
            self.query.clear();
        }
        Command::EditServers { instance: instance.id.clone(), request: self.request, expected, edit }
    }

    pub fn apply(&mut self, ctx: &egui::Context, event: &Event) {
        match event {
            Event::Servers { request, entries } if *request == self.request => {
                self.loading = false;
                self.failed = entries.is_none();
                self.rows = entries
                    .iter()
                    .flatten()
                    .map(|(name, address)| Row::new(name.clone(), address.clone()))
                    .collect();
            },
            Event::ServerPing { request, index, status } if *request == self.request => {
                let Some(row) = self.rows.get_mut(*index) else { return };
                row.answer(ctx, format!("server-{index}"), status);
            },
            _ => {},
        }
    }
}

fn busy(app: &App, instance: &Instance) -> bool {
    app.model.preparing || app.model.games.iter().any(|game| game.instance == instance.id)
}

/// True when the list can be changed: read, and with no game that would write over it.
pub(super) fn writable(app: &App, instance: &Instance) -> bool {
    !busy(app, instance) && !app.servers.loading && !app.servers.failed
}

pub(super) fn ping_color(ping: u64) -> egui::Color32 {
    if ping < 100 {
        theme::GOOD
    } else if ping < 200 {
        theme::PRIMARY
    } else {
        theme::BAD
    }
}

pub(super) fn show(app: &mut App, ui: &mut egui::Ui, instance: &Instance, asked: &mut Vec<Command>) {
    let (busy, writable) = (busy(app, instance), writable(app, instance));
    let account = match play::play_command(app) {
        Some(Command::Play { account, .. }) => Some(account),
        _ => None,
    };
    let list = &mut app.servers;
    let mut joined = false;
    let mut change = None;
    ui.horizontal(|ui| {
        let button_size = egui::vec2(108.0, 32.0);
        let width = ui.available_width() - 2.0 * (button_size.x + ui.spacing().item_spacing.x);
        ui.add_sized([width, button_size.y], egui::TextEdit::singleline(&mut list.query).hint_text("Buscar por nome ou endereço"));
        let refresh = egui::Button::new("Atualizar").min_size(button_size);
        if ui.add_enabled(!list.loading && !list.rows.iter().any(|r| r.checking), refresh).clicked() {
            asked.push(list.load(instance));
        }
        if ui.add_enabled(writable, theme::primary_button("Adicionar").min_size(button_size)).clicked() {
            list.dialog = Some(Edit::Save { index: None, name: String::new(), address: String::new() });
        }
    });
    if busy {
        ui.label(theme::muted("A edição fica disponível após a preparação e com o jogo desta instância fechado.", 13.0));
    }
    ui.add_space(8.0);
    if list.loading {
        ui.spinner();
    } else if list.failed {
        ui.colored_label(theme::BAD, "Não foi possível ler a lista de servidores desta instância.");
    } else if list.rows.is_empty() {
        ui.label(theme::muted("Nenhum servidor salvo nesta instância.", 14.0));
    } else {
        let query = list.query.trim().to_lowercase();
        let font = list.font.get_or_init(|| motd::Font::load(ui.ctx(), &app.dirs, &instance.minecraft));
        egui::ScrollArea::vertical().id_salt(("servers", &instance.id)).auto_shrink(false).show(ui, |ui| {
            let mut found = false;
            for (index, row) in list.rows.iter().enumerate() {
                if !row.matches(&query) {
                    continue;
                }
                found = true;
                let action = ui
                    .push_id(index, |ui| {
                        server_row(ui, row, account.is_some(), writable, index, list.rows.len(), query.is_empty(), font)
                    })
                    .inner;
                match action {
                    Some(Action::Join) => {
                        if let Some(account) = account {
                            asked.push(Command::Join { account, instance: instance.id.clone(), address: row.address.clone() });
                            joined = true;
                        }
                    },
                    Some(Action::Modify(edit @ Edit::Move { .. })) => change = Some(edit),
                    Some(Action::Modify(edit)) => list.dialog = Some(edit),
                    None => {},
                }
                ui.add_space(5.0);
            }
            if !found {
                ui.label(theme::muted("Nenhum servidor encontrado.", 14.0));
            }
        });
    }
    if let Some(edit) = &mut list.dialog {
        match dialog(ui, edit, &list.rows, writable) {
            Some(true) => change = list.dialog.take(),
            Some(false) => list.dialog = None,
            None => {},
        }
    }
    if let Some(edit) = change {
        asked.push(list.edit(instance, edit));
    }
    if joined {
        super::instances::show_log(app);
    }
}

enum Action {
    Join,
    Modify(Edit),
}

fn server_row(
    ui: &mut egui::Ui,
    row: &Row,
    ready: bool,
    writable: bool,
    index: usize,
    count: usize,
    unfiltered: bool,
    font: &motd::Font,
) -> Option<Action> {
    let mut action = None;
    theme::card().inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let size = egui::vec2(ui.available_width(), 72.0);
        ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            picture(ui, 64.0, row.icon.as_ref(), &row.name);
            let controls = 88.0;
            let arrow = 32.0;
            let width = ui.available_width() - controls - arrow - 2.0 * ui.spacing().item_spacing.x;
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().interact_size.y = 24.0;
                if row.status.is_none() {
                    ui.add_space(10.0);
                }
                ui.horizontal(|ui| {
                    let mut room = width;
                    // Both Jakarta faces share the same baseline at the same size.
                    let title_size = 15.0;
                    let title = |ui: &mut egui::Ui, room: f32| {
                        let name = ui.painter().layout_no_wrap(row.name.clone(), theme::bold_font(title_size), theme::INK);
                        let name_width = name.size().x.min(room * 0.56).max(0.0);
                        ui.allocate_ui(egui::vec2(name_width, 24.0), |ui| {
                            ui.add(egui::Label::new(theme::bold(&row.name, title_size)).truncate()).on_hover_text(&row.name);
                        });
                        let address_width = (room - name_width - ui.spacing().item_spacing.x).max(0.0);
                        ui.allocate_ui(egui::vec2(address_width, 24.0), |ui| {
                            ui.set_width(address_width);
                            ui.add(egui::Label::new(theme::muted(&row.address, title_size)).truncate())
                                .on_hover_text(&row.address);
                        });
                    };
                    if let Some(status) = &row.status {
                        let ping = status.latency_ms;
                        let color = ping_color(ping);
                        let stats = format!("{}/{}  ·  {ping} ms", status.online, status.max);
                        let size = ui.painter().layout_no_wrap(stats.clone(), egui::FontId::proportional(13.0), color).size();
                        room -= size.x + ui.spacing().item_spacing.x;
                        title(ui, room);
                        ui.label(theme::text(stats, 13.0).color(color)).on_hover_text(&status.version);
                    } else {
                        title(ui, room);
                    }
                });
                if let Some(status) = &row.status {
                    font.show(ui, &status.description);
                } else if row.checking {
                    ui.label(theme::muted("Consultando…", 13.0));
                } else {
                    ui.label(theme::text("Sem resposta", 13.0).color(theme::BAD));
                }
            });
            let centered = egui::Layout::top_down(egui::Align::Center);
            ui.allocate_ui_with_layout(egui::vec2(controls, size.y), centered, |ui| {
                let button_size = egui::vec2(controls, 32.0);
                if ui
                    .add_enabled(ready, theme::primary_button("Entrar").min_size(button_size))
                    .on_disabled_hover_text("Confira a conta e os jogos abertos no Início.")
                    .clicked()
                {
                    action = Some(Action::Join);
                }
                ui.add_enabled_ui(writable, |ui| {
                    let options = egui::Button::new("Opções").min_size(button_size);
                    egui::containers::menu::MenuButton::from_button(options).ui(ui, |ui| {
                        if ui.button("Editar").clicked() {
                            action = Some(Action::Modify(Edit::Save {
                                index: Some(index),
                                name: row.name.clone(),
                                address: row.address.clone(),
                            }));
                            ui.close();
                        }
                        if ui.button(theme::text("Remover", 14.0).color(theme::BAD)).clicked() {
                            action = Some(Action::Modify(Edit::Remove(index)));
                            ui.close();
                        }
                    });
                });
            });
            ui.allocate_ui_with_layout(egui::vec2(arrow, size.y), centered, |ui| {
                ui.spacing_mut().button_padding = egui::vec2(7.0, 5.0);
                let hint = "Limpe a busca para reordenar.";
                for (label, title, target) in [
                    ("↑", "Mover para cima", index.checked_sub(1)),
                    ("↓", "Mover para baixo", (index + 1 < count).then_some(index + 1)),
                ] {
                    let button = ui
                        .add_enabled(
                            writable && unfiltered && target.is_some(),
                            egui::Button::new(label).min_size(egui::Vec2::splat(arrow)),
                        )
                        .on_hover_text(title);
                    if !unfiltered {
                        button.on_disabled_hover_text(hint);
                    } else if button.clicked()
                        && let Some(to) = target
                    {
                        action = Some(Action::Modify(Edit::Move { from: index, to }));
                    }
                }
            });
        });
    });
    action
}

fn dialog(ui: &egui::Ui, edit: &mut Edit, rows: &[Row], writable: bool) -> Option<bool> {
    let mut answer = None;
    let frame = egui::Frame::popup(ui.style()).inner_margin(22).corner_radius(18);
    let modal = egui::Modal::new(egui::Id::unique("server-editor")).frame(frame).show(ui.ctx(), |ui| {
        ui.set_width(340.0);
        let (button, valid) = match edit {
            Edit::Save { index, name, address } => {
                ui.label(theme::bold(if index.is_some() { "Editar servidor" } else { "Adicionar servidor" }, 20.0));
                ui.label("Nome");
                ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY).char_limit(128));
                ui.label("Endereço");
                ui.add(
                    egui::TextEdit::singleline(address)
                        .desired_width(f32::INFINITY)
                        .hint_text("exemplo.com:25565")
                        .char_limit(255),
                );
                let valid = valid_address(address.trim());
                if !address.is_empty() && !valid {
                    ui.colored_label(theme::BAD, "Use um domínio ou IP, com porta opcional.");
                }
                (theme::primary_button("Salvar"), valid && !name.trim().is_empty())
            },
            Edit::Remove(index) => {
                let row = &rows[*index];
                ui.label(theme::bold("Remover servidor?", 20.0));
                ui.label(format!("{} ({}) será removido da lista desta instância.", row.name, row.address));
                (egui::Button::new(theme::bold("Remover", 14.0).color(theme::ON_INK)).fill(theme::BAD), true)
            },
            Edit::Move { .. } => unreachable!(),
        };
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(writable && valid, button).clicked() {
                if let Edit::Save { name, address, .. } = edit {
                    *name = name.trim().to_owned();
                    *address = address.trim().to_owned();
                }
                answer = Some(true);
            }
            if ui.button("Cancelar").clicked() {
                answer = Some(false);
            }
        });
    });
    answer.or_else(|| modal.should_close().then_some(false))
}
