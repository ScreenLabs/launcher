//! Memory, Java, the launcher folder and the accounts.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Align, Layout, RichText};
use launcher::instances::MEMORY_MB;

use super::{App, accounts, heading};
use crate::theme;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    heading(ui, "Ajustes", "Padrões das instâncias, diretório base e contas.", |_| {});
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        memory(app, ui);
        ui.add_space(4.0);
        java(app, ui);
        ui.add_space(4.0);
        folder(app, ui);
        ui.add_space(4.0);
        accounts::settings_card(app, ui);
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
pub(super) fn section(ui: &mut egui::Ui, title: &str, detail: &str, right: impl FnOnce(&mut egui::Ui), below: impl FnOnce(&mut egui::Ui)) {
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
        "Memória padrão",
        "O padrão das instâncias; cada uma pode ter um valor próprio. 4096 MB dá conta do pack.",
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
        "Java padrão",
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
    let folder = &app.dirs.root;
    let mut failure = None;
    section(
        ui,
        "Diretório base",
        "Aqui ficam as instâncias e os arquivos compartilhados do launcher.",
        |ui| {
            if ui.button("Abrir pasta").clicked() {
                failure = std::fs::create_dir_all(folder).and_then(|()| open::that(folder)).err();
            }
        },
        |ui| {
            let path = RichText::new(folder.display().to_string()).monospace().color(theme::MUTED);
            ui.add(egui::Label::new(path).truncate());
        },
    );
    if let Some(error) = failure {
        app.model.error = Some(format!("Não consegui abrir o diretório base: {error}"));
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable;

    use crate::ui::{
        Tab,
        testing::{app, count, harness, instance, window, with_instances},
    };

    #[test]
    fn settings_show_the_launcher_root_regardless_of_selection() {
        let mut harness = harness(window, |app| {
            app.tab = Tab::Settings;
            with_instances(app, &[instance("rede-screen", "Rede Screen", "1.21.11"), instance("criativo", "Criativo", "1.20.1")]);
            app.model.selected = Some("criativo".into());
        });
        harness.run_steps(2);
        let root = app(&mut harness).dirs.root.display().to_string();
        assert!(harness.query_by_label(&root).is_some());
        assert!(harness.query_by_label_contains("criativo").is_none());
        assert!(harness.query_by_label_contains("rede-screen").is_none());
    }

    #[test]
    fn the_memory_is_the_default_of_every_instance() {
        let mut harness = harness(window, |app| app.tab = Tab::Settings);
        harness.run_steps(2);
        assert_eq!(count(&harness, "O padrão das instâncias; cada uma pode ter um valor próprio. 4096 MB dá conta do pack."), 1);
    }
}
