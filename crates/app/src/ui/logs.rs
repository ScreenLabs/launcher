//! Log ao vivo: what the game of an instance prints, as it prints it.

use eframe::egui::{self, RichText, TextStyle};

use std::collections::VecDeque;

use launcher::{backend::Command, instances::Instance};

use super::{App, progress};
use crate::theme;

/// What the game of an instance is writing right now, inside that instance.
/// It stays after the game closes, until the same account opens another one.
pub fn live(app: &mut App, ui: &mut egui::Ui, instance: &Instance, asked: &mut Vec<Command>) {
    let model = &app.model;
    if model.preparing {
        progress(ui, model);
        ui.add_space(4.0);
        // The log of the game before this one is not what was asked for.
        if !model.games.iter().any(|game| game.instance == instance.id) {
            return terminal(ui, &VecDeque::new(), "O log aparece aqui assim que o jogo abrir.");
        }
    }
    let Some(log) = model.log_of(&instance.id, app.log_view) else {
        return terminal(ui, &VecDeque::new(), "Clique em Jogar: o log do jogo aparece aqui, ao vivo.");
    };
    let (id, open) = (log.id, log.open);
    let views = model.logs_of(&instance.id);

    let (mut chosen, mut clear) = (id, false);
    ui.horizontal(|ui| {
        theme::dot(ui, if open { theme::GOOD } else { theme::MUTED });
        ui.label(theme::bold(if open { "Ao vivo" } else { "Jogo fechado" }, 14.5));
        if views.len() > 1 {
            let label = views.iter().find(|(other, _)| *other == id).map(|(_, label)| label.as_str()).unwrap_or_default();
            egui::ComboBox::from_id_salt("log-da-instancia").width(200.0).truncate().selected_text(label).show_ui(ui, |ui| {
                for (other, name) in &views {
                    ui.selectable_value(&mut chosen, *other, name);
                }
            });
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if open && ui.button("Fechar jogo").clicked() {
                asked.push(Command::Kill(id));
            }
            let has_lines = !log.lines.is_empty();
            clear = ui.add_enabled(has_lines, egui::Button::new("Limpar")).clicked();
            if ui.add_enabled(has_lines, egui::Button::new("Copiar tudo")).clicked() {
                ui.ctx().copy_text(log.lines.iter().map(String::as_str).collect::<Vec<_>>().join("\n"));
            }
        });
    });
    ui.add_space(4.0);
    terminal(ui, &log.lines, "Esse jogo ainda não escreveu nada.");
    app.log_view = Some(chosen);
    if clear {
        app.model.clear_log(id);
    }
}

/// The dark sheet with the lines, following the last one.
fn terminal(ui: &mut egui::Ui, log: &VecDeque<String>, empty: &str) {
    let size = ui.available_size() - egui::vec2(0.0, 14.0);
    theme::card().fill(theme::TERMINAL).show(ui, |ui| {
        ui.set_min_size(size - egui::vec2(42.0, 34.0));
        if log.is_empty() {
            ui.label(theme::muted(empty, 14.0));
            return;
        }
        let row_height = ui.text_style_height(&TextStyle::Monospace);
        egui::ScrollArea::both().auto_shrink(false).max_height(size.y - 34.0).stick_to_bottom(true).show_rows(
            ui,
            row_height,
            log.len(),
            |ui, rows| {
                for line in log.range(rows) {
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

#[cfg(test)]
mod tests {
    use eframe::egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::Queryable};
    use launcher::backend::Event;

    use super::*;
    use crate::ui::testing::{TestApp, app, button, count, game, harness, instance, is_enabled, offline};

    fn screen(app: &mut App, ui: &mut egui::Ui) {
        // The folder `testing::game` says its games are of.
        live(app, ui, &instance("1.21.11", "Minecraft 1.21.11", "1.21.11"), &mut Vec::new());
    }

    fn log(game: u64, line: &str) -> Event {
        Event::Log { game: Some(game as _), line: line.into() }
    }

    fn two_open_games() -> Harness<'static, Option<TestApp>> {
        harness(screen, |app| {
            app.model.apply(Event::Games(vec![game(1, &offline("Alt_01")), game(2, &offline("Alt_02"))]));
            app.model.apply(log(1, "linha do jogo um"));
            app.model.apply(log(2, "linha do jogo dois"));
        })
    }

    #[test]
    fn before_any_game() {
        let mut harness = harness(screen, |_| {});
        harness.run_steps(2);
        assert_eq!(count(&harness, "Clique em Jogar: o log do jogo aparece aqui, ao vivo."), 1);
    }

    #[test]
    fn a_game_that_wrote_nothing_yet() {
        let mut harness = harness(screen, |app| app.model.apply(Event::Games(vec![game(1, &offline("Alt_01"))])));
        harness.run_steps(2);
        assert_eq!(count(&harness, "Esse jogo ainda não escreveu nada."), 1);
        assert_eq!(harness.query_all_by_role(Role::ComboBox).count(), 0, "one game needs no selector");
        assert!(!is_enabled(&button(&harness, "Copiar tudo")));
        assert!(!is_enabled(&button(&harness, "Limpar")));
    }

    #[test]
    fn a_game_of_another_instance_is_not_shown() {
        let mut harness = harness(screen, |app| {
            let mut other = game(1, &offline("Alt_01"));
            other.instance = "outra".into();
            app.model.apply(Event::Games(vec![other]));
            app.model.apply(log(1, "linha de outra"));
            app.log_view = Some(1);
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "linha de outra"), 0);
    }

    #[test]
    fn choosing_in_the_selector_changes_the_log() {
        let mut harness = two_open_games();
        harness.run_steps(2);
        assert_eq!(count(&harness, "linha do jogo dois"), 1, "the last one opened");
        harness.get_by_role(Role::ComboBox).click();
        harness.run_steps(3);
        harness.get_by_label("Alt_01 · Minecraft 1.21.11").click();
        harness.run_steps(3);
        assert_eq!(app(&mut harness).log_view, Some(1));
        assert_eq!(count(&harness, "linha do jogo um"), 1);
        assert_eq!(count(&harness, "linha do jogo dois"), 0);
    }

    #[test]
    fn a_closed_game_is_labelled_closed() {
        let mut harness = two_open_games();
        app(&mut harness).model.apply(Event::Games(vec![game(2, &offline("Alt_02"))]));
        app(&mut harness).log_view = Some(1);
        harness.run_steps(2);
        assert_eq!(harness.get_by_role(Role::ComboBox).value().as_deref(), Some("Alt_01 · Minecraft 1.21.11 · fechado"));
        assert_eq!(count(&harness, "Jogo fechado"), 1);
        assert_eq!(count(&harness, "linha do jogo um"), 1);
    }

    #[test]
    fn clear_empties_only_the_chosen_log() {
        let mut harness = two_open_games();
        app(&mut harness).log_view = Some(1);
        harness.run_steps(2);
        button(&harness, "Copiar tudo").click();
        harness.run_steps(2);
        assert_eq!(count(&harness, "linha do jogo um"), 1, "copying keeps the lines");
        button(&harness, "Limpar").click();
        harness.run_steps(2);
        let logs = &app(&mut harness).model.game_logs;
        assert!(logs[0].lines.is_empty());
        assert_eq!(logs[1].lines.len(), 1);
    }
}
