//! The instances: the list of them, the window that makes a new one and,
//! inside one, what it holds.

use chrono::{DateTime, Utc};
use eframe::egui::{self, Align, Layout, Margin};
use launcher::{
    backend::Command,
    instances::{self, Instance, Listed, NameError},
    mods::Kind,
    versions::Offered,
};

use super::{App, heading, model::ago, picture, progress, tag};
use crate::theme;

const MODAL_WIDTH: f32 = 340.0;
const NAME_HINT: &str = "Ex.: Sobrevivência com amigos";
/// The side of the picture at the start of a row.
const ROW_ICON: f32 = 36.0;

/// What the Instâncias screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    List,
    /// The selected instance, opened.
    Inside(Part),
}

/// The parts of an opened instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Content(Kind),
}

/// What is typed in the window that makes an instance.
pub struct NewInstance {
    pub name: String,
    pub minecraft: String,
    /// The name field takes the focus the next time it is drawn.
    pub focus: bool,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    for command in screen(app, ui) {
        app.backend.send(command);
    }
}

/// The window that makes an instance, over whatever screen is showing.
pub fn new_modal(app: &mut App, ui: &egui::Ui) {
    if let Some(command) = new_window(app, ui) {
        app.backend.send(command);
    }
}

/// Draws the screen. What the player asked for comes back instead of being
/// sent, so the screen can be drawn with nothing behind it.
fn screen(app: &mut App, ui: &mut egui::Ui) -> Vec<Command> {
    let mut asked = Vec::new();
    match app.instances_view {
        View::List => list(app, ui, &mut asked),
        View::Inside(part) => inside(app, ui, part, &mut asked),
    }
    asked
}

fn list(app: &mut App, ui: &mut egui::Ui, asked: &mut Vec<Command>) {
    let mut new = false;
    heading(ui, "Instâncias", "Cada uma com a própria versão, mods, mundos e opções.", |ui| {
        new = ui.add(theme::primary_button("Nova instância")).clicked();
    });
    ui.add_space(10.0);
    if app.model.preparing {
        progress(ui, &app.model);
    }

    let now = Utc::now();
    let mut open = None;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if app.model.instances.is_empty() {
                ui.label(theme::muted("Preparando a primeira instância…", 14.0));
            }
            for (index, listed) in app.model.instances.iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                if row(app, ui, listed, now) {
                    open = Some(listed.instance.id.clone());
                }
            }
        });
        ui.add_space(14.0);
    });

    if new {
        app.new_instance = Some(NewInstance { name: String::new(), minecraft: app.pack.default_version.clone(), focus: true });
        if app.network {
            asked.push(Command::LoadVersions);
        }
    }
    if let Some(id) = open {
        if app.model.selected.as_deref() != Some(id.as_str()) {
            // The backend answers with the same selection; until then the
            // inside already shows the one that was opened.
            app.model.selected = Some(id.clone());
            asked.push(Command::SelectInstance(id));
        }
        app.instances_view = View::Inside(Part::Content(Kind::Mod));
    }
}

/// One instance: its picture, its name with what is true of it right now,
/// and a line of detail; "Abrir" at the far end. True when that was clicked.
fn row(app: &App, ui: &mut egui::Ui, listed: &Listed, now: DateTime<Utc>) -> bool {
    let instance = &listed.instance;
    let covered = app.pack.covers(&instance.minecraft);
    let mut tags = Vec::new();
    if app.model.selected.as_deref() == Some(instance.id.as_str()) {
        tags.push(("selecionada", theme::PRIMARY));
    }
    if covered {
        tags.push((instances::NETWORK_NAME, theme::MUTED));
    }
    if app.model.games.iter().any(|game| game.instance == instance.id) {
        tags.push(("aberta", theme::GOOD));
    }

    let mut open = false;
    ui.horizontal(|ui| {
        ui.set_min_height(ROW_ICON + 8.0);
        picture(ui, ROW_ICON, covered.then_some(&app.art.mark), &instance.name);
        // The button goes in first and the name is cut to the room that is
        // left after the tags, so a long name pushes nothing out of the card.
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            open = ui.button("Abrir").clicked();
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.horizontal(|ui| {
                    let taken: f32 = tags.iter().map(|(text, _)| tag_room(ui, text)).sum();
                    ui.scope(|ui| {
                        ui.set_max_width((ui.available_width() - taken).max(0.0));
                        ui.add(egui::Label::new(theme::bold(&instance.name, 14.5)).truncate());
                    });
                    for (text, color) in &tags {
                        tag(ui, text, *color);
                    }
                });
                ui.add(egui::Label::new(theme::muted(detail(listed, now), 13.0)).truncate());
            });
        });
    });
    open
}

