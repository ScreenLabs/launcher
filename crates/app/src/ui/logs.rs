//! Log ao vivo: what the game of an instance prints, as it prints it.

use eframe::egui::{
    self, Color32, TextFormat, TextStyle,
    text::{LayoutJob, TextWrapping},
};

use std::{collections::VecDeque, path::PathBuf};

use launcher::{backend::Command, games::GameId, instances::Instance};

use super::{
    App, Picked, instances,
    model::{Level, Line, header},
    progress,
};
use crate::theme;

/// What the player looks for in the log.
#[derive(Default)]
pub struct Find {
    pub query: String,
    /// Only the lines of this level. `None` shows them all.
    pub only: Option<Level>,
    /// The log saved last, and its file.
    pub saved: Option<(GameId, PathBuf)>,
}

impl Find {
    fn shows(&self, line: &Line, query: &str) -> bool {
        self.only.is_none_or(|level| line.level == level) && (query.is_empty() || line.text.to_ascii_lowercase().contains(query))
    }

    /// The query as lines are compared with it: capitals don't matter.
    fn wanted(&self) -> String {
        self.query.trim().to_ascii_lowercase()
    }
}

/// What the game of an instance is writing right now, inside that instance.
/// It stays after the game closes, until the same account opens another one.
pub fn live(app: &mut App, ui: &mut egui::Ui, instance: &Instance, asked: &mut Vec<Command>) {
    let model = &app.model;
    if model.preparing {
        progress(ui, model);
        ui.add_space(4.0);
        // The log of the game before this one is not what was asked for.
        if !model.games.iter().any(|game| game.instance == instance.id) {
            return waiting(ui, "O log aparece aqui assim que o jogo abrir.");
        }
    }
    let Some(log) = model.log_of(&instance.id, app.log_view) else {
        return waiting(ui, "Clique em Jogar: o log do jogo aparece aqui, ao vivo.");
    };
    let (id, open) = (log.id, log.open);
    let views = model.logs_of(&instance.id);

    let (mut chosen, mut clear, mut save, mut show) = (id, false, false, None);
    ui.horizontal(|ui| {
        theme::dot(ui, if open { theme::GOOD } else { theme::MUTED });
        ui.label(theme::bold(if open { "Ao vivo" } else { "Jogo fechado" }, 14.5));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if open && ui.button("Fechar jogo").clicked() {
                asked.push(Command::Kill(id));
            }
            let has_lines = !log.lines.is_empty();
            clear = ui.add_enabled(has_lines, egui::Button::new("Limpar")).clicked();
            if ui.add_enabled(has_lines, egui::Button::new("Copiar tudo")).clicked() {
                ui.ctx().copy_text(whole(&log.lines));
            }
            save = ui.add_enabled(has_lines, egui::Button::new("Baixar")).on_hover_text("Salva o log inteiro num arquivo").clicked();
        });
    });
    if let Some((_, to)) = app.log_find.saved.as_ref().filter(|(game, _)| *game == id) {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Mostrar arquivo").clicked() {
                    show = to.parent().map(PathBuf::from);
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(theme::text(format!("Salvo em {}", to.display()), 13.0).color(theme::GOOD)).truncate());
                });
            });
        });
    }
    ui.horizontal(|ui| {
        if views.len() > 1 {
            let label = views.iter().find(|(other, _)| *other == id).map(|(_, label)| label.as_str()).unwrap_or_default();
            egui::ComboBox::from_id_salt("log-da-instancia").width(180.0).truncate().selected_text(label).show_ui(ui, |ui| {
                for (other, name) in &views {
                    ui.selectable_value(&mut chosen, *other, name);
                }
            });
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (level, name) in [(Some(Level::Error), "Erros"), (Some(Level::Warning), "Avisos"), (None, "Tudo")] {
                let label = match level {
                    Some(level) => format!("{name} ({})", log.lines.iter().filter(|line| line.level == level).count()),
                    None => name.to_string(),
                };
                ui.selectable_value(&mut app.log_find.only, level, label);
            }
            let field = egui::TextEdit::singleline(&mut app.log_find.query).hint_text("Procurar no log (Ctrl+F)");
            let field = ui.add_sized([ui.available_width(), 32.0], field);
            if ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                field.request_focus();
            }
            if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                app.log_find.query.clear();
            }
        });
    });
    ui.add_space(4.0);

    let query = app.log_find.wanted();
    let shown: Vec<&Line> = log.lines.iter().filter(|line| app.log_find.shows(line, &query)).collect();
    if log.lines.is_empty() {
        waiting(ui, "Esse jogo ainda não escreveu nada.");
    } else if shown.is_empty() {
        waiting(ui, "Nenhuma linha assim neste log.");
    } else {
        terminal(ui, &shown, &query);
    }

    if save {
        let text = whole(&log.lines);
        let name = format!("{} - log", instances::file_name(&instance.name));
        app.pick_target("Baixar log", &name, "txt", move |to| write(id, &text, to));
    }
    app.log_view = Some(chosen);
    if clear {
        app.model.clear_log(id);
    }
    if let Some(folder) = show {
        instances::open_folder(app, &folder);
    }
}

