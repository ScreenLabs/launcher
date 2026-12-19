//! What the pack installs, what the player added, and the Modrinth search.

use eframe::egui::{self, Align, Layout};
use launcher::backend::{Command, RunState};

use super::{App, heading, progress, segmented, tag};
use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Installed,
    Modrinth,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let mut view = app.mods_view;
    heading(ui, "Mods", "O que vem no pack e o que você colocou por cima.", |ui| {
        segmented(ui, &mut view, &[(View::Installed, "Instalados"), (View::Modrinth, "Buscar no Modrinth")]);
    });
    app.mods_view = view;

    if app.model.state == RunState::Preparing {
        progress(ui, &app.model);
    }
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        match app.mods_view {
            View::Installed => installed(app, ui),
            View::Modrinth => search(app, ui),
        }
        ui.add_space(14.0);
    });
}

/// One mod: name and a detail on the left, whatever fits the case on the right.
fn row(ui: &mut egui::Ui, first: bool, title: &str, detail: &str, right: impl FnOnce(&mut egui::Ui)) {
    if !first {
        ui.separator();
    }
    ui.horizontal(|ui| {
        ui.set_min_height(30.0);
        ui.label(theme::bold(title, 14.5));
        ui.label(theme::muted(detail, 13.0));
        ui.with_layout(Layout::right_to_left(Align::Center), right);
    });
}

fn installed(app: &mut App, ui: &mut egui::Ui) {
    let idle = app.model.state == RunState::Idle;
    let extras = app.model.config.extra_mods.clone();
    let mut remove = None;

    ui.horizontal(|ui| {
        ui.label(theme::bold(format!("No Minecraft {}", app.mc_version()), 18.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add_enabled(idle, egui::Button::new("Atualizar mods")).clicked() {
                app.backend.send(Command::RefreshMods);
            }
        });
    });

    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let lock = app.model.lock.as_ref();
        let entries = lock.map(|lock| lock.entries.as_slice()).unwrap_or_default();
        let conflicts = lock.map(|lock| lock.conflicts.as_slice()).unwrap_or_default();
        let yours = "já existe um arquivo seu com esse nome em mods/, fiquei com o seu";
        let mut first = true;

        if lock.is_none() {
            let version = app.mc_version();
            for wanted in app.pack.mods.iter().filter(|wanted| wanted.applies_to(&version)) {
                row(ui, first, wanted.label(), "baixa na primeira vez que você jogar", |ui| tag(ui, "do pack", theme::PRIMARY));
                first = false;
            }
        }
        for entry in entries.iter().filter(|entry| entry.from_pack) {
            row(ui, first, &entry.title, &entry.version_number, |ui| tag(ui, "do pack", theme::PRIMARY));
            first = false;
        }
        for entry in conflicts.iter().filter(|entry| entry.from_pack) {
            row(ui, first, &entry.title, yours, |ui| tag(ui, "do pack", theme::PRIMARY));
            first = false;
        }
        for extra in &extras {
            let entry = entries.iter().find(|entry| entry.project_id == *extra);
            let conflict = conflicts.iter().find(|entry| entry.project_id == *extra);
            let skipped = lock.is_some_and(|lock| lock.skipped.contains(extra));
            let (title, detail) = match (entry, conflict) {
                (Some(entry), _) => (entry.title.as_str(), entry.version_number.as_str()),
                (None, Some(conflict)) => (conflict.title.as_str(), yours),
                (None, None) if skipped => (extra.as_str(), "sem versão para este Minecraft"),
                (None, None) => (extra.as_str(), "entra na próxima vez que você jogar"),
            };
            row(ui, first, title, detail, |ui| {
                if ui.add_enabled(idle, egui::Button::new("Remover")).clicked() {
                    remove = Some(extra.clone());
                }
            });
            first = false;
        }
        for entry in entries.iter().filter(|entry| !entry.from_pack && !extras.contains(&entry.project_id)) {
            row(ui, first, &entry.title, &entry.version_number, |ui| tag(ui, "necessário para outro mod", theme::MUTED));
            first = false;
        }
    });

    if let Some(project) = remove {
        app.backend.send(Command::RemoveMod(project));
    }
}

fn search(app: &mut App, ui: &mut egui::Ui) {
    let idle = app.model.state == RunState::Idle;
    let mut submit = false;
    let mut add = None;
    let mut more = false;

    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            submit |= ui.add(theme::primary_button("Buscar").min_size(egui::vec2(0.0, 38.0))).clicked();
            let field = egui::TextEdit::singleline(&mut app.search_text)
                .hint_text("Buscar mod, tipo \"sodium\" ou \"minimapa\"…")
                .margin(egui::Margin::symmetric(14, 10))
                .desired_width(f32::INFINITY);
            let response = ui.add(field);
            submit |= response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        });
    });

    // Nothing asked yet: start with the most downloaded mods for this version.
    if app.model.search.submitted.is_none() {
        submit = true;
    }
    let found = &app.model.search;
    ui.add_space(2.0);
    ui.label(theme::muted(format!("Só aparecem mods de Fabric que têm versão para o Minecraft {}.", app.mc_version()), 13.0));
    if found.submitted.is_some() && !found.waiting && found.hits.is_empty() {
        ui.add_space(6.0);
        ui.label(theme::muted("Não achei nada com esse nome para esta versão.", 14.0));
    }

    if !found.hits.is_empty() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (index, hit) in found.hits.iter().enumerate() {
                let id = hit.project_id.to_string();
                let have = app.model.config.extra_mods.contains(&id)
                    || app.model.lock.as_ref().is_some_and(|lock| lock.entries.iter().chain(&lock.conflicts).any(|entry| entry.project_id == id));
                row(ui, index == 0, hit.title.as_deref().unwrap_or(&id), &format!("por {}", hit.author), |ui| {
                    if have {
                        tag(ui, "já está no jogo", theme::GOOD);
                    } else if ui.add_enabled(idle, egui::Button::new("Adicionar")).clicked() {
                        add = Some(id.clone());
                    }
                });
                if let Some(description) = hit.description.as_deref() {
                    ui.add(egui::Label::new(theme::muted(description, 13.0)).truncate());
                }
            }
        });
    }
    if found.waiting {
        ui.spinner();
    } else if found.hits.len() < found.total {
        more = ui.button("Mostrar mais").clicked();
    }

    if submit {
        let query = app.search_text.trim().to_string();
        app.model.begin_search(&query);
        app.backend.send(Command::Search { query, offset: 0 });
    }
    if more && let Some((query, offset)) = app.model.next_page() {
        app.backend.send(Command::Search { query, offset });
    }
    if let Some(project) = add {
        app.backend.send(Command::AddMod(project));
    }
}
