//! The first screen: the server, the big button, and the two choices that matter.

use eframe::egui::{self, Align, Layout};
use launcher::backend::{Command, RunState};

use super::{App, heading, model::ServerStatus};
use crate::theme;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    heading(ui, "Jogar", "O pack da Screen pronto. É só entrar.", |_| {});
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        status(app, ui);
        ui.add_space(4.0);
        hero(app, ui);
        ui.add_space(4.0);
        options(app, ui);
        ui.add_space(14.0);
    });
}

/// Keeps only what the fonts can draw: server messages love rare symbols.
fn printable(ui: &egui::Ui, text: &str) -> String {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let kept: String =
        ui.ctx().fonts_mut(|fonts| text.chars().filter(|c| c.is_whitespace() || fonts.has_glyph(&font, *c)).collect());
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn status(app: &App, ui: &mut egui::Ui) {
    let (color, title, detail) = match &app.model.server {
        ServerStatus::Checking => (theme::MUTED, "Conferindo o servidor…", String::new()),
        ServerStatus::Offline => (theme::BAD, "Sem resposta do servidor agora.", "Dá pra abrir o jogo mesmo assim.".to_string()),
        ServerStatus::Online(ping) => {
            let lines: Vec<String> = ping.motd.lines().map(|line| printable(ui, line)).filter(|line| !line.is_empty()).collect();
            (theme::GOOD, "Servidor no ar.", lines.join("  ·  "))
        },
    };
    egui::Frame::NONE
        .stroke(egui::Stroke::new(1.0, theme::HAIRLINE))
        .corner_radius(16)
        .inner_margin(egui::Margin::symmetric(18, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::dot(ui, color);
                ui.label(theme::bold(title, 14.5));
                ui.add(egui::Label::new(theme::muted(detail, 14.5)).truncate());
            });
        });
}

/// A number with its name under it, as on the panel's main card.
fn stat(ui: &mut egui::Ui, value: &str, size: f32, label: &str) {
    let white = egui::Color32::WHITE;
    let value = ui.painter().layout_no_wrap(value.to_string(), theme::bold_font(size), white);
    let label = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(13.0), white);
    let size = egui::vec2(value.size().x.max(label.size().x), value.size().y + label.size().y);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let label_at = egui::pos2(rect.left(), rect.bottom() - label.size().y);
    ui.painter().galley(rect.min, value, white);
    ui.painter().galley(label_at, label, white);
}

/// A small translucent box with a value and its name.
fn tile(ui: &mut egui::Ui, value: &str, label: &str) {
    let white = egui::Color32::WHITE;
    let value = ui.painter().layout_no_wrap(value.to_string(), theme::bold_font(18.0), white);
    let label = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(12.5), white);
    let width = value.size().x.max(label.size().x).max(56.0) + 28.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 58.0), egui::Sense::hover());
    let label_at = egui::pos2(rect.left() + 14.0, rect.bottom() - 9.0 - label.size().y);
    ui.painter().rect_filled(rect, 12.0, theme::white(0x26));
    ui.painter().galley(rect.min + egui::vec2(14.0, 8.0), value, white);
    ui.painter().galley(label_at, label, white);
}

fn hero(app: &mut App, ui: &mut egui::Ui) {
    let (online, max, latency) = match &app.model.server {
        ServerStatus::Online(ping) => (ping.online.to_string(), ping.max.to_string(), format!("{} ms", ping.latency_ms)),
        _ => ("–".to_string(), "–".to_string(), "–".to_string()),
    };
    let mods = app.model.lock.as_ref().map_or(app.pack.mods.len(), |lock| lock.entries.len());
    let version = app.mc_version();
    let texture = app.art.hero.clone();

    theme::hero(ui, &texture, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::bold("Jogadores online", 17.0));
        ui.add_space(2.0);
        let row = egui::vec2(ui.available_width(), 92.0);
        ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::BOTTOM), |ui| {
            ui.spacing_mut().item_spacing.x = 22.0;
            stat(ui, &online, 58.0, "agora");
            stat(ui, &max, 30.0, "vagas");
            ui.with_layout(Layout::right_to_left(Align::BOTTOM), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                tile(ui, &version, "versão");
                tile(ui, &mods.to_string(), if mods == 1 { "mod" } else { "mods" });
                tile(ui, &latency, "latência");
            });
        });
        ui.add_space(18.0);
        ui.horizontal(|ui| action(app, ui));
    });
}