fn whole(lines: &VecDeque<Line>) -> String {
    lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn write(game: GameId, text: &str, to: PathBuf) -> Picked {
    match std::fs::write(&to, text) {
        Ok(()) => Picked::LogSaved { game, to },
        Err(error) => Picked::Failed(format!("Não consegui salvar o log: {error}")),
    }
}

/// The dark sheet.
fn sheet(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui, f32)) {
    let size = ui.available_size() - egui::vec2(0.0, 14.0);
    theme::card().fill(theme::TERMINAL).show(ui, |ui| {
        ui.set_min_size(size - egui::vec2(42.0, 34.0));
        add(ui, size.y - 34.0);
    });
}

/// The sheet with no lines, saying why.
fn waiting(ui: &mut egui::Ui, why: &str) {
    sheet(ui, |ui, _| {
        ui.label(theme::muted(why, 14.0));
    });
}

/// The sheet with the lines, following the last one.
fn terminal(ui: &mut egui::Ui, lines: &[&Line], query: &str) {
    sheet(ui, |ui, height| {
        let row_height = ui.text_style_height(&TextStyle::Monospace);
        egui::ScrollArea::both().auto_shrink(false).max_height(height).stick_to_bottom(true).show_rows(
            ui,
            row_height,
            lines.len(),
            |ui, rows| {
                let font = TextStyle::Monospace.resolve(ui.style());
                for line in &lines[rows] {
                    ui.add(egui::Label::new(paint(line, query, &font)).extend());
                }
            },
        );
    });
}

/// A line with its time and thread dimmed, the rest in the color of its
/// level, and what is being looked for marked.
fn paint(line: &Line, query: &str, font: &egui::FontId) -> LayoutJob {
    let color = match line.level {
        Level::Info => theme::INK,
        Level::Warning => theme::PRIMARY,
        Level::Error => theme::BAD,
    };
    let text = line.text.as_str();
    let head = header(text);
    let mut job = LayoutJob { wrap: TextWrapping::no_max_width(), ..Default::default() };
    let mut add = |from: usize, to: usize, found: bool| {
        for (from, to, color) in [(from, to.min(head), theme::MUTED), (from.max(head), to, color)] {
            if from < to {
                let (color, background) = if found { (theme::ON_INK, theme::PRIMARY) } else { (color, Color32::TRANSPARENT) };
                job.append(&text[from..to], 0.0, TextFormat { font_id: font.clone(), color, background, ..Default::default() });
            }
        }
    };
    let mut done = 0;
    if !query.is_empty() {
        // Only ASCII letters change, so every place is the same in both.
        for (start, found) in text.to_ascii_lowercase().match_indices(query) {
            add(done, start, false);
            add(start, start + found.len(), true);
            done = start + found.len();
        }
    }
    add(done, text.len(), false);
    job
}

