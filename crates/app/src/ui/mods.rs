//! Mods, resource packs and shaders in separate tabs: what the pack installs,
//! what the player added, and the Modrinth search for each of the three.

use eframe::egui::{self, Align, Layout};
use launcher::{
    backend::Command,
    mods::{IRIS_PROJECT, Kind, Lock, LockEntry},
    pack::PackModSource,
};
use schema::modrinth::ModrinthHit;

use super::{App, heading, model::Search, picture, progress, segmented, tag};
use crate::theme;

/// The side of the picture on a row of the installed list, and on a search hit.
const INSTALLED_ICON: f32 = 28.0;
const HIT_ICON: f32 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Installed,
    Modrinth,
}

/// How each kind is called on this screen.
struct Words {
    /// "Nenhuma textura ainda."
    none_yet: &'static str,
    search_hint: &'static str,
    /// What the search leaves out, before the Minecraft version.
    search_rule: &'static str,
    /// On a search hit the player already has.
    have: &'static str,
    /// Where it shows up in the game, for the two kinds the game does not turn on by itself.
    turn_on: Option<&'static str>,
}

fn words(kind: Kind) -> Words {
    match kind {
        Kind::Mod => Words {
            none_yet: "Nenhum mod ainda.",
            search_hint: "Buscar mod, tipo \"sodium\" ou \"minimapa\"…",
            search_rule: "Só aparecem mods de Fabric que têm versão para o Minecraft",
            have: "já está no jogo",
            turn_on: None,
        },
        Kind::Resourcepack => Words {
            none_yet: "Nenhuma textura ainda. Procure uma em Buscar no Modrinth.",
            search_hint: "Buscar textura, tipo \"faithful\" ou \"32x\"…",
            search_rule: "Só aparecem texturas que têm versão para o Minecraft",
            have: "já está na sua lista",
            turn_on: Some("O launcher baixa a textura para a pasta do jogo. Para usar, ative no jogo em Opções › Pacotes de recursos."),
        },
        Kind::Shader => Words {
            none_yet: "Nenhum shader ainda. Procure um em Buscar no Modrinth.",
            search_hint: "Buscar shader, tipo \"complementary\" ou \"bsl\"…",
            search_rule: "Só aparecem shaders feitos para o Iris que têm versão para o Minecraft",
            have: "já está na sua lista",
            turn_on: Some(
                "O launcher baixa o shader e instala o Iris, o mod que desenha shaders. Para usar, escolha no jogo em Opções › Configurações de vídeo › Pacotes de shaders.",
            ),
        },
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui, kind: Kind) {
    for command in screen(app, ui, kind) {
        app.backend.send(command);
    }
}

/// Draws the screen. What the player asked for comes back instead of being
/// sent, so the screen can be drawn with nothing behind it.
fn screen(app: &mut App, ui: &mut egui::Ui, kind: Kind) -> Vec<Command> {
    let subtitle = subtitle(kind, app.covered(), app.model.current().map(|instance| instance.name.as_str()));
    heading(ui, super::Tab::Content(kind).title(), &subtitle, |ui| view_switch(app, ui, kind));
    ui.add_space(10.0);
    content(app, ui, kind)
}

/// What [`view_switch`] offers for `kind`.
pub fn views(kind: Kind) -> [(View, &'static str); 2] {
    let installed = if kind == Kind::Resourcepack { "Instaladas" } else { "Instalados" };
    [(View::Installed, installed), (View::Modrinth, "Buscar no Modrinth")]
}

/// The choice between what is installed and the Modrinth search.
pub fn view_switch(app: &mut App, ui: &mut egui::Ui, kind: Kind) {
    segmented(ui, &mut app.mods_view, &views(kind));
}

/// Everything under the title: what is installed of `kind` in the selected
/// instance, or the search. The same on this screen and inside an instance.
pub fn content(app: &mut App, ui: &mut egui::Ui, kind: Kind) -> Vec<Command> {
    let mut asked = Vec::new();
    if app.model.search.kind != kind {
        app.search_text.clear();
        app.model.search = Search { kind, ..Search::default() };
    }

    if app.model.preparing {
        progress(ui, &app.model);
    }
    egui::ScrollArea::vertical().id_salt(kind).auto_shrink(false).show(ui, |ui| {
        match app.mods_view {
            View::Installed => installed(app, ui, kind, &mut asked),
            View::Modrinth => search(app, ui, kind, &mut asked),
        }
        ui.add_space(14.0);
    });
    asked
}

/// The line under the title: what the screen lists, and of which instance.
/// `covered`: the pack has mods for that instance's Minecraft version.
fn subtitle(kind: Kind, covered: bool, instance: Option<&str>) -> String {
    let what = match kind {
        Kind::Mod if covered => "Mods do pack e os que você adicionou.",
        Kind::Mod => "Os mods que você adicionou.",
        Kind::Resourcepack => "Pacotes de recursos para mudar o visual do jogo.",
        Kind::Shader => "Efeitos de luz e sombra para usar com o Iris.",
    };
    match instance {
        Some(name) => format!("{what} Instância: {name}."),
        None => what.to_string(),
    }
}

/// One item: its picture, name and a detail on the left, whatever fits the case on the right.
fn row(ui: &mut egui::Ui, first: bool, icon: Option<&egui::TextureHandle>, title: &str, detail: &str, right: impl FnOnce(&mut egui::Ui)) {
    if !first {
        ui.separator();
    }
    ui.horizontal(|ui| {
        ui.set_min_height(30.0);
        picture(ui, INSTALLED_ICON, icon, title);
        name_line(ui, title, detail, right);
    });
}

/// The rest of a line: a name and a detail on the left, `right` at the far
/// end. The right side goes in first and the text is cut to the room it
/// leaves, so a long name never pushes a button out of the card.
pub fn name_line(ui: &mut egui::Ui, title: &str, detail: &str, right: impl FnOnce(&mut egui::Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        right(ui);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(egui::Label::new(theme::bold(title, 14.5)).truncate());
            ui.add(egui::Label::new(theme::muted(detail, 13.0)).truncate());
        });
    });
}