fn action(app: &mut App, ui: &mut egui::Ui) {
    match app.model.state {
        RunState::Preparing => {
            ui.vertical(|ui| {
                let Some(progress) = app.model.progress.clone() else {
                    ui.label(theme::bold("Preparando…", 17.0));
                    return;
                };
                ui.horizontal(|ui| {
                    ui.label(theme::bold(format!("{}…", progress.label), 17.0));
                    if progress.total > 0 {
                        ui.label(theme::text(format!("{} de {}", progress.done, progress.total), 13.5));
                    }
                });
                let fraction = if progress.total > 0 { progress.done as f32 / progress.total as f32 } else { 0.0 };
                theme::progress_bar(ui, fraction, ui.available_width(), theme::white(0x40), egui::Color32::WHITE);
                ui.add_space(8.0);
            });
        },
        RunState::Running => {
            if ui.add(theme::hero_quiet_button("Fechar jogo")).clicked() {
                app.backend.send(Command::Kill);
            }
            ui.label(theme::bold("Jogando…", 17.0));
            hint(ui, "O Minecraft está aberto. Boa partida!");
        },
        RunState::Idle if app.model.account.is_none() => {
            if ui.add(theme::hero_button("Entrar com Microsoft", 240.0)).clicked() {
                app.backend.send(Command::Login);
            }
            match app.model.login_url.clone() {
                Some(url) => {
                    if ui.add(theme::hero_quiet_button("Copiar o link")).clicked() {
                        ui.ctx().copy_text(url);
                    }
                    hint(ui, "Abri a página da Microsoft no navegador. É só terminar por lá!");
                },
                None => {
                    hint(ui, "Use a conta Microsoft que tem o Minecraft. A senha fica só com a Microsoft.");
                },
            }
        },
        RunState::Idle => {
            if ui.add(theme::hero_button("Jogar", 200.0)).clicked() {
                app.backend.send(Command::Play { connect: app.model.config.connect_on_launch });
            }
            let hint = if app.model.config.connect_on_launch {
                format!("Você já cai dentro de {}.", app.pack.server.address)
            } else {
                "O jogo abre no menu, sem entrar no servidor.".to_string()
            };
            self::hint(ui, &hint);
        },
    }
}

/// The line next to the big button; it wraps instead of pushing the card wider.
fn hint(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(theme::text(text, 14.0)).wrap());
}

/// One line of the options card: what it is on the left, the control on the right.
fn option(ui: &mut egui::Ui, title: &str, detail: &str, control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(theme::bold(title, 14.5));
            ui.label(theme::muted(detail, 13.0));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}

fn options(app: &mut App, ui: &mut egui::Ui) {
    let idle = app.model.state == RunState::Idle;
    let current = app.mc_version();
    let mut chosen = current.clone();
    let mut connect = app.model.config.connect_on_launch;
    let address = app.pack.server.address.clone();

    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        option(ui, "Versão do Minecraft", "Cada versão tem a própria pasta, com mundos e opções.", |ui| {
            ui.add_enabled_ui(idle, |ui| {
                egui::ComboBox::from_id_salt("versao").width(120.0).selected_text(&current).show_ui(ui, |ui| {
                    for version in &app.pack.versions {
                        ui.selectable_value(&mut chosen, version.clone(), version);
                    }
                });
            });
        });
        ui.separator();
        option(ui, "Entrar direto no servidor", &format!("O jogo abre e já conecta em {address}."), |ui| {
            ui.add_enabled_ui(idle, |ui| toggle(ui, &mut connect, "Entrar direto no servidor"));
        });
    });

    if chosen != current {
        app.model.config.version = Some(chosen);
        app.save_config();
        app.backend.send(Command::LoadMods);
    }
    if connect != app.model.config.connect_on_launch {
        app.model.config.connect_on_launch = connect;
        app.save_config();
    }
}

/// An on/off switch.
fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(42.0, 24.0), egui::Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, label));
    let slide = ui.ctx().animate_bool(response.id, *on);
    let fill = if *on { theme::PRIMARY } else { theme::HAIRLINE_2 };
    let fill = if ui.is_enabled() { fill } else { theme::faded(fill, 90) };
    ui.painter().rect_filled(rect, 12.0, fill);
    let knob = egui::pos2(egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), slide), rect.center().y);
    ui.painter().circle_filled(knob, 9.0, egui::Color32::WHITE);
}