#[cfg(test)]
mod tests {
    use eframe::egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::Queryable};
    use launcher::backend::Event;

    use super::*;
    use crate::ui::testing::{
        TestApp, app, button, count, game, harness, instance, is_enabled, player,
    };

    fn screen(app: &mut App, ui: &mut egui::Ui) {
        // The folder `testing::game` says its games are of.
        live(app, ui, &instance("1.21.11", "Minecraft 1.21.11", "1.21.11"), &mut Vec::new());
    }

    fn log(game: u64, line: &str) -> Event {
        Event::Log { game: Some(game as _), line: line.into() }
    }

    fn two_open_games() -> Harness<'static, Option<TestApp>> {
        harness(screen, |app| {
            app.model.apply(Event::Games(vec![game(1, &player("Alt_01")), game(2, &player("Alt_02"))]));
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
        let mut harness = harness(screen, |app| app.model.apply(Event::Games(vec![game(1, &player("Alt_01"))])));
        harness.run_steps(2);
        assert_eq!(count(&harness, "Esse jogo ainda não escreveu nada."), 1);
        assert_eq!(harness.query_all_by_role(Role::ComboBox).count(), 0, "one game needs no selector");
        assert!(!is_enabled(&button(&harness, "Copiar tudo")));
        assert!(!is_enabled(&button(&harness, "Limpar")));
    }

    #[test]
    fn a_game_of_another_instance_is_not_shown() {
        let mut harness = harness(screen, |app| {
            let mut other = game(1, &player("Alt_01"));
            other.instance = "outra".into();
            app.model.apply(Event::Games(vec![other]));
            app.model.apply(log(1, "linha de outra"));
            app.log_view = Some(1);
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "linha de outra"), 0);
    }

    fn a_game_with_an_error() -> Harness<'static, Option<TestApp>> {
        harness(screen, |app| {
            app.model.apply(Event::Games(vec![game(1, &player("Alt_01"))]));
            for line in ["[10:00:00] [Render thread/INFO]: Sound engine started", "[10:00:01] [main/WARN]: mod velho", "[10:00:02] [main/ERROR]: quebrou", "\tat a.b.C(D.java:1)"] {
                app.model.apply(log(1, line));
            }
        })
    }

    #[test]
    fn looking_for_a_word_leaves_only_its_lines() {
        let mut harness = a_game_with_an_error();
        harness.run_steps(2);
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
        harness.run_steps(2);
        harness.get_by_role(Role::TextInput).type_text("SOUND");
        harness.run_steps(3);
        assert_eq!(app(&mut harness).log_find.query, "SOUND", "Ctrl+F goes to the field");
        assert_eq!(count(&harness, "[10:00:00] [Render thread/INFO]: Sound engine started"), 1);
        assert_eq!(count(&harness, "[10:00:01] [main/WARN]: mod velho"), 0);

        app(&mut harness).log_find.query = "não existe".into();
        harness.run_steps(2);
        assert_eq!(count(&harness, "Nenhuma linha assim neste log."), 1);
        harness.key_press(egui::Key::Escape);
        harness.run_steps(3);
        assert_eq!(app(&mut harness).log_find.query, "");
    }

    #[test]
    fn errors_come_with_their_trace() {
        let mut harness = a_game_with_an_error();
        harness.run_steps(2);
        harness.get_by_label("Avisos (1)");
        harness.get_by_label("Erros (2)").click();
        harness.run_steps(3);
        assert_eq!(count(&harness, "[10:00:02] [main/ERROR]: quebrou"), 1);
        assert_eq!(count(&harness, "\tat a.b.C(D.java:1)"), 1);
        assert_eq!(count(&harness, "[10:00:01] [main/WARN]: mod velho"), 0);
    }

    #[test]
    fn painting_keeps_the_line_whole() {
        for (text, query) in [("[10:00:00] [main/INFO]: Olá, É aqui é", "é"), ("[10:00:00] [main/INFO]: aaa", "[main/info]: a"), ("solta", "x"), ("", "")] {
            let line = Line { text: text.into(), level: Level::Info };
            assert_eq!(paint(&line, query, &egui::FontId::monospace(12.0)).text, text);
        }
    }

    #[test]
    fn the_whole_log_goes_to_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let mut harness = a_game_with_an_error();
        app(&mut harness).log_find.only = Some(Level::Error);
        let text = whole(&app(&mut harness).model.game_logs[0].lines);
        let to = folder.path().join("log.txt");
        assert!(matches!(write(1, &text, to.clone()), Picked::LogSaved { game: 1, .. }));
        assert_eq!(std::fs::read_to_string(&to).unwrap().lines().count(), 4);
        assert!(matches!(write(1, &text, folder.path().join("nada/log.txt")), Picked::Failed(_)));

        app(&mut harness).log_find.saved = Some((1, to));
        harness.run_steps(2);
        button(&harness, "Mostrar arquivo");
    }

    #[test]
    fn nothing_overlaps_in_a_small_window() {
        let mut harness = two_open_games();
        harness.set_size(egui::vec2(640.0, 500.0));
        harness.run_steps(3);
        let state = harness.get_by_label("Ao vivo").rect();
        let first = button(&harness, "Baixar").rect();
        assert!(state.right() < first.left(), "{state:?} {first:?}");
        let (combo, field) = (harness.get_by_role(Role::ComboBox).rect(), harness.get_by_role(Role::TextInput).rect());
        assert!(combo.right() < field.left() && field.width() > 120.0, "{combo:?} {field:?}");
        assert!(field.right() < harness.get_by_label("Tudo").rect().left());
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
        app(&mut harness).model.apply(Event::Games(vec![game(2, &player("Alt_02"))]));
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