/// What the player added of `kind`, one row each with its "Remover".
/// Returns the project to remove, if that was asked.
fn extras(ui: &mut egui::Ui, first: &mut bool, app: &App, kind: Kind) -> Option<String> {
    let idle = app.model.idle();
    let lock = app.model.lock.as_ref();
    let of_kind = |entries: &'_ [LockEntry], project: &str| entries.iter().find(|entry| entry.kind == kind && entry.project_id == project).cloned();
    let yours = format!("já existe um arquivo seu com esse nome em {}/, fiquei com o seu", kind.folder());
    let mut remove = None;

    for extra in app.model.extras().of(kind) {
        let entry = lock.and_then(|lock| of_kind(&lock.entries, extra));
        let conflict = lock.and_then(|lock| of_kind(&lock.conflicts, extra));
        let skipped = lock.is_some_and(|lock| lock.skipped.contains(extra));
        let (title, detail) = match (&entry, &conflict) {
            (Some(entry), _) => (entry.title.as_str(), entry.version_number.as_str()),
            (None, Some(conflict)) => (conflict.title.as_str(), yours.as_str()),
            (None, None) if skipped => (extra.as_str(), "sem versão para este Minecraft"),
            (None, None) => (extra.as_str(), "entra na próxima vez que você jogar"),
        };
        row(ui, *first, app.icon_of(extra), title, detail, |ui| {
            if ui.add_enabled(idle, egui::Button::new("Remover")).clicked() {
                remove = Some(extra.clone());
            }
        });
        *first = false;
    }
    remove
}

fn installed(app: &mut App, ui: &mut egui::Ui, kind: Kind, asked: &mut Vec<Command>) {
    let idle = app.model.idle();
    let words = words(kind);

    ui.horizontal(|ui| {
        ui.label(theme::bold(format!("No Minecraft {}", app.mc_version()), 18.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let update = ui.add_enabled(idle, egui::Button::new("Buscar atualizações")).on_hover_text("Procura versões mais novas dos mods, das texturas e dos shaders.");
            if update.clicked() {
                asked.push(Command::RefreshMods);
            }
        });
    });

    let mut remove = None;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut first = true;
        if kind == Kind::Mod {
            pack_mods(ui, &mut first, app);
        }
        remove = extras(ui, &mut first, app, kind);
        if kind == Kind::Mod {
            needed_mods(ui, &mut first, app);
        }
        if first {
            ui.label(theme::muted(words.none_yet, 14.0));
        }
    });

    if let Some(turn_on) = words.turn_on {
        ui.add_space(4.0);
        ui.add(egui::Label::new(theme::muted(turn_on, 13.0)).wrap());
    }
    if kind == Kind::Shader && iris_is_missing(app.model.lock.as_ref(), app.model.extras().shaders) {
        ui.add_space(4.0);
        let warning = format!(
            "O Iris ainda não tem versão para o Minecraft {}. Os shaders ficam baixados, mas não aparecem no jogo nesta versão.",
            app.mc_version()
        );
        ui.add(egui::Label::new(theme::text(warning, 13.0).color(theme::BAD)).wrap());
    }

    if let Some(project) = remove {
        asked.push(Command::Remove { kind, project });
    }
}

