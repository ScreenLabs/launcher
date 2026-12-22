//! Mods, resource packs and shaders in separate tabs: everything that is in
//! the instance, whoever put it there, and the search on Modrinth and CurseForge.

use std::path::PathBuf;

use eframe::egui::{self, Align, Color32, Layout, Stroke};
use launcher::{
    backend::Command,
    loader::Loader,
    mods::{IRIS_PROJECT, Kind, Lock, LockEntry, Source, pack_key, same_title},
    pack::{PackModSource, SCREEN_MOD_NAME},
};
use schema::modrinth::ModrinthHit;

use super::{App, instances::danger_button, model::Search, picture, play, progress, segmented_where, tag};
use crate::theme;

/// The side of the picture on a row of the installed list, and on a search hit.
const INSTALLED_ICON: f32 = 40.0;
const HIT_ICON: f32 = 40.0;
const ROW_HEIGHT: f32 = 48.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Installed,
    Browse(Source),
}

/// How each kind is called on this screen.
struct Words {
    one: &'static str,
    many: &'static str,
    /// "Nenhuma textura ainda."
    none_yet: &'static str,
    search_hint: &'static str,
    /// What the search leaves out, before the Minecraft version.
    search_rule: String,
    /// On a search hit the player already has.
    have: &'static str,
    /// Where it shows up in the game, for the two kinds the game does not turn on by itself.
    turn_on: Option<&'static str>,
}

fn words(kind: Kind, loader: Loader) -> Words {
    match kind {
        Kind::Mod => Words {
            one: "mod",
            many: "mods",
            none_yet: "Nenhum mod ainda. Procure um ou arraste o arquivo para cá.",
            search_hint: "Buscar mod, tipo \"sodium\" ou \"minimapa\"…",
            search_rule: format!("Só aparecem mods de {} que têm versão para o Minecraft", loader.name()),
            have: "já está no jogo",
            turn_on: None,
        },
        Kind::Resourcepack => Words {
            one: "textura",
            many: "texturas",
            none_yet: "Nenhuma textura ainda. Procure uma ou arraste o arquivo para cá.",
            search_hint: "Buscar textura, tipo \"faithful\" ou \"32x\"…",
            search_rule: "Só aparecem texturas que têm versão para o Minecraft".into(),
            have: "já está na sua lista",
            turn_on: Some("Para usar, ative no jogo em Opções › Pacotes de recursos."),
        },
        Kind::Shader => Words {
            one: "shader",
            many: "shaders",
            none_yet: "Nenhum shader ainda. Procure um ou arraste o arquivo para cá.",
            search_hint: "Buscar shader, tipo \"complementary\" ou \"bsl\"…",
            search_rule: "Só aparecem shaders que têm versão para o Minecraft".into(),
            have: "já está na sua lista",
            turn_on: Some("Para usar, escolha no jogo em Opções › Configurações de vídeo › Pacotes de shaders."),
        },
    }
}

const NO_MODS: &str = "O Vanilla é o jogo puro, sem mods. Para usar mods, troque o modloader em Ajustes.";

/// The loader of the selected instance.
fn loader(app: &App) -> Loader {
    app.model.current().map(|instance| instance.loader).unwrap_or_default()
}

/// Whether an instance with that loader has a use for that kind.
pub fn takes(loader: Loader, kind: Kind) -> bool {
    kind != Kind::Mod || loader.has_mods()
}

/// Where files of the player's own come in, beside the sites.
const IMPORT: &str = "Importar";

/// What [`view_switch`] offers for `kind`; `None` is [`IMPORT`], which opens
/// the system's window instead of a view. A published build without the
/// CurseForge key does not offer it.
pub fn views(app: &App, kind: Kind) -> Vec<(Option<View>, &'static str)> {
    let installed = if kind == Kind::Resourcepack { "Instaladas" } else { "Instalados" };
    let mut views = vec![(Some(View::Installed), installed), (Some(View::Browse(Source::Modrinth)), "Modrinth")];
    if app.curseforge || cfg!(debug_assertions) {
        views.push((Some(View::Browse(Source::CurseForge)), "CurseForge"));
    }
    views.push((None, IMPORT));
    views
}

/// The choice between what is installed, each search and a file of the player's.
pub fn view_switch(app: &mut App, ui: &mut egui::Ui, kind: Kind) {
    let views = views(app, kind);
    let can_import = app.model.idle() && app.model.current().is_some();
    let mut chosen = Some(app.mods_view);
    segmented_where(ui, &mut chosen, &views, |view| view.is_some() || can_import);
    match chosen {
        Some(view) => app.mods_view = view,
        None => {
            // What comes in shows up in the installed list.
            app.mods_view = View::Installed;
            app.pick_files(kind);
        },
    }
}

