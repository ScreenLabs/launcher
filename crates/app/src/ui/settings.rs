//! Memory, Java, the game folder and the account.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Align, Layout, RichText};
use launcher::backend::{Command, RunState};

use super::{App, heading};
use crate::theme;

const MEMORY_MB: std::ops::RangeInclusive<u32> = 1024..=16384;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    heading(ui, "Ajustes", "Memória, Java, pasta do jogo e conta.", |_| {});
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        memory(app, ui);
        ui.add_space(4.0);
        java(app, ui);
        ui.add_space(4.0);
        folder(app, ui);
        ui.add_space(4.0);
        account(app, ui);
        ui.add_space(8.0);
        ui.label(theme::muted("Feito com partes do Pandora Launcher, de Moulberry (licença MIT).", 12.5));
        ui.label(theme::muted(
            "Não é um produto oficial do Minecraft. Não é aprovado nem associado à Mojang ou à Microsoft.",
            12.5,
        ));
        ui.add_space(14.0);
    });
}

/// A card with a title, a line explaining it, and a control on the right of the title.
fn section(ui: &mut egui::Ui, title: &str, detail: &str, right: impl FnOnce(&mut egui::Ui), below: impl FnOnce(&mut egui::Ui)) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(theme::bold(title, 14.5));
                ui.label(theme::muted(detail, 13.0));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), right);
        });
        below(ui);
    });
}

fn memory(app: &mut App, ui: &mut egui::Ui) {
    let mut changed = false;
    section(
        ui,
        "Memória do jogo",
        "O quanto de memória o Minecraft pode usar. 4096 MB dá conta do pack.",
        |_| {},
        |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 110.0).max(120.0);
            let slider = egui::Slider::new(&mut app.model.config.memory_mb, MEMORY_MB).step_by(512.0).suffix(" MB");
            let response = ui.add(slider);
            changed = response.drag_stopped() || (response.changed() && !response.dragged());
        },
    );
    if changed {
        app.save_config();
    }
}

fn java(app: &mut App, ui: &mut egui::Ui) {
    let typed = app.java_text.trim().to_string();
    let missing = !typed.is_empty() && !Path::new(&typed).is_file();
    let mut left_field = false;

    section(
        ui,
        "Java",
        "Só mexa aqui se quiser usar um Java seu: o caminho completo do executável.",
        |_| {},
        |ui| {
            let field = egui::TextEdit::singleline(&mut app.java_text)
                .hint_text("Vazio: o launcher baixa o Java certo para cada versão")
                .margin(egui::Margin::symmetric(12, 8))
                .desired_width(f32::INFINITY);
            left_field = ui.add(field).lost_focus();
            if missing {
                ui.label(theme::text("Não achei esse arquivo, então sigo usando o Java do launcher.", 13.0).color(theme::BAD));
            }
        },
    );

    let wanted = (!typed.is_empty() && !missing).then(|| PathBuf::from(&typed));
    if left_field && wanted != app.model.config.java_path {
        app.model.config.java_path = wanted;
        app.save_config();
    }
}

fn folder(app: &mut App, ui: &mut egui::Ui) {
    let folder = app.dirs.instance(&app.mc_version());
    let mut failure = None;
    section(
        ui,
        "Pasta do jogo",
        "Mundos, texturas, capturas de tela e opções desta versão ficam aqui.",
        |ui| {
            if ui.button("Abrir pasta").clicked() {
                failure = std::fs::create_dir_all(&folder).and_then(|()| open::that(&folder)).err();
            }
        },
        |ui| {
            let path = RichText::new(folder.display().to_string()).monospace().color(theme::MUTED);
            ui.add(egui::Label::new(path).truncate());
        },
    );
    if let Some(error) = failure {
        app.model.error = Some(format!("Não consegui abrir a pasta do jogo: {error}"));
    }
}

fn account(app: &mut App, ui: &mut egui::Ui) {
    let idle = app.model.state == RunState::Idle;
    let detail = match app.model.selected_account() {
        Some(account) => format!("Você entrou como {}.", account.name),
        None => "Você ainda não entrou. O botão fica na tela Jogar.".to_string(),
    };
    let selected = app.model.selected_account().map(|account| account.uuid);
    let mut logout = false;
    section(
        ui,
        "Conta",
        &detail,
        |ui| {
            if selected.is_some() {
                logout = ui.add_enabled(idle, egui::Button::new("Sair da conta")).clicked();
            }
        },
        |_| {},
    );
    if let (true, Some(uuid)) = (logout, selected) {
        app.backend.send(Command::RemoveAccount(uuid));
    }
}