/// True when the player has shaders and the mod that draws them has no build
/// for this Minecraft version.
fn iris_is_missing(lock: Option<&Lock>, shaders: &[String]) -> bool {
    !shaders.is_empty() && lock.is_some_and(|lock| lock.skipped.iter().any(|skipped| skipped == IRIS_PROJECT))
}

/// The mods that come with the pack: nothing to remove here.
fn pack_mods(ui: &mut egui::Ui, first: &mut bool, app: &App) {
    let yours = "já existe um arquivo seu com esse nome em mods/, fiquei com o seu";
    let Some(lock) = app.model.lock.as_ref() else {
        let version = app.mc_version();
        for wanted in app.pack.mods_for(&version) {
            let icon = match &wanted.source {
                PackModSource::Modrinth { modrinth, .. } => app.icon_of(modrinth),
                PackModSource::Url { .. } => Some(&app.art.mark),
            };
            row(ui, *first, icon, wanted.label(), "baixa na primeira vez que você jogar", |ui| tag(ui, "do pack", theme::PRIMARY));
            *first = false;
        }
        return;
    };
    for entry in lock.of(Kind::Mod).filter(|entry| entry.from_pack) {
        row(ui, *first, app.icon_of(&entry.project_id), &entry.title, &entry.version_number, |ui| tag(ui, "do pack", theme::PRIMARY));
        *first = false;
    }
    for entry in lock.conflicts.iter().filter(|entry| entry.from_pack) {
        row(ui, *first, app.icon_of(&entry.project_id), &entry.title, yours, |ui| tag(ui, "do pack", theme::PRIMARY));
        *first = false;
    }
}

/// Mods nobody asked for by name: what another mod needs, and Iris for the shaders.
fn needed_mods(ui: &mut egui::Ui, first: &mut bool, app: &App) {
    let Some(lock) = app.model.lock.as_ref() else {
        return;
    };
    let extras = app.model.extras();
    for entry in lock.of(Kind::Mod).filter(|entry| !entry.from_pack && !extras.mods.contains(&entry.project_id)) {
        let for_shaders = entry.project_id == IRIS_PROJECT && !extras.shaders.is_empty();
        let why = if for_shaders { "necessário para os shaders" } else { "necessário para outro mod" };
        row(ui, *first, app.icon_of(&entry.project_id), &entry.title, &entry.version_number, |ui| tag(ui, why, theme::MUTED));
        *first = false;
    }
}

fn search(app: &mut App, ui: &mut egui::Ui, kind: Kind, asked: &mut Vec<Command>) {
    let idle = app.model.idle();
    let words = words(kind);
    let mut submit = false;
    let mut add = None;
    let mut more = false;

    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            submit |= ui.add(theme::primary_button("Buscar").min_size(egui::vec2(0.0, 38.0))).clicked();
            let field = egui::TextEdit::singleline(&mut app.search_text)
                .hint_text(words.search_hint)
                .margin(egui::Margin::symmetric(14, 10))
                .desired_width(f32::INFINITY);
            let response = ui.add(field);
            submit |= response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        });
    });

    // Nothing asked yet: start with the most downloaded for this version.
    if app.model.search.submitted.is_none() {
        submit = true;
    }
    let found = &app.model.search;
    ui.add_space(2.0);
    ui.label(theme::muted(format!("{} {}.", words.search_rule, app.mc_version()), 13.0));
    if found.submitted.is_some() && !found.waiting && found.hits.is_empty() {
        ui.add_space(6.0);
        ui.label(theme::muted("Não achei nada com esse nome para esta versão.", 14.0));
    }

    if !found.hits.is_empty() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (index, hit) in found.hits.iter().enumerate() {
                let id = hit.project_id.to_string();
                let have = app.model.extras().of(kind).contains(&id)
                    || app.model.lock.as_ref().is_some_and(|lock| lock.entries.iter().chain(&lock.conflicts).any(|entry| entry.project_id == id));
                hit_row(ui, index == 0, app.icon_of(&id), hit, |ui| {
                    if have {
                        tag(ui, words.have, theme::GOOD);
                    } else if ui.add_enabled(idle, egui::Button::new("Adicionar")).clicked() {
                        add = Some(id.clone());
                    }
                });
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
        app.model.begin_search(kind, &query);
        asked.push(Command::Search { kind, query, offset: 0 });
    }
    if more && let Some((query, offset)) = app.model.next_page() {
        asked.push(Command::Search { kind, query, offset });
    }
    if let Some(project) = add {
        asked.push(Command::Add { kind, project });
    }
}