/// Everything under the title: what is installed of `kind` in the selected
/// instance, or the search.
pub fn content(app: &mut App, ui: &mut egui::Ui, kind: Kind) -> Vec<Command> {
    let mut asked = Vec::new();
    if app.model.search.kind != kind {
        app.search_text.clear();
        app.model.search = Search { kind, ..Search::default() };
    }
    // The other site gets the same words.
    if let View::Browse(source) = app.mods_view
        && app.model.search.source != source
    {
        app.model.search = Search { source, kind, ..Search::default() };
    }

    if app.model.preparing {
        progress(ui, &app.model);
    }
    if !takes(loader(app), kind) {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(theme::muted(NO_MODS, 14.0)).wrap());
        });
        return asked;
    }
    egui::ScrollArea::vertical().id_salt(kind).auto_shrink(false).show(ui, |ui| {
        match app.mods_view {
            View::Installed => installed(app, ui, kind, &mut asked),
            View::Browse(Source::CurseForge) if !app.curseforge => {
                let missing = "A busca no CurseForge precisa da chave da API deles. Defina SCREEN_CURSEFORGE_KEY e abra o launcher de novo.";
                ui.add(egui::Label::new(theme::muted(missing, 14.0)).wrap());
            },
            View::Browse(source) => search(app, ui, source, kind, &mut asked),
        }
        ui.add_space(14.0);
    });
    asked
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

/// Something in the instance, as its row shows it.
struct Row {
    item: Item,
    title: String,
    detail: String,
    on: bool,
}

enum Item {
    /// Installed by the launcher. `remove`: the project to take out, when
    /// nothing else in the instance needs it.
    Project { icon: String, key: String, remove: Option<String> },
    /// The player's own file.
    File { filename: String },
}

/// What was clicked on a row.
enum Click {
    Toggle(bool),
    Delete,
}

/// Everything of `kind` in the selected instance, in name order.
fn rows(app: &App, kind: Kind) -> Vec<Row> {
    let lock = app.model.lock.as_ref();
    let extras = app.model.extras();
    let mut rows = Vec::new();

    for entry in lock.into_iter().flat_map(|lock| lock.of(kind)) {
        let added = extras.of(kind).contains(&entry.project_id);
        let of_the_pack = entry.from_pack && !entry.needed;
        let why = match () {
            () if added || of_the_pack => None,
            () if entry.project_id == IRIS_PROJECT && !extras.shaders.is_empty() => Some("usado pelos shaders"),
            () => Some("usado por outro mod"),
        };
        rows.push(Row {
            title: shown(&entry.key(), &entry.title).into(),
            detail: joined(&entry.version_number, why),
            on: !entry.disabled,
            item: item(entry, added || of_the_pack),
        });
    }

    let conflicts = lock.into_iter().flat_map(|lock| &lock.conflicts).filter(|entry| entry.kind == kind);
    for entry in conflicts {
        let detail = format!("já existe um arquivo seu com esse nome em {}/, fiquei com o seu", kind.folder());
        rows.push(Row { title: shown(&entry.key(), &entry.title).into(), detail, on: false, item: item(entry, true) });
    }

    // Asked for and not installed.
    for extra in extras.of(kind) {
        if lock.is_some_and(|lock| lock.entries.iter().chain(&lock.conflicts).any(|entry| entry.project_id == *extra)) {
            continue;
        }
        let skipped = lock.is_some_and(|lock| lock.skipped.contains(extra));
        let detail = if skipped { "sem versão para este Minecraft" } else { "entra na próxima vez que você jogar" };
        rows.push(waiting(extra, extra, extra, detail, !skipped && !extras.disabled.contains(extra)));
    }
    if lock.is_none() && kind == Kind::Mod && app.covered() {
        let version = app.mc_version();
        for wanted in app.pack.mods_for(&version) {
            let key = pack_key(wanted);
            if extras.removed.contains(&key) {
                continue;
            }
            let icon = match &wanted.source {
                PackModSource::Modrinth { modrinth, .. } => modrinth,
                PackModSource::Url { .. } => &key,
            };
            rows.push(waiting(icon, &key, shown(&key, wanted.label()), "baixa na primeira vez que você jogar", !extras.disabled.contains(&key)));
        }
    }

    for file in app.model.files.iter().filter(|file| file.kind == kind) {
        rows.push(Row {
            title: file.title.clone(),
            detail: joined(&file.version, Some(&file.filename)),
            on: !file.disabled,
            item: Item::File { filename: file.filename.clone() },
        });
    }
    rows.sort_by_cached_key(|row| row.title.to_lowercase());
    rows
}

