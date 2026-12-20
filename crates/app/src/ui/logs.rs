//! What the game printed, for when something goes wrong.

use eframe::egui::{self, RichText, TextStyle};

use super::{App, heading};
use crate::theme;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let has_lines = !app.model.launcher_log.is_empty();
    let subtitle = match app.model.launcher_log.len() {
        0 => "O que o Minecraft escrever enquanto roda aparece aqui.".to_string(),
        1 => "1 linha do Minecraft.".to_string(),
        lines => format!("{lines} linhas do Minecraft."),
    };
    let (mut clear, mut copy) = (false, false);
    heading(ui, "Logs", &subtitle, |ui| {
        clear = ui.add_enabled(has_lines, egui::Button::new("Limpar")).clicked();
        copy = ui.add_enabled(has_lines, egui::Button::new("Copiar tudo")).clicked();
    });
    if copy {
        let text = app.model.launcher_log.iter().map(String::as_str).collect::<Vec<_>>().join("\n");
        ui.ctx().copy_text(text);
    }
    if clear {
        app.model.launcher_log.clear();
    }

    let size = ui.available_size() - egui::vec2(0.0, 14.0);
    theme::card().fill(theme::TERMINAL).show(ui, |ui| {
        ui.set_min_size(size - egui::vec2(42.0, 34.0));
        if app.model.launcher_log.is_empty() {
            ui.label(theme::muted("Nada por aqui ainda. Abra o jogo e volte.", 14.0));
            return;
        }
        let row_height = ui.text_style_height(&TextStyle::Monospace);
        egui::ScrollArea::both().auto_shrink(false).max_height(size.y - 34.0).stick_to_bottom(true).show_rows(
            ui,
            row_height,
            app.model.launcher_log.len(),
            |ui, rows| {
                for line in app.model.launcher_log.range(rows) {
                    let color = if line.contains("/ERROR]") {
                        theme::BAD
                    } else if line.contains("/WARN]") {
                        theme::PRIMARY
                    } else {
                        theme::INK
                    };
                    ui.add(egui::Label::new(RichText::new(line).monospace().color(color)).extend());
                }
            },
        );
    });
}