/// The room a [`tag`] with this text takes on a line, the gap before it included.
fn tag_room(ui: &egui::Ui, text: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(text.to_string(), theme::bold_font(12.0), theme::INK);
    galley.size().x + 18.0 + ui.spacing().item_spacing.x
}

/// The line under an instance's name: its version, what is installed and
/// when it was last played.
fn detail(listed: &Listed, now: DateTime<Utc>) -> String {
    let instance = &listed.instance;
    let mut parts = vec![format!("Fabric {}", instance.minecraft)];
    if let Some(mods) = listed.mods {
        parts.push(format!("{mods} {}", if mods == 1 { "mod" } else { "mods" }));
    }
    parts.push(match instance.last_played {
        // A time ahead of the clock counts as now.
        Some(played) => format!("jogada {}", ago((now - played).to_std().unwrap_or_default())),
        None => "nunca jogada".to_string(),
    });
    parts.join(" · ")
}

/// The selected instance, opened.
fn inside(app: &mut App, ui: &mut egui::Ui, _part: Part, asked: &mut Vec<Command>) {
    let Some(instance) = app.model.current().cloned() else {
        // Nothing to be inside of: the instance went away.
        app.instances_view = View::List;
        return list(app, ui, asked);
    };
    if ui.add(egui::Button::new(theme::muted("‹ Instâncias", 13.5)).frame(false)).clicked() {
        app.instances_view = View::List;
    }
    heading(ui, &instance.name, &format!("Fabric {}", instance.minecraft), |_| {});
}

/// Draws the window that makes an instance, when it is open: a name and a
/// Minecraft version. Enter counts as "Criar", which comes back as the
/// command to send. "Cancelar", Esc or a click outside close it with nothing done.
fn new_window(app: &mut App, ui: &egui::Ui) -> Option<Command> {
    let mut form = app.new_instance.take()?;
    let focus = std::mem::take(&mut form.focus);
    let others: Vec<Instance> = app.model.instances.iter().map(|listed| listed.instance.clone()).collect();
    let frame = egui::Frame::popup(ui.style()).inner_margin(Margin::same(22)).corner_radius(18);
    let mut create = None;
    let mut close = false;

    let modal = egui::Modal::new(egui::Id::unique("new-instance")).frame(frame).show(ui.ctx(), |ui| {
        ui.set_width(MODAL_WIDTH);
        ui.label(theme::bold("Nova instância", 20.0));
        ui.add_space(12.0);

        ui.label(theme::bold("Nome", 13.5));
        let field = egui::TextEdit::singleline(&mut form.name).hint_text(NAME_HINT).margin(Margin::symmetric(12, 8)).desired_width(f32::INFINITY);
        let field = ui.add(field);
        if focus {
            field.request_focus();
        }
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let name = instances::check_name(&form.name, &others, None);
        match &name {
            // Nothing typed is no mistake yet.
            Ok(_) | Err(NameError::Empty) => {},
            Err(reason) => {
                ui.label(theme::text(reason.to_string(), 13.0).color(theme::BAD));
            },
        }
        ui.add_space(10.0);

        ui.label(theme::bold("Versão do Minecraft", 13.5));
        let chosen = Offered { minecraft: form.minecraft.clone(), in_pack: app.pack.covers(&form.minecraft) };
        egui::ComboBox::from_id_salt("nova-versao").width(ui.available_width()).selected_text(version_label(&chosen)).show_ui(ui, |ui| {
            for offered in &app.model.versions {
                ui.selectable_value(&mut form.minecraft, offered.minecraft.clone(), version_label(offered));
            }
        });
        let pack = match chosen.in_pack {
            true => "O pack da Rede Screen entra nesta versão.",
            false => "Só o que você adicionar: o pack da Rede Screen não tem esta versão.",
        };
        ui.add(egui::Label::new(theme::muted(pack, 13.0)).wrap());
        ui.add_space(14.0);

        ui.horizontal(|ui| {
            let clicked = ui.add_enabled(name.is_ok(), theme::primary_button("Criar")).clicked();
            close = ui.add(egui::Button::new(theme::muted("Cancelar", 14.0)).frame(false)).clicked();
            match name {
                Ok(name) if clicked || entered => create = Some(name),
                // Enter on a name that can't be used: keep typing.
                Err(_) if entered => field.request_focus(),
                _ => {},
            }
        });
    });

    if let Some(name) = create {
        app.instances_view = View::Inside(Part::Content(Kind::Mod));
        return Some(Command::CreateInstance { name, minecraft: form.minecraft });
    }
    if !close && !modal.should_close() {
        app.new_instance = Some(form);
    }
    None
}