/// What a mod is called on the screen: its title, except for Screen's own.
fn shown<'a>(key: &str, title: &'a str) -> &'a str {
    if key.strip_prefix("url:") == Some(SCREEN_MOD_NAME) { "Péricles" } else { title }
}

fn item(entry: &LockEntry, removable: bool) -> Item {
    // What the pack hosts has the version in its id; its key does not.
    let key = entry.key();
    Item::Project { icon: entry.project_id.clone(), remove: removable.then(|| key.clone()), key }
}

fn waiting(icon: &str, key: &str, title: &str, detail: &str, on: bool) -> Row {
    let item = Item::Project { icon: icon.into(), key: key.into(), remove: Some(key.into()) };
    Row { item, title: title.into(), detail: detail.into(), on }
}

fn joined(version: &str, note: Option<&str>) -> String {
    [Some(version), note].into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// One item: its picture, the name over a quiet line, a switch and a bin.
/// `asking`: it is a file of the player's, about to be deleted for good.
fn row(ui: &mut egui::Ui, idle: bool, icon: Option<&egui::TextureHandle>, row: &Row, asking: bool) -> Option<Click> {
    let mut click = None;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::hover());

    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
    if asking {
        if right.add_enabled(idle, danger_button("Excluir")).clicked() {
            click = Some(Click::Delete);
        }
    } else {
        if let Item::Project { remove: Some(_), .. } | Item::File { .. } = row.item
            && bin(&mut right, idle, &format!("Excluir {}", row.title))
        {
            click = Some(Click::Delete);
        }
        let mut on = row.on;
        right.add_enabled_ui(idle, |ui| play::toggle(ui, &mut on, &format!("Usar {}", row.title)));
        if on != row.on {
            click = Some(Click::Toggle(on));
        }
    }

    let room = rect.with_max_x(right.min_rect().left() - 10.0);
    let mut left = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(Layout::left_to_right(Align::Center)));
    if !row.on {
        left.set_opacity(0.45);
    }
    picture(&mut left, INSTALLED_ICON, icon, &row.title);
    let text = left.available_rect_before_wrap();
    let text = text.with_min_y(rect.top() + 4.0).with_max_y(rect.bottom());
    let mut text = left.new_child(egui::UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)));
    text.spacing_mut().item_spacing.y = 1.0;
    text.add(egui::Label::new(theme::bold(&row.title, 14.5)).truncate());
    let detail = if asking { "Apagar este arquivo? Não dá para desfazer." } else { &row.detail };
    text.add(egui::Label::new(theme::muted(detail, 12.5)).truncate());
    click
}

/// A bin that turns red under the pointer.
pub(super) fn bin(ui: &mut egui::Ui, enabled: bool, label: &str) -> bool {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(32.0), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let hovered = enabled && response.hovered();
    if hovered {
        ui.painter().rect_filled(rect, 9.0, theme::faded(theme::BAD, 30));
    }
    let color = match (enabled, hovered) {
        (true, true) => theme::BAD,
        (true, false) => theme::MUTED,
        (false, _) => theme::faded(theme::MUTED, 90),
    };
    paint_bin(ui.painter(), rect.center(), color);
    response.on_hover_text("Excluir").clicked()
}

fn paint_bin(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let at = |x: f32, y: f32| center + egui::vec2(x, y);
    painter.line_segment([at(-6.5, -4.5), at(6.5, -4.5)], stroke);
    painter.add(egui::Shape::line(vec![at(-2.5, -4.5), at(-2.5, -7.0), at(2.5, -7.0), at(2.5, -4.5)], stroke));
    painter.add(egui::Shape::line(vec![at(-5.0, -4.5), at(-4.2, 7.0), at(4.2, 7.0), at(5.0, -4.5)], stroke));
    for x in [-1.6, 1.6] {
        painter.line_segment([at(x, -1.5), at(x, 4.0)], stroke);
    }
}

