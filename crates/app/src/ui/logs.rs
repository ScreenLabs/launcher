//! What the game printed, for when something goes wrong.

use eframe::egui::{self, RichText, TextStyle};

use super::{App, LogView, heading};
use crate::theme;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let views = app.model.log_views();
    // A game the window no longer keeps (its account opened another one).
    if !views.iter().any(|(view, _)| *view == app.log_view) {
        app.log_view = LogView::Launcher;
    }
    let label = views.iter().find(|(view, _)| *view == app.log_view).map(|(_, label)| label.as_str()).unwrap_or_default();
    let log = app.model.log(app.log_view);
    let has_lines = !log.is_empty();
    let subtitle = match log.len() {
        0 => "O que o Minecraft escrever enquanto roda aparece aqui.".to_string(),
        1 => format!("1 linha de {label}."),
        lines => format!("{lines} linhas de {label}."),
    };
    let (mut clear, mut copy) = (false, false);
    let mut chosen = app.log_view;
    heading(ui, "Logs", &subtitle, |ui| {
        clear = ui.add_enabled(has_lines, egui::Button::new("Limpar")).clicked();
        copy = ui.add_enabled(has_lines, egui::Button::new("Copiar tudo")).clicked();
        egui::ComboBox::from_id_salt("log").width(240.0).selected_text(label).show_ui(ui, |ui| {
            for (view, name) in &views {
                ui.selectable_value(&mut chosen, *view, name);
            }
        });
    });
    app.log_view = chosen;
    if copy {
        let text = app.model.log(app.log_view).iter().map(String::as_str).collect::<Vec<_>>().join("\n");
        ui.ctx().copy_text(text);
    }
    if clear {
        app.model.log_mut(app.log_view).clear();
    }

    let size = ui.available_size() - egui::vec2(0.0, 14.0);
    theme::card().fill(theme::TERMINAL).show(ui, |ui| {
        ui.set_min_size(size - egui::vec2(42.0, 34.0));
        let log = app.model.log(app.log_view);
        if log.is_empty() {
            ui.label(theme::muted("Nada por aqui ainda. Abra o jogo e volte.", 14.0));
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
    use egui_kittest::kittest::Queryable;
    use launcher::{backend::Event, games::GameId};

    use super::*;
    use crate::ui::testing::{app, button, count, game, harness, is_enabled, offline};

    fn log(game: Option<GameId>, line: &str) -> Event {
        Event::Log { game, line: line.into() }
    }

    /// The Logs screen alone, on a model that got two games' lines only
    /// through events.
    fn two_open_games() -> egui_kittest::Harness<'static, Option<crate::ui::testing::TestApp>> {
        harness(show, |app| {
            let (a, b) = (offline("Alt_01"), offline("Alt_02"));
            app.model.apply(Event::Games(vec![game(1, &a), game(2, &b)]));
            app.model.apply(log(Some(1), "linha do jogo um"));
            app.model.apply(log(Some(1), "outra do jogo um"));
            app.model.apply(log(Some(2), "linha do jogo dois"));
            app.model.apply(log(None, "linha do launcher"));
        })
    }

    #[test]
    fn only_the_launcher_log() {
        let mut harness = harness(show, |app| {
            app.model.apply(log(None, "linha do launcher"));
            app.model.apply(log(None, "outra do launcher"));
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "2 linhas de Launcher."), 1);
        assert_eq!(count(&harness, "linha do launcher"), 1);
        assert_eq!(count(&harness, "outra do launcher"), 1);
        assert_eq!(harness.query_all_by_role(Role::ComboBox).count(), 1);
        assert_eq!(harness.get_by_role(Role::ComboBox).value().as_deref(), Some("Launcher"));
    }

    #[test]
    fn an_empty_log_keeps_its_texts() {
        let mut harness = harness(show, |_| {});
        harness.run_steps(2);
        assert_eq!(count(&harness, "O que o Minecraft escrever enquanto roda aparece aqui."), 1);
        assert_eq!(count(&harness, "Nada por aqui ainda. Abra o jogo e volte."), 1);
        assert!(!is_enabled(&button(&harness, "Copiar tudo")));
        assert!(!is_enabled(&button(&harness, "Limpar")));
    }

    #[test]
    fn a_single_line_is_singular() {
        let mut harness = harness(show, |app| app.model.apply(log(None, "x")));
        harness.run_steps(2);
        assert_eq!(count(&harness, "1 linha de Launcher."), 1);
    }

    #[test]
    fn each_open_game_shows_only_its_own_lines() {
        let mut harness = two_open_games();
        harness.run_steps(2);
        assert_eq!(count(&harness, "linha do launcher"), 1);
        assert_eq!(count(&harness, "linha do jogo um"), 0);

        app(&mut harness).log_view = LogView::Game(2);
        harness.run_steps(2);
        assert_eq!(harness.get_by_role(Role::ComboBox).value().as_deref(), Some("Alt_02 · 1.21.11"));
        assert_eq!(count(&harness, "1 linha de Alt_02 · 1.21.11."), 1);
        assert_eq!(count(&harness, "linha do jogo dois"), 1);
        assert_eq!(count(&harness, "linha do jogo um"), 0);
        assert_eq!(count(&harness, "linha do launcher"), 0);

        app(&mut harness).log_view = LogView::Game(1);
        harness.run_steps(2);
        assert_eq!(count(&harness, "2 linhas de Alt_01 · 1.21.11."), 1);
        assert_eq!(count(&harness, "linha do jogo um"), 1);
        assert_eq!(count(&harness, "outra do jogo um"), 1);
        assert_eq!(count(&harness, "linha do jogo dois"), 0);
    }

    #[test]
    fn a_closed_game_is_labelled_closed() {
        let mut harness = harness(show, |app| {
            let (a, b) = (offline("Alt_01"), offline("Alt_02"));
            app.model.apply(Event::Games(vec![game(1, &a), game(2, &b)]));
            app.model.apply(log(Some(1), "linha do jogo um"));
            app.model.apply(log(Some(2), "linha do jogo dois"));
            app.model.apply(Event::Games(vec![game(2, &b)]));
            app.log_view = LogView::Game(1);
        });
        harness.run_steps(2);
        let closed = "Alt_01 · 1.21.11 · fechado";
        assert_eq!(harness.get_by_role(Role::ComboBox).value().as_deref(), Some(closed));
        assert_eq!(count(&harness, "1 linha de Alt_01 · 1.21.11 · fechado."), 1);
        assert_eq!(count(&harness, "linha do jogo um"), 1);
        assert_eq!(count(&harness, "linha do jogo dois"), 0);
    }

    #[test]
    fn choosing_in_the_selector_changes_the_log() {
        let mut harness = two_open_games();
        harness.run_steps(2);
        harness.get_by_role(Role::ComboBox).click();
        harness.run_steps(3);
        // Open, the list names every log; the selected one is also the box's text.
        assert_eq!(count(&harness, "Alt_02 · 1.21.11"), 1, "one list item");
        harness.get_by_label("Alt_02 · 1.21.11").click();
        harness.run_steps(3);
        assert_eq!(app(&mut harness).log_view, LogView::Game(2));
        assert_eq!(count(&harness, "linha do jogo dois"), 1);
        assert_eq!(count(&harness, "linha do launcher"), 0);
    }

    #[test]
    fn clear_empties_only_the_chosen_log() {
        let mut harness = two_open_games();
        app(&mut harness).log_view = LogView::Game(1);
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Copiar tudo")));
        button(&harness, "Limpar").click();
        harness.run_steps(2);

        let model = &app(&mut harness).model;
        assert!(model.log(LogView::Game(1)).is_empty());
        assert_eq!(model.log(LogView::Game(2)).len(), 1);
        assert_eq!(model.launcher_log.len(), 1);
        assert_eq!(count(&harness, "linha do jogo um"), 0);
        assert!(!is_enabled(&button(&harness, "Limpar")));
        assert_eq!(count(&harness, "Nada por aqui ainda. Abra o jogo e volte."), 1);
    }

    #[test]
    fn clear_on_the_launcher_leaves_the_games_alone() {
        let mut harness = two_open_games();
        harness.run_steps(2);
        button(&harness, "Limpar").click();
        harness.run_steps(2);
        let model = &app(&mut harness).model;
        assert!(model.launcher_log.is_empty());
        assert_eq!(model.log(LogView::Game(1)).len(), 2);
        assert_eq!(model.log(LogView::Game(2)).len(), 1);
    }

    #[test]
    fn copy_is_there_for_the_chosen_log() {
        let mut harness = two_open_games();
        app(&mut harness).log_view = LogView::Game(2);
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Copiar tudo")));
        button(&harness, "Copiar tudo").click();
        harness.run_steps(2);
        assert_eq!(app(&mut harness).model.log(LogView::Game(2)).len(), 1, "copying keeps the lines");
    }

    #[test]
    fn a_game_that_is_gone_falls_back_to_the_launcher() {
        let mut harness = two_open_games();
        app(&mut harness).log_view = LogView::Game(1);
        harness.run_steps(2);
        assert_eq!(count(&harness, "linha do jogo um"), 1);

        // Alt_01 opens again: its old log is replaced by the new game's.
        let a = offline("Alt_01");
        let b = offline("Alt_02");
        app(&mut harness).model.apply(Event::Games(vec![game(2, &b)]));
        app(&mut harness).model.apply(Event::Games(vec![game(2, &b), game(3, &a)]));
        harness.run_steps(2);
        assert_eq!(app(&mut harness).log_view, LogView::Launcher);
        assert_eq!(harness.get_by_role(Role::ComboBox).value().as_deref(), Some("Launcher"));
        assert_eq!(count(&harness, "linha do jogo um"), 0);
        assert_eq!(count(&harness, "linha do launcher"), 1);
    }

    #[test]
    fn opening_a_game_keeps_the_choice() {
        let mut harness = two_open_games();
        app(&mut harness).log_view = LogView::Game(2);
        harness.run_steps(2);
        let c = offline("Alt_03");
        let (a, b) = (offline("Alt_01"), offline("Alt_02"));
        app(&mut harness).model.apply(Event::Games(vec![game(1, &a), game(2, &b), game(3, &c)]));
        harness.run_steps(2);
        assert_eq!(app(&mut harness).log_view, LogView::Game(2));
        assert_eq!(count(&harness, "linha do jogo dois"), 1);
    }
}