/// One search hit: its icon, with the name, who made it and the description beside it.
fn hit_row(ui: &mut egui::Ui, first: bool, icon: Option<&egui::TextureHandle>, hit: &ModrinthHit, right: impl FnOnce(&mut egui::Ui)) {
    if !first {
        ui.separator();
    }
    let title = hit.title.as_deref().unwrap_or(&hit.project_id);
    ui.horizontal_top(|ui| {
        picture(ui, HIT_ICON, icon, title);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(30.0);
                name_line(ui, title, &format!("por {}", hit.author), right);
            });
            if let Some(description) = hit.description.as_deref() {
                ui.add(egui::Label::new(theme::muted(description, 13.0)).truncate());
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use egui_kittest::{Harness, kittest::Queryable};
    use launcher::{backend::Event, icons::IconRequest};
    use schema::modrinth::{ModrinthHit, ModrinthProjectType, ModrinthSearchResult};

    use super::*;
    use crate::ui::{
        Tab,
        testing::{TestApp, app, button, count, current, harness, instance, is_enabled, text, window, with_instances},
    };

    fn entry(kind: Kind, project: &str, title: &str, filename: &str) -> LockEntry {
        LockEntry {
            project_id: project.into(),
            title: title.into(),
            version_id: "v".into(),
            version_number: "1.0".into(),
            filename: filename.into(),
            sha1: "0".repeat(40),
            url: "http://127.0.0.1:9/never".into(),
            from_pack: false,
            kind,
        }
    }

    fn lock(entries: Vec<LockEntry>) -> Lock {
        Lock { mc_version: "1.21.11".into(), entries, ..Lock::default() }
    }

    /// The screen alone, with what it asks for kept instead of sent.
    fn content(setup: impl FnOnce(&mut App)) -> (Harness<'static, Option<TestApp>>, Rc<RefCell<Vec<Command>>>) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let kept = Rc::clone(&asked);
        let mut harness = harness(move |app, ui| {
            let Tab::Content(kind) = app.tab else { unreachable!() };
            kept.borrow_mut().extend(screen(app, ui, kind));
        }, |app| {
            app.tab = Tab::Content(Kind::Mod);
            setup(app);
        });
        harness.run_steps(2);
        (harness, asked)
    }

    fn hit(project: &str, title: &str, kind: ModrinthProjectType) -> ModrinthHit {
        ModrinthHit {
            title: Some(title.into()),
            description: Some("uma descrição".into()),
            client_side: None,
            server_side: None,
            project_type: kind,
            downloads: 0,
            icon_url: None,
            project_id: project.into(),
            author: "alguém".into(),
            display_categories: None,
        }
    }

    #[test]
    fn the_content_screens_say_which_instance_they_show() {
        let (mut harness, _) = content(|app| with_instances(app, &[instance("criativo", "Criativo", "1.20.1")]));
        text(&harness, "Os mods que você adicionou. Instância: Criativo.");
        text(&harness, "No Minecraft 1.20.1");

        app(&mut harness).tab = Tab::Content(Kind::Shader);
        harness.run_steps(2);
        text(&harness, "Efeitos de luz e sombra para usar com o Iris. Instância: Criativo.");

        let (harness, _) = content(|_| {});
        text(&harness, "Mods do pack e os que você adicionou. Instância: Rede Screen.");
        text(&harness, "No Minecraft 1.21.11");
    }

    #[test]
    fn an_instance_outside_the_pack_lists_no_pack_mods() {
        let (harness, _) = content(|app| with_instances(app, &[instance("criativo", "Criativo", "1.20.1")]));
        assert_eq!(count(&harness, "do pack"), 0);
        text(&harness, "Nenhum mod ainda.");

        let (harness, _) = content(|_| {});
        assert!(count(&harness, "do pack") > 0, "the network's instance gets them");
    }

    #[test]
    fn what_was_added_is_of_the_selected_instance_only() {
        let (mut harness, _) = content(|app| {
            let mut with = instance("criativo", "Criativo", "1.21.11");
            with.extra_mods = vec!["m1".into()];
            with_instances(app, &[instance("rede-screen", "Rede Screen", "1.21.11"), with]);
        });
        assert_eq!(count(&harness, "m1"), 0);

        app(&mut harness).model.selected = Some("criativo".into());
        harness.run_steps(2);
        text(&harness, "m1");
        button(&harness, "Remover");
    }

    #[test]
    fn mods_resource_packs_and_shaders_have_separate_tabs() {
        let mut harness = harness(window, |_| {});
        harness.run_steps(2);
        button(&harness, "Mods").click();
        harness.run_steps(2);
        assert!(count(&harness, "do pack") > 0, "the pack's mods open the screen");
        assert_eq!(count(&harness, "Opções › Pacotes de recursos"), 0);

        button(&harness, "Texturas").click();
        harness.run_steps(2);
        assert!(app(&mut harness).tab == Tab::Content(Kind::Resourcepack));
        text(&harness, "Nenhuma textura ainda. Procure uma em Buscar no Modrinth.");
        assert!(harness.query_by_label_contains("Opções › Pacotes de recursos").is_some());

        button(&harness, "Shaders").click();
        harness.run_steps(2);
        text(&harness, "Nenhum shader ainda. Procure um em Buscar no Modrinth.");
        assert!(harness.query_by_label_contains("Pacotes de shaders").is_some());
    }

    #[test]
    fn each_kind_lists_only_its_own_and_removes_from_its_own_list() {
        let (mut harness, asked) = content(|app| {
            app.tab = Tab::Content(Kind::Resourcepack);
            current(app).extra_mods = vec!["m1".into()];
            current(app).extra_resourcepacks = vec!["r1".into(), "r2".into()];
            app.model.lock = Some(lock(vec![entry(Kind::Mod, "m1", "Minimapa", "map.jar"), entry(Kind::Resourcepack, "r1", "Faithful 64x", "faithful.zip")]));
        });
        text(&harness, "Faithful 64x");
        text(&harness, "entra na próxima vez que você jogar");
        assert_eq!(count(&harness, "Minimapa"), 0);
        assert!(asked.borrow().is_empty(), "the installed list asks for nothing by itself");

        harness.get_all_by_label("Remover").next().expect("a button").click();
        harness.run_steps(2);
        assert!(matches!(&asked.borrow()[..], [Command::Remove { kind: Kind::Resourcepack, project }] if project == "r1"));

        app(&mut harness).tab = Tab::Content(Kind::Mod);
        harness.run_steps(2);
        text(&harness, "Minimapa");
        assert_eq!(count(&harness, "Faithful 64x"), 0);
    }

    #[test]
    fn nothing_is_removed_while_a_game_is_open() {
        let (harness, _) = content(|app| {
            app.tab = Tab::Content(Kind::Shader);
            current(app).extra_shaders = vec!["s1".into()];
            app.model.preparing = true;
        });
        assert!(!is_enabled(&button(&harness, "Remover")));
        assert!(!is_enabled(&button(&harness, "Buscar atualizações")));
    }

    #[test]
    fn iris_is_listed_as_there_for_the_shaders() {
        let iris = || lock(vec![entry(Kind::Mod, IRIS_PROJECT, "Iris Shaders", "iris.jar"), entry(Kind::Mod, "sod", "Sodium", "sodium.jar")]);
        let (harness, _) = content(|app| {
            current(app).extra_shaders = vec!["s1".into()];
            app.model.lock = Some(iris());
        });
        assert_eq!(count(&harness, "necessário para os shaders"), 1);
        assert_eq!(count(&harness, "necessário para outro mod"), 1);

        // Without shaders it is just a mod another mod brought in.
        let (harness, _) = content(|app| app.model.lock = Some(iris()));
        assert_eq!(count(&harness, "necessário para os shaders"), 0);
        assert_eq!(count(&harness, "necessário para outro mod"), 2);
    }

    #[test]
    fn shaders_without_iris_for_this_version_say_so() {
        let shaders = vec!["s1".to_string()];
        let mut without = lock(vec![]);
        assert!(!iris_is_missing(None, &shaders));
        assert!(!iris_is_missing(Some(&without), &shaders));
        without.skipped = vec![IRIS_PROJECT.into()];
        assert!(iris_is_missing(Some(&without), &shaders));
        assert!(!iris_is_missing(Some(&without), &[]));

        let (harness, _) = content(|app| {
            app.tab = Tab::Content(Kind::Shader);
            current(app).extra_shaders = shaders;
            app.model.lock = Some(without);
        });
        assert!(harness.query_by_label_contains("O Iris ainda não tem versão para o Minecraft 1.21.11").is_some());
    }

    #[test]
    fn the_search_asks_for_the_kind_on_screen_and_adds_to_its_list() {
        let (mut harness, asked) = content(|app| {
            app.tab = Tab::Content(Kind::Shader);
            app.mods_view = View::Modrinth;
        });
        assert!(
            matches!(&asked.borrow()[..], [Command::Search { kind: Kind::Shader, query, offset: 0 }] if query.is_empty()),
            "the screen opens on the most downloaded shaders, asked for once"
        );
        assert!(harness.query_by_label_contains("Só aparecem shaders feitos para o Iris").is_some());
        asked.borrow_mut().clear();

        let hits = [hit("s1", "Complementary", ModrinthProjectType::Shader), hit("s2", "BSL", ModrinthProjectType::Shader)];
        let result = ModrinthSearchResult { hits: hits.into(), offset: 0, limit: 20, total_hits: 2 };
        let app = app(&mut harness);
        current(app).extra_shaders = vec!["s2".into()];
        // A late answer about mods is not what this screen is showing.
        app.model.apply(Event::SearchResults { kind: Kind::Mod, query: String::new(), offset: 0, result: result.clone() });
        assert!(app.model.search.hits.is_empty());
        app.model.apply(Event::SearchResults { kind: Kind::Shader, query: String::new(), offset: 0, result });
        harness.run_steps(2);

        text(&harness, "Complementary");
        assert_eq!(count(&harness, "já está na sua lista"), 1);
        button(&harness, "Adicionar").click();
        harness.run_steps(2);
        assert!(matches!(&asked.borrow()[..], [Command::Add { kind: Kind::Shader, project }] if project == "s1"));
    }

    #[test]
    fn changing_kind_starts_the_search_over() {
        let (mut harness, asked) = content(|app| {
            app.mods_view = View::Modrinth;
            app.search_text = "sodium".into();
            app.model.begin_search(Kind::Mod, "sodium");
        });
        assert!(asked.borrow().is_empty(), "a search already on its way is not asked for again");

        app(&mut harness).tab = Tab::Content(Kind::Resourcepack);
        harness.run_steps(2);
        assert!(app(&mut harness).search_text.is_empty());
        assert!(matches!(&asked.borrow()[..], [Command::Search { kind: Kind::Resourcepack, query, offset: 0 }] if query.is_empty()));
    }

    fn asked(requests: &[IconRequest]) -> Vec<(&str, Option<&str>)> {
        requests.iter().map(|request| (request.project.as_str(), request.url.as_deref())).collect()
    }

    fn icon_pixels() -> Vec<u8> {
        vec![255; launcher::icons::SIDE * launcher::icons::SIDE * 4]
    }

    #[test]
    fn the_installed_list_wants_an_icon_for_every_modrinth_project() {
        let ctx = egui::Context::default();
        let mut test = TestApp::new(&ctx);
        let app = &mut test.app;
        // Before the first play there is no lock: the pack's Modrinth mods, by slug.
        assert_eq!(asked(&app.icons_wanted()), [("simple-voice-chat", None), ("fabric-api", None)]);

        current(app).extra_shaders = vec!["s9".into()];
        let mut installed = lock(vec![entry(Kind::Mod, "m1", "Minimapa", "map.jar"), entry(Kind::Mod, "url:screen-0.1.0.jar", "Screen", "screen-0.1.0.jar")]);
        installed.conflicts = vec![entry(Kind::Resourcepack, "r1", "Faithful", "faithful.zip")];
        app.model.lock = Some(installed);
        // What the pack hosts itself is not on Modrinth; an extra not installed yet is asked for too.
        assert_eq!(asked(&app.icons_wanted()), [("m1", None), ("r1", None), ("s9", None)]);
    }

    #[test]
    fn a_search_hit_is_asked_for_by_the_address_it_came_with() {
        let ctx = egui::Context::default();
        let mut test = TestApp::new(&ctx);
        let app = &mut test.app;
        app.model.lock = Some(lock(vec![]));
        let mut with = hit("s1", "Complementary", ModrinthProjectType::Shader);
        with.icon_url = Some("https://cdn.modrinth.com/data/s1/icon.webp".into());
        let mut blank = hit("s2", "BSL", ModrinthProjectType::Shader);
        blank.icon_url = Some("".into());
        app.model.search.hits = vec![with, blank, hit("s3", "Sem ícone", ModrinthProjectType::Shader)];
        assert_eq!(asked(&app.icons_wanted()), [("s1", Some("https://cdn.modrinth.com/data/s1/icon.webp"))]);
    }

    #[test]
    fn each_icon_is_asked_for_once_and_only_by_a_real_window() {
        let ctx = egui::Context::default();
        let mut test = TestApp::new(&ctx);
        let app = &mut test.app;
        let wanted = || vec![IconRequest { project: "m1".into(), url: None }, IconRequest { project: "m2".into(), url: None }];
        assert!(app.icons_to_ask(wanted()).is_empty(), "a test's window never reaches Modrinth");

        app.network = true;
        assert_eq!(asked(&app.icons_to_ask(wanted())), [("m1", None), ("m2", None)]);
        assert!(app.icons_to_ask(wanted()).is_empty(), "the list of installed comes again with every sync");
    }

    #[test]
    fn an_icon_from_the_backend_becomes_the_projects_picture() {
        let ctx = egui::Context::default();
        let mut test = TestApp::new(&ctx);
        let app = &mut test.app;
        assert!(app.icon_of("m1").is_none());
        app.on_event(Event::Icon { project: "m1".into(), pixels: icon_pixels() });
        app.on_event(Event::Icon { project: "m2".into(), pixels: vec![1, 2, 3] });
        assert!(app.icon_of("m1").is_some());
        assert!(app.icon_of("m2").is_none(), "an icon cut short is not a picture");
        assert!(app.icon_of("url:screen-0.1.0.jar").is_some(), "what the pack hosts itself wears the Screen mark");
    }

    #[test]
    fn an_icon_arriving_does_not_move_the_list() {
        // `edge` is a line that starts at the card's outer left edge. The card's margin is 20
        // and the spacing 10, so a name after a 40 px icon starts 70 px in, after a 28 px one 58.
        for (view, title, edge, room) in [(View::Modrinth, "Complementary", "Só aparecem mods", 62.0), (View::Installed, "Minimapa", "No Minecraft 1.21.11", 50.0)] {
            let (mut harness, _) = content(|app| {
                app.mods_view = view;
                current(app).extra_mods = vec!["m1".into()];
                app.model.lock = Some(lock(vec![entry(Kind::Mod, "m1", "Minimapa", "map.jar")]));
                app.model.begin_search(Kind::Mod, "");
                let result = ModrinthSearchResult { hits: [hit("s1", "Complementary", ModrinthProjectType::Mod)].into(), offset: 0, limit: 20, total_hits: 1 };
                app.model.apply(Event::SearchResults { kind: Kind::Mod, query: String::new(), offset: 0, result });
            });
            let before = text(&harness, title).rect();
            let edge = harness.query_by_label_contains(edge).expect("the line over the card").rect().left();
            let indent = before.left() - edge;
            assert!((room..room + 12.0).contains(&indent), "the name starts right after the icon: {indent}");

            for project in ["m1", "s1"] {
                app(&mut harness).on_event(Event::Icon { project: project.into(), pixels: icon_pixels() });
            }
            harness.run_steps(2);
            assert_eq!(text(&harness, title).rect(), before);
        }
    }

    #[test]
    fn a_search_hit_has_its_text_beside_the_icon_and_its_button_inside_the_card() {
        let (harness, _) = content(|app| {
            app.mods_view = View::Modrinth;
            app.model.begin_search(Kind::Mod, "");
            let mut long = hit("s1", "Complementary", ModrinthProjectType::Mod);
            long.description = Some("uma descrição comprida ".repeat(20).into());
            let result = ModrinthSearchResult { hits: [long, hit("s2", "BSL", ModrinthProjectType::Mod)].into(), offset: 0, limit: 20, total_hits: 2 };
            app.model.apply(Event::SearchResults { kind: Kind::Mod, query: String::new(), offset: 0, result });
        });
        let title = text(&harness, "Complementary").rect();
        let description = harness.query_by_label_contains("uma descrição comprida").expect("the description").rect();
        let field = harness.get_by(|node| node.placeholder().is_some()).rect();
        let add = harness.get_all_by_label("Adicionar").next().expect("a button").rect();

        assert_eq!(description.left(), title.left(), "the description starts under the name");
        assert!(description.top() >= title.bottom(), "and below it");
        assert!(description.right() <= add.right(), "a long description is cut, not pushed out of the card");
        assert!(add.right() < harness.ctx.content_rect().right() - 20.0, "the button stays inside the card");
        assert!(add.left() > title.right(), "and clear of the name");
        assert!(field.left() < title.left() - HIT_ICON, "the icon has its room before the text");

        // The next hit starts below everything of the first one.
        let next = text(&harness, "BSL").rect();
        assert!(next.top() > description.bottom());
        assert_eq!(next.left(), title.left());
    }

    /// The whole window at its smallest, where the sheet leaves the least room for a row.
    fn smallest_window(setup: impl FnOnce(&mut App)) -> Harness<'static, Option<TestApp>> {
        let mut harness = harness(window, |app| {
            app.tab = Tab::Content(Kind::Mod);
            setup(app);
        });
        harness.set_size(egui::vec2(900.0, 600.0));
        harness.run_steps(3);
        harness
    }

    /// Where a card's contents end in the smallest window: the sheet's margins
    /// (10 and 30) and the card's own (20) off the window's 900.
    const CARD_RIGHT: f32 = 840.0;

    #[test]
    fn a_long_name_is_cut_and_leaves_the_add_buttons_in_the_card() {
        let harness = smallest_window(|app| {
            app.mods_view = View::Modrinth;
            app.model.begin_search(Kind::Mod, "");
            // As long as Modrinth lets a title and a user name be.
            let mut long = hit("s1", &"T".repeat(64), ModrinthProjectType::Mod);
            long.author = "a".repeat(39).into();
            let result = ModrinthSearchResult { hits: [long, hit("s2", "Sodium", ModrinthProjectType::Mod)].into(), offset: 0, limit: 20, total_hits: 2 };
            app.model.apply(Event::SearchResults { kind: Kind::Mod, query: String::new(), offset: 0, result });
        });
        let buttons: Vec<egui::Rect> = harness.get_all_by_label("Adicionar").map(|node| node.rect()).collect();
        assert_eq!(buttons.len(), 2);
        for button in &buttons {
            assert!(button.right() <= CARD_RIGHT, "the button ends at {}", button.right());
        }
        let title = harness.query_by_label_contains("TTTT").expect("the long name").rect();
        assert!(title.right() <= buttons[0].left(), "the name ends at {}, the button starts at {}", title.right(), buttons[0].left());
    }

    #[test]
    fn a_long_detail_is_cut_and_leaves_remove_and_the_tag_in_the_card() {
        let harness = smallest_window(|app| {
            app.tab = Tab::Content(Kind::Resourcepack);
            current(app).extra_resourcepacks = vec!["r1".into(), "r2".into()];
            let mut installed = lock(vec![entry(Kind::Resourcepack, "r2", "Faithful 64x", "faithful.zip")]);
            installed.conflicts = vec![entry(Kind::Resourcepack, "r1", "Um pacote de texturas", "pacote.zip")];
            app.model.lock = Some(installed);
        });
        let detail = harness.query_by_label_contains("já existe um arquivo seu").expect("the conflict").rect();
        let buttons: Vec<egui::Rect> = harness.get_all_by_label("Remover").map(|node| node.rect()).collect();
        assert_eq!(buttons.len(), 2);
        for button in &buttons {
            assert!(button.right() <= CARD_RIGHT, "the button ends at {}", button.right());
        }
        assert!(detail.right() <= buttons[0].left(), "the detail ends at {}, the button starts at {}", detail.right(), buttons[0].left());
    }

    #[test]
    fn the_name_and_the_button_of_a_row_sit_on_one_line() {
        let (harness, _) = content(|app| {
            current(app).extra_mods = vec!["m1".into()];
            app.model.lock = Some(lock(vec![entry(Kind::Mod, "m1", "Minimapa", "map.jar")]));
        });
        let name = text(&harness, "Minimapa").rect();
        let version = text(&harness, "1.0").rect();
        let remove = button(&harness, "Remover").rect();
        assert!((name.center().y - remove.center().y).abs() <= 1.0, "{name:?} {remove:?}");
        assert!((version.left() - name.right() - 10.0).abs() <= 1.0, "the detail follows the name: {name:?} {version:?}");
        assert!(remove.left() > version.right());
    }
}