fn installed(app: &mut App, ui: &mut egui::Ui, kind: Kind, asked: &mut Vec<Command>) {
    let idle = app.model.idle();
    let words = words(kind, loader(app));
    let rows = rows(app, kind);
    let instance = app.model.current().map(|instance| instance.id.clone());

    ui.horizontal(|ui| {
        let name = if rows.len() == 1 { words.one } else { words.many };
        ui.label(theme::muted(format!("{} {name}", rows.len()), 14.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let update = ui.add_enabled(idle, egui::Button::new("Buscar atualizações")).on_hover_text("Procura versões mais novas dos mods, das texturas e dos shaders.");
            if update.clicked() {
                asked.push(Command::RefreshMods);
            }
        });
    });

    let mut clicked = None;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (index, shown) in rows.iter().enumerate() {
            if index > 0 {
                ui.separator();
            }
            let (icon, asking) = match &shown.item {
                Item::Project { icon, .. } => (app.icon_of(icon), false),
                Item::File { filename } => (app.file_icons.get(&(kind, filename.clone())), app.deleting_file.as_ref() == Some(&(kind, filename.clone()))),
            };
            if let Some(click) = row(ui, idle, icon, shown, asking) {
                clicked = Some((shown, click, asking));
            }
        }
        if rows.is_empty() {
            ui.label(theme::muted(words.none_yet, 14.0));
        }
    });

    match clicked {
        None => {
            // A click anywhere else, or Esc, is a no.
            if ui.input(|input| input.pointer.any_click() || input.key_pressed(egui::Key::Escape)) {
                app.deleting_file = None;
            }
        },
        Some((Row { item: Item::File { filename }, on, .. }, click, asking)) => {
            app.deleting_file = None;
            let filename = filename.clone();
            match click {
                Click::Toggle(enabled) => asked.push(Command::SetFileEnabled { kind, filename, enabled }),
                Click::Delete if asking => asked.push(Command::DeleteFile { kind, filename, disabled: !on }),
                Click::Delete => app.deleting_file = Some((kind, filename)),
            }
        },
        Some((Row { item: Item::Project { key, remove, .. }, .. }, click, _)) => {
            app.deleting_file = None;
            match (click, remove) {
                (Click::Toggle(enabled), _) => asked.push(Command::SetEnabled { project: key.clone(), enabled }),
                (Click::Delete, Some(project)) => asked.push(Command::Remove { kind, project: project.clone() }),
                (Click::Delete, None) => {},
            }
        },
    }

    let removed = if kind == Kind::Mod && app.covered() { app.model.extras().removed.len() } else { 0 };
    if removed > 0 {
        ui.horizontal(|ui| {
            let said = if removed == 1 { "Você excluiu 1 mod que vem com a instância.".to_string() } else { format!("Você excluiu {removed} mods que vêm com a instância.") };
            ui.label(theme::muted(said, 13.0));
            if ui.add_enabled(idle, egui::Button::new(theme::text("Trazer de volta", 13.0)).frame(false)).clicked() {
                asked.push(Command::RestoreMods);
            }
        });
    }
    if let Some(turn_on) = words.turn_on {
        ui.add_space(4.0);
        ui.add(egui::Label::new(theme::muted(turn_on, 13.0)).wrap());
    }
    let loader = loader(app);
    if kind == Kind::Shader && !loader.has_iris() && !rows.is_empty() {
        ui.add_space(4.0);
        let warning = format!("O Iris, que mostra os shaders no jogo, não funciona no {}. Use Fabric ou NeoForge para jogar com eles.", loader.name());
        ui.add(egui::Label::new(theme::text(warning, 13.0).color(theme::BAD)).wrap());
    } else if kind == Kind::Shader && iris_is_missing(app.model.lock.as_ref(), app.model.extras().shaders) {
        ui.add_space(4.0);
        let warning = format!(
            "O Iris ainda não tem versão para o Minecraft {}. Os shaders ficam baixados, mas não aparecem no jogo nesta versão.",
            app.mc_version()
        );
        ui.add(egui::Label::new(theme::text(warning, 13.0).color(theme::BAD)).wrap());
    }

    let dropped: Vec<PathBuf> = ui.input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_owned()).collect());
    if let Some(instance) = instance
        && !dropped.is_empty()
        && idle
        && !ui.ctx().memory(|memory| memory.top_modal_layer().is_some())
    {
        asked.push(Command::AddFiles { instance, kind, paths: dropped });
    }
}

/// True when the player has shaders and the mod that draws them has no build
/// for this Minecraft version.
fn iris_is_missing(lock: Option<&Lock>, shaders: &[String]) -> bool {
    !shaders.is_empty() && lock.is_some_and(|lock| lock.skipped.iter().any(|skipped| skipped == IRIS_PROJECT))
}

/// The same project, or the same mod from the other site.
fn has(app: &App, kind: Kind, hit: &ModrinthHit) -> bool {
    let title = hit.title.as_deref().unwrap_or_default();
    let is_it = |entry: &LockEntry| *entry.project_id == *hit.project_id || entry.kind == kind && same_title(&entry.title, title);
    app.model.extras().of(kind).iter().any(|extra| **extra == *hit.project_id)
        || app.model.lock.as_ref().is_some_and(|lock| lock.entries.iter().chain(&lock.conflicts).any(is_it))
        || app.model.files.iter().any(|file| file.kind == kind && same_title(&file.title, title))
}