/// A Minecraft version as the new instance window offers it.
fn version_label(offered: &Offered) -> String {
    match offered.in_pack {
        true => format!("{} · {}", offered.minecraft, instances::NETWORK_NAME),
        false => offered.minecraft.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use eframe::egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::Queryable};
    use launcher::{backend::Event, games::GameInfo};

    use super::*;
    use crate::ui::{
        Tab,
        testing::{TestApp, app, button, count, game, harness, instance, is_enabled, offline, step_until, text, window, with_instances},
    };

    /// The screen and the new instance window, with what they ask for kept
    /// instead of sent.
    fn recording(setup: impl FnOnce(&mut App)) -> (Harness<'static, Option<TestApp>>, Rc<RefCell<Vec<Command>>>) {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let list = Rc::clone(&sent);
        let draw = move |app: &mut App, ui: &mut egui::Ui| {
            let mut sent = list.borrow_mut();
            sent.extend(screen(app, ui));
            sent.extend(new_window(app, ui));
        };
        let mut harness = harness(draw, |app| {
            app.tab = Tab::Instances;
            setup(app);
        });
        harness.run_steps(2);
        (harness, sent)
    }

    fn name_field<'h>(harness: &'h Harness<'_, Option<TestApp>>) -> egui_kittest::Node<'h> {
        harness.get_by_role(Role::TextInput)
    }

    #[test]
    fn the_menu_has_instances_above_logs() {
        let mut harness = harness(window, |app| with_instances(app, &[]));
        harness.run_steps(2);
        let (instances, logs) = (button(&harness, "Instâncias").rect(), button(&harness, "Logs").rect());
        assert!(instances.bottom() <= logs.top(), "{instances:?} {logs:?}");

        button(&harness, "Instâncias").click();
        // Opening the screen reads the instances from disk again.
        step_until(&mut harness, |app| !app.model.instances.is_empty());
        harness.run_steps(2);
        text(&harness, "Cada uma com a própria versão, mods, mundos e opções.");
        assert_eq!(count(&harness, "Rede Screen"), 2, "the name and the tag of the network's instance");
        text(&harness, "selecionada");
        text(&harness, "Fabric 1.21.11 · nunca jogada");
    }

    #[test]
    fn the_menu_always_opens_on_the_list() {
        let mut harness = harness(window, |app| {
            app.tab = Tab::Instances;
            app.instances_view = View::Inside(Part::Content(Kind::Mod));
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Nova instância"), 0);
        button(&harness, "Instâncias").click();
        harness.run_steps(2);
        assert_eq!(app(&mut harness).instances_view, View::List);
        button(&harness, "Nova instância");
    }

    #[test]
    fn the_line_under_the_name_says_version_mods_and_when() {
        let now = Utc::now();
        let mut listed = Listed { instance: instance("a", "A", "1.21.11"), mods: None, worlds: 0 };
        assert_eq!(detail(&listed, now), "Fabric 1.21.11 · nunca jogada");
        listed.mods = Some(1);
        assert_eq!(detail(&listed, now), "Fabric 1.21.11 · 1 mod · nunca jogada");
        listed.mods = Some(12);
        listed.instance.last_played = Some(now - chrono::Duration::minutes(185));
        assert_eq!(detail(&listed, now), "Fabric 1.21.11 · 12 mods · jogada há 3 h");
        listed.instance.last_played = Some(now - chrono::Duration::hours(72));
        assert_eq!(detail(&listed, now), "Fabric 1.21.11 · 12 mods · jogada há 3 d");
        // A clock set back does not make it "played in the future".
        listed.instance.last_played = Some(now + chrono::Duration::hours(5));
        assert_eq!(detail(&listed, now), "Fabric 1.21.11 · 12 mods · jogada agora");
    }

    #[test]
    fn each_instance_is_a_row_with_its_version_and_state() {
        let (harness, sent) = recording(|app| {
            let mut played = instance("rede-screen", "Rede Screen", "1.21.11");
            played.last_played = Some(Utc::now() - chrono::Duration::minutes(185));
            with_instances(app, &[played, instance("criativo", "Criativo", "26.4"), instance("antiga", "Antiga", "1.20.1")]);
            app.model.instances[0].mods = Some(12);
            app.model.instances[1].mods = Some(1);
            let open = GameInfo { instance: "criativo".into(), ..game(1, &offline("Alt_01")) };
            app.model.apply(Event::Games(vec![open]));
        });
        text(&harness, "Instâncias");
        text(&harness, "Fabric 1.21.11 · 12 mods · jogada há 3 h");
        text(&harness, "Fabric 26.4 · 1 mod · nunca jogada");
        text(&harness, "Fabric 1.20.1 · nunca jogada");
        for name in ["Criativo", "Antiga"] {
            text(&harness, name);
        }
        assert_eq!(count(&harness, "selecionada"), 1);
        assert_eq!(count(&harness, "aberta"), 1);
        assert_eq!(count(&harness, "Rede Screen"), 3, "a name, and the tag on the two the pack covers");
        assert_eq!(harness.query_all_by_role_and_label(Role::Button, "Abrir").count(), 3);
        assert!(sent.borrow().is_empty(), "the list asks for nothing by itself");
    }

    #[test]
    fn opening_selects_the_instance_and_goes_inside() {
        let two = [instance("rede-screen", "Rede Screen", "1.21.11"), instance("criativo", "Criativo", "26.4")];
        let (mut harness, sent) = recording(|app| with_instances(app, &two));
        harness.query_all_by_role_and_label(Role::Button, "Abrir").nth(1).expect("a second row").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::SelectInstance(id)] if id == "criativo"), "{:?}", sent.borrow());
        assert_eq!(app(&mut harness).instances_view, View::Inside(Part::Content(Kind::Mod)));
        assert_eq!(app(&mut harness).model.selected.as_deref(), Some("criativo"), "what is inside is the one that was opened");

        // The selected one is already what the launcher works on.
        let (mut harness, sent) = recording(|app| with_instances(app, &two));
        harness.query_all_by_role_and_label(Role::Button, "Abrir").next().expect("a first row").click();
        harness.run_steps(2);
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());
        assert_eq!(app(&mut harness).instances_view, View::Inside(Part::Content(Kind::Mod)));
    }

    #[test]
    fn the_new_instance_window_refuses_a_bad_name_and_creates_a_good_one() {
        let (mut harness, sent) = recording(|_| {});
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        assert!(!is_enabled(&button(&harness, "Criar")), "no name yet");
        assert_eq!(count(&harness, &NameError::Empty.to_string()), 0, "no complaint before anything is typed");
        text(&harness, "O pack da Rede Screen entra nesta versão.");

        name_field(&harness).type_text("rede screen");
        harness.run_steps(2);
        text(&harness, "Já existe uma instância com esse nome.");
        assert!(!is_enabled(&button(&harness, "Criar")));
        harness.key_press(egui::Key::Enter);
        harness.run_steps(2);
        assert!(sent.borrow().is_empty(), "Enter on a name that does not serve creates nothing");
        assert!(app(&mut harness).new_instance.is_some());

        app(&mut harness).new_instance.as_mut().unwrap().name = "  Sobrevivência ".into();
        // The complaint leaves and what is under it moves up: clicks aim at what the last frame drew.
        harness.run_steps(2);
        harness.get_by_role(Role::ComboBox).click();
        harness.run_steps(3);
        harness.get_by_label("26.4 · Rede Screen").click();
        harness.run_steps(3);
        assert_eq!(count(&harness, "Já existe uma instância com esse nome."), 0);
        button(&harness, "Criar").click();
        harness.run_steps(2);
        assert!(
            matches!(sent.borrow().as_slice(), [Command::CreateInstance { name, minecraft }] if name == "Sobrevivência" && minecraft == "26.4"),
            "{:?}",
            sent.borrow()
        );
        let app = app(&mut harness);
        assert!(app.new_instance.is_none(), "the window closes");
        assert_eq!(app.instances_view, View::Inside(Part::Content(Kind::Mod)));
    }

    #[test]
    fn enter_in_the_name_field_creates_the_instance() {
        let (mut harness, sent) = recording(|_| {});
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        name_field(&harness).type_text("Criativo");
        harness.run_steps(2);
        harness.key_press(egui::Key::Enter);
        harness.run_steps(2);
        assert!(
            matches!(sent.borrow().as_slice(), [Command::CreateInstance { name, minecraft }] if name == "Criativo" && minecraft == "1.21.11"),
            "{:?}",
            sent.borrow()
        );
    }

    #[test]
    fn cancel_closes_the_new_instance_window_with_nothing_done() {
        let (mut harness, sent) = recording(|_| {});
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        name_field(&harness).type_text("Criativo");
        harness.run_steps(2);
        button(&harness, "Cancelar").click();
        harness.run_steps(2);
        assert!(sent.borrow().is_empty());
        assert!(app(&mut harness).new_instance.is_none());
        assert_eq!(app(&mut harness).instances_view, View::List);
    }

    #[test]
    fn a_version_outside_the_pack_says_the_pack_stays_out() {
        let (mut harness, _) = recording(|app| app.model.versions.push(Offered { minecraft: "1.20.1".into(), in_pack: false }));
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        harness.get_by_role(Role::ComboBox).click();
        harness.run_steps(3);
        harness.get_by_label("1.20.1").click();
        harness.run_steps(3);
        text(&harness, "Só o que você adicionar: o pack da Rede Screen não tem esta versão.");
        assert_eq!(count(&harness, "O pack da Rede Screen entra nesta versão."), 0);
    }

    #[test]
    fn the_test_window_asks_no_one_for_versions() {
        let (mut harness, sent) = recording(|_| {});
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());
        let offered: Vec<(&str, bool)> = app(&mut harness).model.versions.iter().map(|offered| (offered.minecraft.as_str(), offered.in_pack)).collect();
        assert_eq!(offered, [("1.21.11", true), ("26.4", true), ("26.4.1", true)], "the pack's versions, known without asking");

        // A real window asks, each time the window is opened.
        let (mut harness, sent) = recording(|app| app.network = true);
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        assert!(matches!(sent.borrow().as_slice(), [Command::LoadVersions]), "{:?}", sent.borrow());
    }

    #[test]
    fn a_long_instance_name_keeps_open_inside_the_card() {
        let mut harness = harness(window, |app| {
            app.tab = Tab::Instances;
            with_instances(app, &[instance("w", &"W".repeat(32), "1.21.11")]);
            let open = GameInfo { instance: "w".into(), ..game(1, &offline("Alt_01")) };
            app.model.apply(Event::Games(vec![open]));
        });
        harness.set_size(egui::vec2(900.0, 600.0));
        harness.run_steps(3);
        // Where a card's contents end in the smallest window: the sheet's
        // margins (10 and 30) and the card's own (20) off the window's 900.
        let open = button(&harness, "Abrir").rect();
        assert!(open.right() <= 840.0, "the button ends at {}", open.right());
        let name = harness.query_by_label_contains("WWWW").expect("the long name").rect();
        for label in ["selecionada", "Rede Screen", "aberta"] {
            let tag = text(&harness, label).rect();
            assert!(tag.left() >= name.right(), "{label} starts at {}, the name ends at {}", tag.left(), name.right());
            assert!(tag.right() <= open.left(), "{label} ends at {}, the button starts at {}", tag.right(), open.left());
        }
    }
}