fn search(app: &mut App, ui: &mut egui::Ui, source: Source, kind: Kind, asked: &mut Vec<Command>) {
    let idle = app.model.idle();
    let words = words(kind, loader(app));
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
                let have = has(app, kind, hit);
                hit_row(ui, index == 0, app.icon_of(&id), hit, |ui| {
                    if have {
                        tag(ui, words.have, theme::GOOD);
                    } else if let Some(page) = hit.page_only.as_deref() {
                        let open = ui.button("Abrir site").on_hover_text("O autor só deixa baixar pelo site. Baixe lá e use Importar.");
                        if open.clicked()
                            && let Err(error) = open::that(page)
                        {
                            log::warn!("não consegui abrir o navegador: {error}");
                        }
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
        app.model.begin_search(source, kind, &query);
        asked.push(Command::Search { source, kind, query, offset: 0 });
    }
    if more && let Some((query, offset)) = app.model.next_page() {
        asked.push(Command::Search { source, kind, query, offset });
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

    use eframe::egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::Queryable};
    use launcher::{backend::Event, icons::IconRequest, local::LocalFile};
    use schema::modrinth::{ModrinthHit, ModrinthProjectType, ModrinthSearchResult};

    use super::*;
    use crate::ui::{
        Tab, instances::{self, Part::Content, View::Inside},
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
            ..LockEntry::default()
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
            kept.borrow_mut().extend(instances::screen(app, ui));
        }, |app| {
            app.tab = Tab::Instances;
            app.instances_view = Inside(Content(Kind::Mod));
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
            page_only: None,
            project_id: project.into(),
            author: "alguém".into(),
            display_categories: None,
        }
    }

    #[test]
    fn the_content_screens_say_which_instance_they_show() {
        let (mut harness, _) = content(|app| with_instances(app, &[instance("criativo", "Criativo", "1.20.1")]));
        text(&harness, "Criativo");
        text(&harness, "Fabric 1.20.1");

        app(&mut harness).instances_view = Inside(Content(Kind::Shader));
        harness.run_steps(2);
        text(&harness, "Criativo");
        text(&harness, "0 shaders");

        let (harness, _) = content(|_| {});
        text(&harness, "Rede Screen");
        text(&harness, "Fabric 1.21.11");
    }

    #[test]
    fn the_screen_mod_is_shown_as_pericles_and_kept_under_its_old_name() {
        // Before the first play, straight from the pack.
        let (harness, _) = content(|_| {});
        text(&harness, "Péricles");
        assert_eq!(count(&harness, "Screen"), 0);

        // Installed, whatever the lock calls it.
        let (mut harness, asked) = content(|app| {
            app.model.lock = Some(lock(vec![LockEntry { from_pack: true, ..entry(Kind::Mod, "url:screen-0.1.0.jar", "Screen", "screen-0.1.0.jar") }]));
        });
        text(&harness, "Péricles");
        assert_eq!(count(&harness, "Screen"), 0);
        button(&harness, "Excluir Péricles").click();
        harness.run_steps(2);
        assert!(format!("{:?}", asked.borrow()).contains("url:Screen"), "{:?}", asked.borrow());
    }

    #[test]
    fn an_instance_outside_the_pack_lists_no_pack_mods() {
        let (harness, _) = content(|app| with_instances(app, &[instance("criativo", "Criativo", "1.20.1")]));
        text(&harness, "0 mods");
        text(&harness, "Nenhum mod ainda. Procure um ou arraste o arquivo para cá.");

        let (harness, _) = content(|_| {});
        text(&harness, "3 mods");
        text(&harness, "simple-voice-chat");
        assert_eq!(count(&harness, "do pack"), 0, "nobody needs to know whose they are");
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
        button(&harness, "Excluir m1");
    }

    #[test]
    fn mods_resource_packs_and_shaders_have_separate_tabs() {
        let mut harness = harness(window, |_| {});
        harness.run_steps(2);
        for title in ["Mods", "Texturas", "Shaders"] {
            assert_eq!(count(&harness, title), 0);
        }
        button(&harness, "INSTÂNCIAS").click();
        harness.run_steps(2);
        button(&harness, "Abrir").click();
        harness.run_steps(2);
        button(&harness, "Mods").click();
        harness.run_steps(2);
        text(&harness, "simple-voice-chat");
        assert_eq!(count(&harness, "Opções › Pacotes de recursos"), 0);

        button(&harness, "Texturas").click();
        harness.run_steps(2);
        assert!(app(&mut harness).instances_view == Inside(Content(Kind::Resourcepack)));
        text(&harness, "Nenhuma textura ainda. Procure uma ou arraste o arquivo para cá.");
        assert!(harness.query_by_label_contains("Opções › Pacotes de recursos").is_some());

        button(&harness, "Shaders").click();
        harness.run_steps(2);
        text(&harness, "Nenhum shader ainda. Procure um ou arraste o arquivo para cá.");
        assert!(harness.query_by_label_contains("Pacotes de shaders").is_some());
    }

    #[test]
    fn each_kind_lists_only_its_own_and_removes_from_its_own_list() {
        let (mut harness, asked) = content(|app| {
            app.instances_view = Inside(Content(Kind::Resourcepack));
            current(app).extra_mods = vec!["m1".into()];
            current(app).extra_resourcepacks = vec!["r1".into(), "r2".into()];
            app.model.lock = Some(lock(vec![entry(Kind::Mod, "m1", "Minimapa", "map.jar"), entry(Kind::Resourcepack, "r1", "Faithful 64x", "faithful.zip")]));
        });
        text(&harness, "Faithful 64x");
        text(&harness, "entra na próxima vez que você jogar");
        assert_eq!(count(&harness, "Minimapa"), 0);
        assert!(asked.borrow().is_empty(), "the installed list asks for nothing by itself");

        button(&harness, "Excluir Faithful 64x").click();
        harness.run_steps(2);
        assert!(matches!(&asked.borrow()[..], [Command::Remove { kind: Kind::Resourcepack, project }] if project == "r1"));

        app(&mut harness).instances_view = Inside(Content(Kind::Mod));
        harness.run_steps(2);
        text(&harness, "Minimapa");
        assert_eq!(count(&harness, "Faithful 64x"), 0);
    }

    #[test]
    fn nothing_is_removed_while_a_game_is_open() {
        let (harness, _) = content(|app| {
            app.instances_view = Inside(Content(Kind::Shader));
            current(app).extra_shaders = vec!["s1".into()];
            app.model.preparing = true;
        });
        assert!(!is_enabled(&button(&harness, "Excluir s1")));
        assert!(!is_enabled(&harness.get_by_role_and_label(Role::Switch, "Usar s1")));
        assert!(!is_enabled(&button(&harness, "Importar")));
        assert!(!is_enabled(&button(&harness, "Buscar atualizações")));
    }

    #[test]
    fn iris_is_listed_as_there_for_the_shaders() {
        let iris = || lock(vec![entry(Kind::Mod, IRIS_PROJECT, "Iris Shaders", "iris.jar"), entry(Kind::Mod, "sod", "Sodium", "sodium.jar")]);
        let (harness, _) = content(|app| {
            current(app).extra_shaders = vec!["s1".into()];
            app.model.lock = Some(iris());
        });
        text(&harness, "1.0 · usado pelos shaders");
        text(&harness, "1.0 · usado por outro mod");
        assert_eq!(harness.query_all_by_label_contains("Excluir").count(), 0, "they would only come back");

        // Without shaders it is just a mod another mod brought in.
        let (harness, _) = content(|app| app.model.lock = Some(iris()));
        assert_eq!(count(&harness, "1.0 · usado por outro mod"), 2);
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
            app.instances_view = Inside(Content(Kind::Shader));
            current(app).extra_shaders = shaders;
            app.model.lock = Some(without);
        });
        assert!(harness.query_by_label_contains("O Iris ainda não tem versão para o Minecraft 1.21.11").is_some());
    }

    #[test]
    fn the_search_asks_for_the_kind_on_screen_and_adds_to_its_list() {
        let (mut harness, asked) = content(|app| {
            app.instances_view = Inside(Content(Kind::Shader));
            app.mods_view = View::Browse(Source::Modrinth);
        });
        assert!(
            matches!(&asked.borrow()[..], [Command::Search { source: Source::Modrinth, kind: Kind::Shader, query, offset: 0 }] if query.is_empty()),
            "the screen opens on the most downloaded shaders, asked for once"
        );
        assert!(harness.query_by_label_contains("Só aparecem shaders que têm versão").is_some());
        asked.borrow_mut().clear();

        let hits = [hit("s1", "Complementary", ModrinthProjectType::Shader), hit("s2", "BSL", ModrinthProjectType::Shader)];
        let result = ModrinthSearchResult { hits: hits.into(), offset: 0, limit: 20, total_hits: 2 };
        let app = app(&mut harness);
        current(app).extra_shaders = vec!["s2".into()];
        // A late answer about mods is not what this screen is showing.
        app.model.apply(Event::SearchResults { source: Source::Modrinth, kind: Kind::Mod, query: String::new(), offset: 0, result: result.clone() });
        assert!(app.model.search.hits.is_empty());
        app.model.apply(Event::SearchResults { source: Source::Modrinth, kind: Kind::Shader, query: String::new(), offset: 0, result });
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
            app.mods_view = View::Browse(Source::Modrinth);
            app.search_text = "sodium".into();
            app.model.begin_search(Source::Modrinth, Kind::Mod, "sodium");
        });
        assert!(asked.borrow().is_empty(), "a search already on its way is not asked for again");

        app(&mut harness).instances_view = Inside(Content(Kind::Resourcepack));
        harness.run_steps(2);
        assert!(app(&mut harness).search_text.is_empty());
        assert!(matches!(&asked.borrow()[..], [Command::Search { source: Source::Modrinth, kind: Kind::Resourcepack, query, offset: 0 }] if query.is_empty()));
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
        // and the spacing 10, so a name after a 40 px icon starts 70 px in, whichever the list.
        for (view, title, edge, room) in [(View::Browse(Source::Modrinth), "Complementary", "Só aparecem mods", 62.0), (View::Installed, "Minimapa", "1 mod", 62.0)] {
            let (mut harness, _) = content(|app| {
                app.mods_view = view;
                current(app).extra_mods = vec!["m1".into()];
                app.model.lock = Some(lock(vec![entry(Kind::Mod, "m1", "Minimapa", "map.jar")]));
                app.model.begin_search(Source::Modrinth, Kind::Mod, "");
                let result = ModrinthSearchResult { hits: [hit("s1", "Complementary", ModrinthProjectType::Mod)].into(), offset: 0, limit: 20, total_hits: 1 };
                app.model.apply(Event::SearchResults { source: Source::Modrinth, kind: Kind::Mod, query: String::new(), offset: 0, result });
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
            app.mods_view = View::Browse(Source::Modrinth);
            app.model.begin_search(Source::Modrinth, Kind::Mod, "");
            let mut long = hit("s1", "Complementary", ModrinthProjectType::Mod);
            long.description = Some("uma descrição comprida ".repeat(20).into());
            let result = ModrinthSearchResult { hits: [long, hit("s2", "BSL", ModrinthProjectType::Mod)].into(), offset: 0, limit: 20, total_hits: 2 };
            app.model.apply(Event::SearchResults { source: Source::Modrinth, kind: Kind::Mod, query: String::new(), offset: 0, result });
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
            app.tab = Tab::Instances;
            app.instances_view = Inside(Content(Kind::Mod));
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
            app.mods_view = View::Browse(Source::Modrinth);
            app.model.begin_search(Source::Modrinth, Kind::Mod, "");
            // As long as Modrinth lets a title and a user name be.
            let mut long = hit("s1", &"T".repeat(64), ModrinthProjectType::Mod);
            long.author = "a".repeat(39).into();
            let result = ModrinthSearchResult { hits: [long, hit("s2", "Sodium", ModrinthProjectType::Mod)].into(), offset: 0, limit: 20, total_hits: 2 };
            app.model.apply(Event::SearchResults { source: Source::Modrinth, kind: Kind::Mod, query: String::new(), offset: 0, result });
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
            app.instances_view = Inside(Content(Kind::Resourcepack));
            current(app).extra_resourcepacks = vec!["r1".into(), "r2".into()];
            let mut installed = lock(vec![entry(Kind::Resourcepack, "r2", "Faithful 64x", "faithful.zip")]);
            installed.conflicts = vec![entry(Kind::Resourcepack, "r1", "Um pacote de texturas", "pacote.zip")];
            app.model.lock = Some(installed);
        });
        let detail = harness.query_by_label_contains("já existe um arquivo seu").expect("the conflict").rect();
        let buttons: Vec<egui::Rect> = harness.get_all_by_label_contains("Excluir").map(|node| node.rect()).collect();
        assert_eq!(buttons.len(), 2);
        for button in &buttons {
            assert!(button.right() <= CARD_RIGHT, "the button ends at {}", button.right());
        }
        assert!(detail.right() <= buttons[0].left(), "the detail ends at {}, the button starts at {}", detail.right(), buttons[0].left());
    }

    #[test]
    fn a_row_has_the_version_under_the_name_and_its_controls_in_the_middle() {
        let (harness, _) = content(|app| {
            current(app).extra_mods = vec!["m1".into()];
            app.model.lock = Some(lock(vec![entry(Kind::Mod, "m1", "Minimapa", "map.jar")]));
        });
        let (name, version) = (text(&harness, "Minimapa").rect(), text(&harness, "1.0").rect());
        let (switch, bin) = (harness.get_by_role_and_label(Role::Switch, "Usar Minimapa").rect(), button(&harness, "Excluir Minimapa").rect());
        assert_eq!(version.left(), name.left());
        assert!(version.top() >= name.bottom());
        assert!((switch.center().y - bin.center().y).abs() <= 1.0, "{switch:?} {bin:?}");
        assert!((name.top()..version.bottom()).contains(&bin.center().y));
        assert!(version.right() < switch.left() && switch.right() <= bin.left());
    }

    #[test]
    fn a_mod_of_the_pack_can_be_turned_off_and_deleted_like_any_other() {
        let (mut harness, asked) = content(|app| {
            let pack = LockEntry { from_pack: true, ..entry(Kind::Mod, "v1", "Simple Voice Chat", "voz.jar") };
            app.model.lock = Some(lock(vec![pack]));
        });
        harness.get_by_role_and_label(Role::Switch, "Usar Simple Voice Chat").click();
        harness.run_steps(2);
        assert!(matches!(&asked.borrow()[..], [Command::SetEnabled { project, enabled: false }] if project == "v1"), "{:?}", asked.borrow());
        asked.borrow_mut().clear();

        button(&harness, "Excluir Simple Voice Chat").click();
        harness.run_steps(2);
        assert!(matches!(&asked.borrow()[..], [Command::Remove { kind: Kind::Mod, project }] if project == "v1"));
        asked.borrow_mut().clear();

        let app = app(&mut harness);
        current(app).removed_mods = vec!["v1".into()];
        app.model.lock = Some(lock(vec![]));
        harness.run_steps(2);
        button(&harness, "Trazer de volta").click();
        harness.run_steps(2);
        assert!(matches!(&asked.borrow()[..], [Command::RestoreMods]));
    }

    fn own(filename: &str, title: &str, disabled: bool) -> LocalFile {
        LocalFile { kind: Kind::Mod, filename: filename.into(), title: title.into(), version: "2.0".into(), disabled, icon: None }
    }

    #[test]
    fn a_file_of_the_players_is_deleted_only_after_a_second_click() {
        let (mut harness, asked) = content(|app| app.model.files = vec![own("mapa.jar", "Mapa", false), own("zoom.jar", "Zoom", true)]);
        text(&harness, "2.0 · mapa.jar");
        harness.get_by_role_and_label(Role::Switch, "Usar Zoom").click();
        harness.run_steps(2);
        assert!(matches!(&asked.borrow()[..], [Command::SetFileEnabled { kind: Kind::Mod, filename, enabled: true }] if filename == "zoom.jar"));
        asked.borrow_mut().clear();

        button(&harness, "Excluir Mapa").click();
        harness.run_steps(2);
        text(&harness, "Apagar este arquivo? Não dá para desfazer.");
        assert!(asked.borrow().is_empty());
        text(&harness, "Zoom").click();
        harness.run_steps(2);
        assert_eq!(count(&harness, "Excluir"), 0, "a click elsewhere is a no");

        button(&harness, "Excluir Mapa").click();
        harness.run_steps(2);
        button(&harness, "Excluir").click();
        harness.run_steps(2);
        assert!(matches!(&asked.borrow()[..], [Command::DeleteFile { kind: Kind::Mod, filename, disabled: false }] if filename == "mapa.jar"));
    }

    #[test]
    fn curseforge_is_searched_with_the_same_words_when_there_is_a_key() {
        let (mut harness, asked) = content(|app| {
            app.curseforge = false;
            app.mods_view = View::Browse(Source::CurseForge);
        });
        assert!(harness.query_by_label_contains("precisa da chave").is_some());
        assert!(asked.borrow().is_empty());

        let shown = app(&mut harness);
        shown.curseforge = true;
        shown.search_text = "mapa".into();
        harness.run_steps(2);
        assert!(matches!(&asked.borrow()[..], [Command::Search { source: Source::CurseForge, kind: Kind::Mod, query, offset: 0 }] if query == "mapa"));

        let mut held = hit("curseforge:1", "Preso", ModrinthProjectType::Mod);
        held.page_only = Some("https://www.curseforge.com/x".into());
        let hits = [held, hit("curseforge:2", "Sodium", ModrinthProjectType::Mod), hit("curseforge:3", "Livre", ModrinthProjectType::Mod)];
        let shown = app(&mut harness);
        shown.model.lock = Some(lock(vec![entry(Kind::Mod, "m1", "Sodium", "sodium.jar")]));
        let result = ModrinthSearchResult { hits: hits.into(), offset: 0, limit: 20, total_hits: 3 };
        shown.model.apply(Event::SearchResults { source: Source::CurseForge, kind: Kind::Mod, query: "mapa".into(), offset: 0, result });
        harness.run_steps(2);
        assert_eq!((count(&harness, "Abrir site"), count(&harness, "já está no jogo"), count(&harness, "Adicionar")), (1, 1, 1));
    }
}
