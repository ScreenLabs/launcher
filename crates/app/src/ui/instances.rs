//! The instances: the list of them, the window that makes a new one and,
//! inside one, what it holds.

use std::path::Path;

use chrono::{DateTime, Utc};
use eframe::egui::{self, Align, Layout, Margin, Stroke};
use launcher::{
    backend::Command,
    instances::{self, Instance, Listed, NameError},
    launch,
    loader::Loader,
    mods::Kind,
    mrpack,
    share::{self, ICON_FILE},
};

use super::{App, Picked, Tab, heading, model::ago, mods, picture, play, progress, segmented, segmented_width, tag};
use crate::theme;

const MODAL_WIDTH: f32 = 340.0;
const SNAPSHOTS: &str = "Mostrar snapshots";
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
    Quickplay,
    Content(Kind),
    Worlds,
    /// What its game is writing.
    Log,
    Settings,
}

/// What is typed in a field of an instance's settings.
#[derive(Default)]
pub struct Typed {
    /// The instance the text is for: another one starts with its own name.
    pub instance: String,
    pub text: String,
}

impl Typed {
    /// The field of `instance`, which starts with what it has now.
    fn of(&mut self, instance: &Instance, now: &str) -> &mut String {
        if self.instance != instance.id {
            *self = Typed { instance: instance.id.clone(), text: now.to_string() };
        }
        &mut self.text
    }
}

/// What is chosen in the window that exports an instance.
pub struct Export {
    pub instance: String,
    pub parts: Vec<share::Part>,
}

/// What is typed in the window that makes an instance.
pub struct NewInstance {
    pub name: String,
    pub minecraft: String,
    pub loader: Loader,
    /// The player chose that version. Until then it follows the newest
    /// release, which may only be known once the list arrives.
    pub picked: bool,
    /// The snapshots are listed too.
    pub snapshots: bool,
    /// The name field takes the focus the next time it is drawn.
    pub focus: bool,
}

impl NewInstance {
    pub(super) fn new(app: &App) -> Self {
        Self { name: String::new(), minecraft: newest(app), loader: Loader::default(), picked: false, snapshots: false, focus: true }
    }
}

/// The newest release an instance can be made for; nothing while the list of versions is not known.
fn newest(app: &App) -> String {
    let release = app.model.versions.iter().find(|offered| !offered.snapshot);
    release.map(|offered| offered.minecraft.clone()).unwrap_or_default()
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    for command in screen(app, ui) {
        app.backend.send(command);
    }
}

/// Opens the window that makes an instance. The versions to choose from come
/// back as the command that asks for them.
pub(super) fn open_new(app: &mut App) -> Option<Command> {
    app.new_instance = Some(NewInstance::new(app));
    app.network.then_some(Command::LoadVersions)
}

/// The window that makes an instance, over whatever screen is showing.
pub fn new_modal(app: &mut App, ui: &egui::Ui) {
    let Some(command) = new_window(app, ui) else {
        return;
    };
    let preload = match &command {
        Command::CreateInstance { minecraft, loader, .. } if app.network => Some(Command::PreloadGame { minecraft: minecraft.clone(), loader: *loader }),
        _ => None,
    };
    app.backend.send(command);
    if let Some(preload) = preload {
        app.backend.send(preload);
    }
}

/// The window that asks before an instance is deleted, over whatever screen is showing.
pub fn delete_modal(app: &mut App, ui: &egui::Ui) {
    if let Some(command) = delete_window(app, ui) {
        app.backend.send(command);
    }
}

/// The window that chooses what of an instance goes to a file, over whatever screen is showing.
pub fn export_modal(app: &mut App, ui: &egui::Ui) {
    if let Some((instance, parts)) = export_window(app, ui) {
        let name = app.model.instances.iter().find(|listed| listed.instance.id == instance).map_or(instance.as_str(), |listed| listed.instance.name.as_str());
        let name = export_name(name);
        app.pick_target("Exportar instância", &name, share::EXTENSION, move |to| Picked::Send(Command::ExportInstance { id: instance, parts, to }));
    }
}

/// What the file of an exported instance is called, with no extension.
fn export_name(instance: &str) -> String {
    format!("pericles-o-launcher-{}", file_name(instance).split_whitespace().collect::<Vec<_>>().join("-"))
}

/// `name` without what no system takes in the name of a file.
pub(super) fn file_name(name: &str) -> String {
    name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-")
}

fn pick_import(app: &mut App) {
    app.pick("Importar instância ou modpack", &[share::EXTENSION, mrpack::EXTENSION], |mut paths| Picked::Send(Command::ImportInstance(paths.remove(0))));
}

/// Draws the screen. What the player asked for comes back instead of being
/// sent, so the screen can be drawn with nothing behind it.
pub(super) fn screen(app: &mut App, ui: &mut egui::Ui) -> Vec<Command> {
    let mut asked = Vec::new();
    match app.instances_view {
        View::List => list(app, ui, &mut asked),
        View::Inside(part) => inside(app, ui, part, &mut asked),
    }
    asked
}

fn list(app: &mut App, ui: &mut egui::Ui, asked: &mut Vec<Command>) {
    let (mut new, mut import) = (false, false);
    heading(ui, "Instâncias", "Cada uma com a própria versão, mods, mundos e opções.", |ui| {
        new = ui.add(theme::primary_button("Nova instância")).clicked();
        import = ui.add_enabled(!app.model.preparing, egui::Button::new("Importar")).on_hover_text(IMPORT_HINT).clicked();
    });
    if import {
        pick_import(app);
    }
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
                ui.label(theme::muted("Nenhuma instância ainda. Crie a primeira em Nova instância.", 14.0));
            }
            for (index, listed) in app.model.instances.iter().enumerate() {
                if index > 0 {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(6.0);
                }
                if row(app, ui, listed, now) {
                    open = Some(listed.instance.id.clone());
                }
            }
        });
        ui.add_space(14.0);
    });

    if new {
        asked.extend(open_new(app));
    }
    if let Some(id) = open {
        asked.extend(self::open(app, id));
    }
}

pub(super) fn open(app: &mut App, id: String) -> Option<Command> {
    app.tab = Tab::Instances;
    app.mods_view = mods::View::Installed;
    app.instances_view = View::Inside(Part::Quickplay);
    app.quickplay = Default::default();
    if app.model.selected.as_ref() == Some(&id) {
        return None;
    }
    // Show the opened instance while the backend confirms the selection.
    app.model.selected = Some(id.clone());
    Some(Command::SelectInstance(id))
}

/// One instance: its picture, its name with what is true of it right now,
/// and a line of detail; "Abrir" at the far end. True when that was clicked.
fn row(app: &App, ui: &mut egui::Ui, listed: &Listed, now: DateTime<Utc>) -> bool {
    let instance = &listed.instance;
    let mut tags = Vec::new();
    if app.model.selected.as_deref() == Some(instance.id.as_str()) {
        tags.push(("selecionada", theme::PRIMARY));
    }
    if app.model.games.iter().any(|game| game.instance == instance.id) {
        tags.push(("aberta", theme::GOOD));
    }

    let mut open = false;
    ui.horizontal(|ui| {
        ui.set_min_height(ROW_ICON + 8.0);
        picture(ui, ROW_ICON, Some(icon(app, &instance.id)), &instance.name);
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
    let mut parts = vec![instance.runs()];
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

/// The parts of an opened instance, as its row of choices names them.
const PARTS: [(Part, &str); 7] = [
    (Part::Quickplay, "Jogo rápido"),
    (Part::Content(Kind::Mod), "Mods"),
    (Part::Content(Kind::Resourcepack), "Texturas"),
    (Part::Content(Kind::Shader), "Shaders"),
    (Part::Worlds, "Mundos"),
    (Part::Log, "Log ao vivo"),
    (Part::Settings, "Ajustes"),
];

pub(super) fn duration(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min {:02} s", seconds / 60, seconds % 60),
        _ => format!("{} h {:02} min", seconds / 3600, seconds / 60 % 60),
    }
}

fn playtime(app: &App, ui: &mut egui::Ui, instance: &Instance) {
    let mut active = 0;
    let mut elapsed = 0;
    for game in app.model.games.iter().filter(|game| game.instance == instance.id) {
        active += 1;
        elapsed += game.started.elapsed().as_secs();
    }
    if active > 0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
    }
    ui.horizontal(|ui| {
        let title = if active > 1 { "Sessões ativas" } else { "Sessão atual" };
        for (label, value) in [(title, elapsed), ("Tempo total", instance.playtime_secs.saturating_add(elapsed))] {
            theme::card().inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
                let size = egui::vec2(186.0, 24.0);
                ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                    ui.set_width(size.x);
                    ui.label(theme::muted(label, 14.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(theme::bold(duration(value), 14.0));
                    });
                });
            });
        }
    });
    ui.add_space(8.0);
}

/// Goes to the log of the selected instance, where a game that was just
/// asked for shows its preparation and then what it writes.
pub(super) fn show_log(app: &mut App) {
    app.tab = Tab::Instances;
    app.instances_view = View::Inside(Part::Log);
}

/// The "Jogar" beside the name of an instance, and how far from it.
const PLAY: egui::Vec2 = egui::vec2(110.0, 44.0);
const PLAY_GAP: f32 = 28.0;

/// The selected instance, opened: the way back, its name with "Jogar"
/// beside it, and one of its parts.
fn inside(app: &mut App, ui: &mut egui::Ui, part: Part, asked: &mut Vec<Command>) {
    let Some(instance) = app.model.current().cloned() else {
        app.instances_view = View::List;
        return list(app, ui, asked);
    };
    if ui.add(egui::Button::new(theme::muted("‹ Instâncias", 13.5)).frame(false)).clicked() {
        app.instances_view = View::List;
    }
    ui.add_space(6.0);
    let mut play = false;
    ui.horizontal(|ui| {
        // A long name is cut, so the button never leaves the window.
        let room = ui.available_width() - PLAY.x - PLAY_GAP;
        ui.vertical(|ui| {
            ui.set_max_width(room);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add(egui::Label::new(theme::bold(&instance.name, 36.0)).truncate());
            ui.label(theme::muted(instance.runs(), 15.0));
        });
        ui.add_space(PLAY_GAP - ui.spacing().item_spacing.x);
        play = ui.add(theme::primary_button("Jogar").min_size(PLAY).corner_radius(12)).clicked();
    });
    ui.add_space(14.0);
    if play {
        let command = play::play_command(app);
        if command.is_some() || app.model.games.iter().any(|game| game.instance == instance.id) {
            show_log(app);
        } else {
            // The Play screen says what is missing to play.
            app.tab = Tab::Play;
        }
        asked.extend(command);
    }

    // Where the content is shown, the choice between the installed and the
    // search goes at the end of the same line when the window has the room
    // for both, and on a line of its own when it does not.
    let switch = match part {
        Part::Content(kind) => Some(kind).filter(|kind| mods::takes(instance.loader, *kind)),
        Part::Quickplay | Part::Worlds | Part::Log | Part::Settings => None,
    };
    let padding = ui.spacing().button_padding.x;
    // Seven of them have to fit the smallest window.
    ui.spacing_mut().button_padding.x = 8.0;
    let both = |app: &App, kind| segmented_width(ui, &PARTS) + ui.spacing().item_spacing.x + segmented_width(ui, &mods::views(app, kind));
    let one_line = switch.is_some_and(|kind| ui.available_width() >= both(app, kind));
    let mut chosen = part;
    ui.horizontal(|ui| {
        segmented(ui, &mut chosen, &PARTS);
        if let Some(kind) = switch.filter(|_| one_line) {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| mods::view_switch(app, ui, kind));
        }
    });
    if let Some(kind) = switch.filter(|_| !one_line) {
        ui.add_space(6.0);
        ui.horizontal(|ui| mods::view_switch(app, ui, kind));
    }
    ui.spacing_mut().button_padding.x = padding;
    ui.add_space(16.0);
    if chosen != part {
        app.instances_view = View::Inside(chosen);
        if chosen == Part::Quickplay {
            app.quickplay = Default::default();
        } else if chosen == Part::Worlds {
            asked.push(Command::LoadWorlds(instance.id.clone()));
        }
    }

    match part {
        Part::Quickplay => {
            playtime(app, ui, &instance);
            super::quickplay::show(app, ui, &instance, asked);
        },
        Part::Content(kind) => asked.extend(mods::content(app, ui, kind)),
        Part::Worlds => worlds(app, ui, &instance),
        Part::Log => super::logs::live(app, ui, &instance, asked),
        Part::Settings => settings(app, ui, &instance, asked),
    }
}

/// The instance's worlds and screenshots, as the backend last listed them.
/// They are only shown: the folders open in the system's file manager.
fn worlds(app: &mut App, ui: &mut egui::Ui, instance: &Instance) {
    let folder = app.dirs.instance(&instance.id);
    let mut open = None;
    egui::ScrollArea::vertical().id_salt("mundos").auto_shrink(false).show(ui, |ui| {
        // An answer about another instance says nothing about this one.
        let listed = app.model.worlds.as_ref().filter(|worlds| worlds.instance == instance.id);
        section(
            ui,
            "Mundos",
            "Os mundos desta instância, o mexido por último primeiro.",
            |ui| {
                if ui.button("Abrir pasta dos mundos").clicked() {
                    open = Some(folder.join("saves"));
                }
            },
            |ui| {
                let Some(listed) = listed else {
                    ui.spinner();
                    return;
                };
                ui.add_space(6.0);
                if listed.worlds.is_empty() {
                    ui.label(theme::muted(NO_WORLDS, 14.0));
                }
                for (index, world) in listed.worlds.iter().enumerate() {
                    if index > 0 {
                        ui.separator();
                    }
                    let touched = world.modified.map(|modified| format!("mexido {}", ago(modified.elapsed().unwrap_or_default())));
                    ui.horizontal(|ui| {
                        ui.set_min_height(26.0);
                        mods::name_line(ui, &world.name, touched.as_deref().unwrap_or_default(), |_| {});
                    });
                }
            },
        );
        ui.add_space(4.0);
        let screenshots = match listed.map(|listed| listed.screenshots) {
            None => String::new(),
            Some(0) => "Nenhuma captura de tela".to_string(),
            Some(1) => "1 captura de tela".to_string(),
            Some(many) => format!("{many} capturas de tela"),
        };
        section(
            ui,
            "Capturas de tela",
            &screenshots,
            |ui| {
                if ui.button("Abrir pasta").clicked() {
                    open = Some(folder.join("screenshots"));
                }
            },
            |_| {},
        );
        ui.add_space(14.0);
    });
    if let Some(folder) = open {
        open_folder(app, &folder);
    }
}

/// Shows a folder of an instance in the system's file manager. A folder
/// the game did not make yet is made first, so there is something to show.
pub(super) fn open_folder(app: &mut App, folder: &Path) {
    if let Err(error) = std::fs::create_dir_all(folder).and_then(|()| open::that(folder)) {
        app.model.error = Some(format!("Não consegui abrir a pasta: {error}"));
    }
}

pub(super) fn icon<'a>(app: &'a App, id: &str) -> &'a egui::TextureHandle {
    app.instance_icons.get(id).unwrap_or(&app.art.blocks[0].texture)
}

fn read_icon(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    const MAX_BYTES: u64 = 8 * 1024 * 1024;
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > MAX_BYTES as usize {
        return None;
    }
    launcher::icons::icon_from_image(&bytes)
}

pub(super) fn load_icon(app: &mut App, id: &str) {
    if let Some(pixels) = read_icon(&app.dirs.instance(id).join(ICON_FILE)) {
        // One of the launcher's own is known by its pixels.
        let texture = match app.art.blocks.iter().find(|block| block.pixels == pixels) {
            Some(block) => block.texture.clone(),
            None => {
                let image = egui::ColorImage::from_rgba_unmultiplied([launcher::icons::SIDE; 2], &pixels);
                app.ctx.load_texture(format!("instance-{id}"), image, egui::TextureOptions::LINEAR)
            },
        };
        app.instance_icons.insert(id.to_owned(), texture);
    }
}

/// Gives the instance the picture in `path`, or says why it does not serve.
pub(super) fn wear(app: &mut App, id: &str, path: &Path) {
    let pixels = read_icon(path).ok_or("Use uma imagem PNG, JPEG, WebP ou GIF de até 8 MB e 4096 × 4096 pixels.".to_string());
    if let Err(error) = pixels.and_then(|pixels| change_icon(app, id, Some(pixels))) {
        app.model.error = Some(format!("Não consegui trocar o ícone. {error}"));
    }
}

/// `None` goes back to the one every instance starts with.
fn change_icon(app: &mut App, id: &str, pixels: Option<Vec<u8>>) -> Result<(), String> {
    let folder = app.dirs.instance(id);
    let target = folder.join(ICON_FILE);
    if let Some(pixels) = pixels {
        let side = launcher::icons::SIDE as u32;
        let image = image::RgbaImage::from_raw(side, side, pixels).expect("fixed-size RGBA icon");
        let mut temp = tempfile::NamedTempFile::new_in(folder).map_err(|e| e.to_string())?;
        image.write_to(temp.as_file_mut(), image::ImageFormat::Png).map_err(|e| e.to_string())?;
        temp.persist(target).map_err(|e| e.to_string())?;
        load_icon(app, id);
    } else {
        std::fs::remove_file(target).or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }
        }).map_err(|e| e.to_string())?;
        app.instance_icons.remove(id);
    }
    Ok(())
}

fn icon_settings(app: &mut App, ui: &mut egui::Ui, id: &str) {
    let worn = icon(app, id).id();
    let mut own = false;
    let mut chosen = None;
    section(
        ui,
        "Ícone",
        "Escolha um destes ou use uma imagem sua. Dá para arrastar o arquivo para cá.",
        |ui| {
            own = ui.button("Escolher imagem…").clicked();
            picture(ui, ROW_ICON, Some(icon(app, id)), "");
        },
        |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for (index, block) in app.art.blocks.iter().enumerate() {
                    if block_choice(ui, block, block.texture.id() == worn) {
                        chosen = Some(index);
                    }
                }
            });
        },
    );
    if own {
        let instance = id.to_string();
        app.pick("Escolher ícone", &["png", "jpg", "jpeg", "webp", "gif"], |mut paths| Picked::Icon { instance, path: paths.remove(0) });
    }
    if let Some(index) = chosen {
        let pixels = (index > 0).then(|| app.art.blocks[index].pixels.clone());
        if let Err(error) = change_icon(app, id, pixels) {
            app.model.error = Some(format!("Não consegui trocar o ícone. {error}"));
        }
    }
    let dropped = ui.input(|input| input.raw.dropped_files.first().map(|file| file.path().to_owned()));
    if let Some(dropped) = dropped
        && ui.is_enabled()
        && !ui.ctx().memory(|m| m.top_modal_layer().is_some())
    {
        wear(app, id, &dropped);
    }
}

/// One of the launcher's own icons. True when it was clicked.
fn block_choice(ui: &mut egui::Ui, block: &theme::Block, worn: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(56.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, worn, block.name));
    let line = match (worn, response.hovered()) {
        (true, _) => theme::PRIMARY,
        (false, true) => theme::HAIRLINE_2,
        (false, false) => theme::HAIRLINE,
    };
    ui.painter().rect(rect.shrink(1.0), 12.0, theme::SURFACE_2, Stroke::new(if worn { 2.0 } else { 1.0 }, line), egui::StrokeKind::Inside);
    theme::paint_texture(ui, &block.texture, rect.shrink(7.0), 0);
    response.on_hover_text(block.name).clicked()
}

/// What can be changed in an instance, and the way to delete it.
fn settings(app: &mut App, ui: &mut egui::Ui, instance: &Instance, asked: &mut Vec<Command>) {
    if app.model.preparing {
        progress(ui, &app.model);
    }
    let folder = app.dirs.instance(&instance.id);
    let mut open = false;
    egui::ScrollArea::vertical().id_salt("ajustes-da-instancia").auto_shrink(false).show(ui, |ui| {
        rename(app, ui, instance, asked);
        ui.add_space(4.0);
        icon_settings(app, ui, &instance.id);
        ui.add_space(4.0);
        section(
            ui,
            "Versão do Minecraft",
            "Para outra versão, crie outra instância.",
            |ui| {
                ui.label(theme::bold(&instance.minecraft, 14.5));
            },
            |_| {},
        );
        ui.add_space(4.0);
        loader(app, ui, instance, asked);
        ui.add_space(4.0);
        memory(app, ui, instance, asked);
        ui.add_space(4.0);
        flags(app, ui, instance, asked);
        ui.add_space(4.0);
        export(app, ui, instance);
        ui.add_space(4.0);
        section(
            ui,
            "Pasta",
            "Mundos, texturas, capturas de tela e opções desta instância ficam aqui.",
            |ui| open = ui.button("Abrir pasta").clicked(),
            |ui| {
                let path = egui::RichText::new(folder.display().to_string()).monospace().color(theme::MUTED);
                ui.add(egui::Label::new(path).truncate());
            },
        );
        ui.add_space(4.0);
        delete(app, ui, instance);
        ui.add_space(14.0);
    });
    if open {
        open_folder(app, &folder);
    }
}

/// The name field. Enter counts as "Renomear", which is there to be used
/// when the name changed and serves.
fn rename(app: &mut App, ui: &mut egui::Ui, instance: &Instance, asked: &mut Vec<Command>) {
    let others: Vec<Instance> = app.model.instances.iter().map(|listed| listed.instance.clone()).collect();
    let name = instances::check_name(app.rename.of(instance, &instance.name), &others, Some(&instance.id));
    let changed = name.as_ref().is_ok_and(|name| *name != instance.name);
    let (mut clicked, mut entered) = (false, false);
    section(
        ui,
        "Nome",
        "Como a instância aparece no launcher. A pasta dela continua a mesma.",
        |ui| clicked = ui.add_enabled(changed, egui::Button::new("Renomear")).clicked(),
        |ui| {
            let field = egui::TextEdit::singleline(&mut app.rename.text).margin(Margin::symmetric(12, 8)).desired_width(f32::INFINITY);
            let field = ui.add(field);
            entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            match &name {
                Ok(_) | Err(NameError::Empty) => {},
                Err(reason) => {
                    ui.label(theme::text(reason.to_string(), 13.0).color(theme::BAD));
                },
            }
        },
    );
    if let Ok(name) = name
        && changed
        && (clicked || entered)
    {
        asked.push(Command::RenameInstance { id: instance.id.clone(), name });
    }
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

/// The choice between the loaders, called what it is even when closed.
fn loader_choice(ui: &mut egui::Ui, id: &str, width: f32, loader: &mut Loader) {
    egui::ComboBox::from_id_salt(id).width(width).selected_text(format!("Modloader: {}", loader.name())).show_ui(ui, |ui| {
        for choice in Loader::ALL {
            ui.selectable_value(loader, choice, choice.name());
        }
    });
}

/// What loads the mods. Another choice is taken at once: the backend swaps
/// the mods, and what the player had asked for stays on the list.
fn loader(app: &App, ui: &mut egui::Ui, instance: &Instance, asked: &mut Vec<Command>) {
    let idle = app.model.idle();
    let detail = match idle {
        true => "Ao trocar, os mods vão para a versão feita para ele. O que não tiver fica de fora.",
        false => "Feche os jogos e espere o launcher terminar para trocar.",
    };
    let mut chosen = instance.loader;
    section(ui, "Modloader", detail, |ui| { ui.add_enabled_ui(idle, |ui| loader_choice(ui, "modloader", 180.0, &mut chosen)); }, |_| {});
    if chosen != instance.loader {
        asked.push(Command::SetInstanceLoader { id: instance.id.clone(), loader: chosen });
    }
}

/// Java options of the player's own. Enter counts as "Salvar".
fn flags(app: &mut App, ui: &mut egui::Ui, instance: &Instance, asked: &mut Vec<Command>) {
    let text = app.flags.of(instance, &instance.jvm_args);
    let checked = launch::split_flags(text);
    let changed = checked.is_ok() && text.trim() != instance.jvm_args;
    let (mut clicked, mut entered) = (false, false);
    section(
        ui,
        "Flags da JVM",
        "Opções extras do Java, para quem sabe o que está fazendo.",
        |ui| clicked = ui.add_enabled(changed, egui::Button::new("Salvar")).clicked(),
        |ui| {
            let field = egui::TextEdit::singleline(text).hint_text(FLAGS_HINT).font(egui::TextStyle::Monospace);
            let field = ui.add(field.margin(Margin::symmetric(12, 8)).desired_width(f32::INFINITY));
            entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if let Err(reason) = &checked {
                ui.add(egui::Label::new(theme::text(reason.to_string(), 13.0).color(theme::BAD)).wrap());
            }
        },
    );
    if changed && (clicked || entered) {
        asked.push(Command::SetInstanceFlags { id: instance.id.clone(), jvm_args: text.trim().to_string() });
    }
}

const FLAGS_HINT: &str = "-XX:+UseZGC -Xms2G";
const IMPORT_HINT: &str = "Um .zip exportado pelo Péricles ou um modpack .mrpack do Modrinth. Importe só de quem você confia: mods são programas.";

/// The way to the window that exports the instance, and where the last one went.
fn export(app: &mut App, ui: &mut egui::Ui, instance: &Instance) {
    let reason = kept_because(app, instance);
    let (mut ask, mut show) = (false, None);
    section(
        ui,
        "Exportar instância",
        reason.unwrap_or("Gera um arquivo para outra pessoa importar no launcher dela."),
        |ui| ask = ui.add_enabled(reason.is_none(), egui::Button::new("Exportar…")).clicked(),
        |ui| {
            if let Some((_, to)) = app.model.exported.as_ref().filter(|(id, _)| *id == instance.id) {
                ui.add_space(6.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Mostrar arquivo").clicked() {
                        show = to.parent().map(Path::to_path_buf);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(theme::text(format!("Exportada para {}", to.display()), 13.0).color(theme::GOOD)).truncate());
                    });
                });
            }
        },
    );
    if let Some(folder) = show {
        open_folder(app, &folder);
    }
    if ask {
        // Worlds are big and personal: they go when the player says so.
        let parts = share::Part::ALL.into_iter().filter(|part| *part != share::Part::Worlds).collect();
        app.exporting = Some(Export { instance: instance.id.clone(), parts });
    }
}

/// The parts of an instance, as the window that exports it calls them.
fn part_words(part: share::Part) -> (&'static str, &'static str) {
    match part {
        share::Part::Mods => ("Mods", "Os que você adicionou, do site ou do computador"),
        share::Part::Resourcepacks => ("Texturas", "Os pacotes de recursos"),
        share::Part::Shaders => ("Shaders", "Os shaders e os ajustes deles"),
        share::Part::Worlds => ("Mundos", "Todos os mundos desta instância"),
        share::Part::Servers => ("Servidores", "A sua lista de servidores"),
        share::Part::Options => ("Opções", "Teclas, vídeo, som e configurações dos mods"),
    }
}

/// Draws the window that exports an instance, when it is open. What was
/// chosen comes back when the player goes on to where to save it.
fn export_window(app: &mut App, ui: &egui::Ui) -> Option<(String, Vec<share::Part>)> {
    let mut form = app.exporting.take()?;
    let name = app.model.instances.iter().find(|listed| listed.instance.id == form.instance).map(|listed| listed.instance.name.clone())?;
    let frame = egui::Frame::popup(ui.style()).inner_margin(Margin::same(22)).corner_radius(18);
    let (mut go, mut close) = (false, false);
    let modal = egui::Modal::new(egui::Id::unique("export-instance")).frame(frame).show(ui.ctx(), |ui| {
        ui.set_width(MODAL_WIDTH);
        ui.add(egui::Label::new(theme::bold(format!("Exportar {name}"), 20.0)).wrap());
        ui.label(theme::muted("Escolha o que vai junto.", 13.5));
        ui.add_space(10.0);
        for part in share::Part::ALL {
            let (title, detail) = part_words(part);
            let mut on = form.parts.contains(&part);
            ui.horizontal(|ui| {
                ui.set_min_height(38.0);
                play::toggle(ui, &mut on, title);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(theme::bold(title, 14.0));
                    ui.label(theme::muted(detail, 12.5));
                });
            });
            form.parts.retain(|chosen| *chosen != part);
            if on {
                form.parts.push(part);
            }
        }
        ui.add_space(6.0);
        ui.add(egui::Label::new(theme::muted("A versão, o modloader e o ícone sempre vão. Memória, flags e tempo de jogo ficam só com você.", 12.5)).wrap());
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            go = ui.add(theme::primary_button("Escolher onde salvar")).clicked();
            close = ui.add(egui::Button::new(theme::muted("Cancelar", 14.0)).frame(false)).clicked();
        });
    });
    if go {
        return Some((form.instance, form.parts));
    }
    if !close && !modal.should_close() {
        app.exporting = Some(form);
    }
    None
}

/// The instance's own memory: the switch leaves it with the default,
/// and off shows a slider of its own. The backend is told when the switch
/// turns and when the slider is let go.
fn memory(app: &mut App, ui: &mut egui::Ui, instance: &Instance, asked: &mut Vec<Command>) {
    let mut shared = instance.memory_mb.is_none();
    let mut own = instance.memory_mb.unwrap_or(app.model.config.memory_mb);
    let default = format!("Usar o padrão ({} MB)", app.model.config.memory_mb);
    let mut let_go = false;
    section(
        ui,
        "Memória",
        "O quanto de memória o Minecraft pode usar nesta instância.",
        |ui| {
            play::toggle(ui, &mut shared, &default);
            ui.label(theme::muted(&default, 13.5));
        },
        |ui| {
            if instance.memory_mb.is_none() {
                return;
            }
            ui.spacing_mut().slider_width = (ui.available_width() - 110.0).max(120.0);
            let response = ui.add(egui::Slider::new(&mut own, instances::MEMORY_MB).step_by(512.0).suffix(" MB"));
            let_go = response.drag_stopped() || (response.changed() && !response.dragged());
        },
    );

    let wanted = (!shared).then_some(own);
    let turned = shared != instance.memory_mb.is_none();
    // The window's copy follows at once: the slider is drawn from it.
    if wanted != instance.memory_mb
        && let Some(current) = app.model.current_mut()
    {
        current.memory_mb = wanted;
    }
    if turned || let_go {
        asked.push(Command::SetInstanceMemory { id: instance.id.clone(), memory_mb: wanted });
    }
}

/// The way to the window that deletes the instance, with the reason in
/// place of the explanation while it cannot be deleted.
fn delete(app: &mut App, ui: &mut egui::Ui, instance: &Instance) {
    let reason = kept_because(app, instance);
    let mut ask = false;
    section(
        ui,
        "Apagar instância",
        reason.unwrap_or("Apaga a pasta inteira: mundos, opções e mods."),
        |ui| ask = ui.add_enabled(reason.is_none(), danger_button("Apagar…")).clicked(),
        |_| {},
    );
    if ask {
        app.deleting = Some(instance.id.clone());
    }
}

/// Why this instance cannot be deleted right now, when it cannot. The
/// backend refuses the same cases; here the player is told before asking.
fn kept_because(app: &App, instance: &Instance) -> Option<&'static str> {
    if app.model.games.iter().any(|game| game.instance == instance.id) {
        return Some("Feche o jogo desta instância primeiro.");
    }
    if app.model.preparing {
        return Some("Espere o launcher terminar o que está fazendo.");
    }
    None
}

/// A button for what cannot be undone.
pub(super) fn danger_button(label: &str) -> egui::Button<'static> {
    let outline = Stroke::new(1.0, theme::faded(theme::BAD, 110));
    egui::Button::new(theme::bold(label, 14.0).color(theme::BAD)).fill(theme::faded(theme::BAD, 26)).stroke(outline)
}

/// Draws the window that asks before an instance is deleted, when it is
/// open: what goes away with it, by name and by number. "Apagar instância"
/// comes back as the command to send; "Cancelar", Esc or a click outside
/// close it with nothing done.
fn delete_window(app: &mut App, ui: &egui::Ui) -> Option<Command> {
    let id = app.deleting.clone()?;
    let Some(listed) = app.model.instances.iter().find(|listed| listed.instance.id == id) else {
        // It went away while the window was open: nothing left to ask about.
        app.deleting = None;
        return None;
    };
    let frame = egui::Frame::popup(ui.style()).inner_margin(Margin::same(22)).corner_radius(18);
    let (mut delete, mut close) = (false, false);
    let modal = egui::Modal::new(egui::Id::unique("delete-instance")).frame(frame).show(ui.ctx(), |ui| {
        ui.set_width(MODAL_WIDTH);
        ui.add(egui::Label::new(theme::bold(format!("Apagar {}?", listed.instance.name), 20.0)).wrap());
        ui.add(egui::Label::new(theme::muted(what_is_lost(listed.worlds), 13.5)).wrap());
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            delete = ui.add(danger_button("Apagar instância")).clicked();
            close = ui.add(egui::Button::new(theme::muted("Cancelar", 14.0)).frame(false)).clicked();
        });
    });

    if delete {
        app.deleting = None;
        app.instances_view = View::List;
        return Some(Command::DeleteInstance(id));
    }
    if close || modal.should_close() {
        app.deleting = None;
    }
    None
}

/// What goes away with an instance that has this many worlds.
fn what_is_lost(worlds: usize) -> String {
    match worlds {
        0 => "As opções e os mods desta instância são apagados e não voltam.".to_string(),
        1 => "O mundo, as opções e os mods desta instância são apagados e não voltam.".to_string(),
        many => format!("Os {many} mundos, as opções e os mods desta instância são apagados e não voltam."),
    }
}

pub(super) const NO_WORLDS: &str = "Nenhum mundo ainda. Os mundos que você criar no jogo aparecem aqui.";

/// Draws the window that makes an instance, when it is open: a name, which
/// is the Minecraft version when nothing is typed, and that version. Enter
/// counts as "Criar", which comes back as the command to send. While no
/// version is known there is nothing to create, only a way to ask again. "Importar" goes for a file someone exported instead.
/// "Cancelar", Esc or a click outside close it with nothing done.
fn new_window(app: &mut App, ui: &egui::Ui) -> Option<Command> {
    let mut form = app.new_instance.take()?;
    if !form.picked {
        form.minecraft = newest(app);
    }
    let focus = std::mem::take(&mut form.focus);
    let others: Vec<Instance> = app.model.instances.iter().map(|listed| listed.instance.clone()).collect();
    let frame = egui::Frame::popup(ui.style()).inner_margin(Margin::same(22)).corner_radius(18);
    let mut create = None;
    let (mut close, mut import, mut retry) = (false, false, false);

    let modal = egui::Modal::new(egui::Id::unique("new-instance")).frame(frame).show(ui.ctx(), |ui| {
        ui.set_width(MODAL_WIDTH);
        ui.label(theme::bold("Nova instância", 20.0));
        ui.add_space(12.0);

        ui.label(theme::bold("Nome (opcional)", 13.5));
        let field = egui::TextEdit::singleline(&mut form.name).hint_text(form.minecraft.as_str()).margin(Margin::symmetric(12, 8)).desired_width(f32::INFINITY);
        let field = ui.add(field);
        if focus {
            field.request_focus();
        }
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let unnamed = form.name.trim().is_empty();
        let name = instances::check_name(if unnamed { &form.minecraft } else { &form.name }, &others, None);
        let unknown = form.minecraft.is_empty();
        if let Err(reason) = &name
            && !(unnamed && unknown)
        {
            let reason = match reason {
                NameError::Taken if unnamed => format!("Já existe uma instância chamada {}. Escolha outro nome.", form.minecraft),
                reason => reason.to_string(),
            };
            ui.add(egui::Label::new(theme::text(reason, 13.0).color(theme::BAD)).wrap());
        }
        ui.add_space(10.0);

        ui.label(theme::bold("Versão do Minecraft", 13.5));
        if app.model.versions.is_empty() {
            ui.add(egui::Label::new(theme::muted("Buscando as versões do Minecraft. Se demorar, confira a internet.", 13.0)).wrap());
            retry = ui.button("Tentar de novo").clicked();
        } else {
            egui::ComboBox::from_id_salt("nova-versao").width(ui.available_width()).selected_text(form.minecraft.clone()).show_ui(ui, |ui| {
                for offered in app.model.versions.iter().filter(|offered| form.snapshots || !offered.snapshot) {
                    form.picked |= ui.selectable_value(&mut form.minecraft, offered.minecraft.clone(), offered.minecraft.as_str()).clicked();
                }
            });
            let before = form.snapshots;
            ui.horizontal(|ui| {
                play::toggle(ui, &mut form.snapshots, SNAPSHOTS);
                ui.label(theme::text(SNAPSHOTS, 13.5));
            });
            // Hidden again, a snapshot can't stay as the version chosen.
            let chosen_is_hidden = || app.model.versions.iter().any(|offered| offered.snapshot && offered.minecraft == form.minecraft);
            if before && !form.snapshots && chosen_is_hidden() {
                form.minecraft = newest(app);
                form.picked = false;
            }
        }
        ui.add_space(6.0);
        loader_choice(ui, "novo-modloader", ui.available_width(), &mut form.loader);
        let comes_with = if form.loader.has_mods() { "Vem só com o que você adicionar." } else { "O jogo puro, sem mods." };
        ui.add(egui::Label::new(theme::muted(comes_with, 13.0)).wrap());
        ui.add_space(14.0);

        ui.horizontal(|ui| {
            let clicked = ui.add_enabled(name.is_ok() && !unknown, theme::primary_button("Criar")).clicked();
            close = ui.add(egui::Button::new(theme::muted("Cancelar", 14.0)).frame(false)).clicked();
            match name {
                Ok(name) if !unknown && (clicked || entered) => create = Some(name),
                // Enter with something still missing: keep typing.
                _ if entered => field.request_focus(),
                _ => {},
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                import = ui.add_enabled(!app.model.preparing, egui::Button::new("Importar")).on_hover_text(IMPORT_HINT).clicked();
            });
        });
    });

    if import {
        pick_import(app);
        return None;
    }
    if let Some(name) = create {
        app.tab = Tab::Instances;
        app.mods_view = mods::View::Installed;
        // Not on Quickplay yet: that would ask for the worlds and servers of
        // the one still selected. The new one opens there when it arrives.
        app.instances_view = View::Inside(Part::Content(Kind::Mod));
        return Some(Command::CreateInstance { name, minecraft: form.minecraft, loader: form.loader });
    }
    if !close && !modal.should_close() {
        app.new_instance = Some(form);
    }
    retry.then_some(Command::LoadVersions)
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use eframe::egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::{NodeT, Queryable}};
    use launcher::{
        backend::Event,
        games::GameInfo,
        instances::World,
        mods::{Lock, LockEntry},
        versions::Offered,
    };

    use super::*;
    use crate::ui::{
        Tab,
        testing::{
            TestApp, app, button, count, current, game, harness, instance, is_enabled, player, step_until, text, window, with_accounts,
            with_instances,
        },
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
            sent.extend(delete_window(app, ui));
        };
        let mut harness = harness(draw, |app| {
            app.tab = Tab::Instances;
            setup(app);
        });
        harness.run_steps(2);
        (harness, sent)
    }

    /// The name comes before the flags, and the version before the loader.
    fn name_box<'h>(harness: &'h Harness<'_, Option<TestApp>>) -> egui_kittest::Node<'h> {
        harness.query_all_by_role(Role::TextInput).next().expect("a name field")
    }

    fn version_choice<'h>(harness: &'h Harness<'_, Option<TestApp>>) -> egui_kittest::Node<'h> {
        harness.query_all_by_role(Role::ComboBox).next().expect("a version to choose")
    }

    fn name_field<'h>(harness: &'h Harness<'_, Option<TestApp>>) -> egui_kittest::Node<'h> {
        name_box(harness)
    }

    #[test]
    fn the_menu_lists_instances_below_settings() {
        let mut harness = harness(window, |app| with_instances(app, &[]));
        harness.run_steps(2);
        let (instances, logs) = (button(&harness, "INSTÂNCIAS").rect(), button(&harness, "Skins").rect());
        assert!(instances.top() >= logs.bottom(), "{instances:?} {logs:?}");

        button(&harness, "INSTÂNCIAS").click();
        // Opening the screen reads the instances from disk again.
        step_until(&mut harness, |app| !app.model.instances.is_empty());
        harness.run_steps(2);
        text(&harness, "Cada uma com a própria versão, mods, mundos e opções.");
        assert_eq!(count(&harness, "Sobrevivência"), 2, "the sidebar and the name");
        text(&harness, "selecionada");
        text(&harness, "Fabric 1.21.11 · nunca jogada");
    }

    #[test]
    fn an_instance_is_lit_in_the_menu_only_while_it_is_open() {
        let mut harness = harness(window, |_| {});
        let mut lit = |tab, view| {
            let app = app(&mut harness);
            (app.tab, app.instances_view) = (tab, view);
            harness.run_steps(2);
            let rows = harness.query_all_by_role_and_label(Role::Button, "Sobrevivência");
            rows.filter(|node| node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)).count()
        };
        assert_eq!(lit(Tab::Instances, View::Inside(Part::Settings)), 1);
        assert_eq!(lit(Tab::Instances, View::List), 0);
        assert_eq!(lit(Tab::Play, View::Inside(Part::Settings)), 0);
    }

    #[test]
    fn play_is_beside_the_name_and_a_long_name_does_not_push_it_out() {
        for (name, near) in [("26.4", true), ("Um nome de instância comprido demais para caber na janela", false)] {
            let mut harness = harness(window, move |app| {
                with_instances(app, &[instance("a", name, "1.21.11")]);
                (app.tab, app.instances_view) = (Tab::Instances, View::Inside(Part::Settings));
            });
            harness.set_size(egui::vec2(900.0, 600.0));
            harness.run_steps(3);
            let (play, version) = (button(&harness, "Jogar").rect(), text(&harness, "Fabric 1.21.11").rect());
            assert!(play.right() <= 860.0, "{name}: {play:?}");
            assert!(play.top() < version.bottom() && play.height() >= 44.0, "{name}: {play:?}");
            assert!(!near || play.left() - version.right() < 60.0, "{name}: {play:?} {version:?}");
        }
    }

    #[test]
    fn sidebar_opens_an_instance_and_offers_play() {
        let mut harness = harness(window, |app| {
            app.backend.send(Command::CreateInstance { name: "Criativo".into(), minecraft: "1.21.11".into(), loader: Loader::Fabric });
            app.wait_for(|event| matches!(event, Event::Instances { .. }));
            assert_eq!(app.model.current().unwrap().name, "Criativo");
            app.model.update = Some(launcher::update::Outcome::Installed { version: "1.0.0".into() });
        });
        harness.set_size(egui::vec2(900.0, 600.0));
        harness.run_steps(3);
        let network = button(&harness, "Sobrevivência");
        let (notice, home) = (button(&harness, "Atualizar para v1.0.0").rect(), button(&harness, "Início").rect());
        assert!(notice.bottom() <= home.top() && notice.left() > home.left() && notice.right() <= home.right(), "{notice:?} {home:?}");
        network.click();
        harness.run_steps(2);
        assert_eq!(app(&mut harness).model.current().unwrap().name, "Sobrevivência");
        assert_eq!(app(&mut harness).instances_view, View::Inside(Part::Quickplay));
        assert_eq!(harness.query_all_by_role_and_label(Role::Button, "Jogar").count(), 1);
    }

    #[test]
    fn the_update_line_is_there_only_when_there_is_one() {
        use launcher::update::Outcome;
        let page = "https://example.com".to_string();
        for (update, shown) in [
            (None, false),
            (Some(Outcome::UpToDate), false),
            (Some(Outcome::Installed { version: "1.0.0".into() }), true),
            (Some(Outcome::Manual { version: "1.0.0".into(), page }), true),
        ] {
            let mut harness = harness(window, |app| app.model.update = update.clone());
            harness.run_steps(3);
            let found = harness.query_by_role_and_label(Role::Button, "Atualizar para v1.0.0").is_some();
            assert_eq!(found, shown, "{update:?}");
        }
    }

    #[test]
    fn instance_icon_survives_reload_and_can_be_reset() {
        #[derive(Debug)]
        struct DropImage(std::path::PathBuf);
        impl egui::DroppedFile for DropImage {
            fn path(&self) -> &Path {
                &self.0
            }
            fn bytes(&self) -> Result<Vec<u8>, String> {
                std::fs::read(&self.0).map_err(|e| e.to_string())
            }
        }

        let mut harness = harness(window, |app| {
            app.tab = Tab::Instances;
            app.instances_view = View::Inside(Part::Settings);
        });
        let app_state = app(&mut harness);
        let id = app_state.model.current().unwrap().id.clone();
        let default = app_state.art.blocks[0].texture.id();
        assert_eq!(icon(app_state, &id).id(), default);
        let path = app_state.dirs.root.join("custom.png");
        image::RgbaImage::from_pixel(8, 8, image::Rgba([40, 80, 120, 255])).save(&path).unwrap();
        harness.run_steps(2);
        harness.input_mut().dropped_files.push(std::sync::Arc::new(DropImage(path.clone())));
        harness.run_steps(2);
        let app_state = app(&mut harness);
        assert_ne!(icon(app_state, &id).id(), default);
        app_state.instance_icons.clear();
        load_icon(app_state, &id);
        let custom = icon(app_state, &id).id();
        assert_ne!(custom, default);
        assert_eq!(icon(app_state, "other").id(), default);
        std::fs::write(&path, b"invalid").unwrap();
        wear(app_state, &id, &path);
        assert!(app_state.model.error.take().is_some());
        assert_eq!(icon(app_state, &id).id(), custom);
        harness.run_steps(3);
        button(&harness, "Lava").click();
        harness.run_steps(2);
        let app_state = app(&mut harness);
        let lava = app_state.art.blocks[4].texture.id();
        assert_eq!(icon(app_state, &id).id(), lava);
        app_state.instance_icons.clear();
        load_icon(app_state, &id);
        assert_eq!(icon(app_state, &id).id(), lava, "known again when it is read from disk");

        button(&harness, "Pedra").click();
        harness.run_steps(2);
        let app_state = app(&mut harness);
        assert_eq!(icon(app_state, &id).id(), default);
        assert!(!app_state.dirs.instance(&id).join(ICON_FILE).exists());
    }

    fn settings_of(instance: Instance) -> (Harness<'static, Option<TestApp>>, Rc<RefCell<Vec<Command>>>) {
        let (mut harness, sent) = recording(move |app| {
            app.instances_view = View::Inside(Part::Settings);
            with_instances(app, &[instance]);
        });
        harness.set_size(egui::vec2(1060.0, 1400.0));
        harness.run_steps(3);
        (harness, sent)
    }

    #[test]
    fn the_loader_is_switched_in_the_settings() {
        let (mut harness, sent) = settings_of(instance("a", "A", "26.4"));
        harness.get_by_role(Role::ComboBox).click();
        harness.run_steps(3);
        button(&harness, "NeoForge").click();
        harness.run_steps(3);
        assert!(matches!(sent.borrow().as_slice(), [Command::SetInstanceLoader { id, loader: Loader::NeoForge }] if id == "a"));
    }

    #[test]
    fn flags_are_saved_only_when_they_serve() {
        let (mut harness, sent) = settings_of(instance("a", "A", "26.4"));
        assert!(!is_enabled(&button(&harness, "Salvar")));
        app(&mut harness).flags.text = "Xmx2G".into();
        harness.run_steps(3);
        text(&harness, "“Xmx2G” não é uma flag: toda flag começa com -.");
        assert!(!is_enabled(&button(&harness, "Salvar")));
        app(&mut harness).flags.text = " -XX:+UseZGC ".into();
        harness.run_steps(3);
        button(&harness, "Salvar").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::SetInstanceFlags { jvm_args, .. }] if jvm_args == "-XX:+UseZGC"));
    }

    #[test]
    fn the_parts_to_export_are_chosen_and_worlds_wait_to_be_asked_for() {
        use share::Part;
        let picked = Rc::new(RefCell::new(None));
        let kept = Rc::clone(&picked);
        let draw = move |app: &mut App, ui: &mut egui::Ui| {
            screen(app, ui);
            if let Some(chosen) = export_window(app, ui) {
                *kept.borrow_mut() = Some(chosen);
            }
        };
        let mut harness = harness(draw, |app| {
            (app.tab, app.instances_view) = (Tab::Instances, View::Inside(self::Part::Settings));
            with_instances(app, &[instance("a", "A", "26.4")]);
        });
        harness.set_size(egui::vec2(1060.0, 1400.0));
        harness.run_steps(3);
        button(&harness, "Exportar…").click();
        harness.run_steps(3);
        for part in ["Mundos", "Servidores"] {
            harness.get_by_role_and_label(Role::Switch, part).click();
            harness.run_steps(2);
        }
        button(&harness, "Escolher onde salvar").click();
        harness.run_steps(2);
        let expected = vec![Part::Mods, Part::Resourcepacks, Part::Shaders, Part::Worlds, Part::Options];
        assert_eq!(*picked.borrow(), Some(("a".to_string(), expected)));
        assert!(app(&mut harness).exporting.is_none());
    }

    #[test]
    fn vanilla_has_no_mods_to_look_for() {
        let vanilla = Instance { loader: Loader::Vanilla, ..instance("a", "A", "26.4") };
        let (mut harness, _) = recording(move |app| {
            app.instances_view = View::Inside(Part::Content(Kind::Mod));
            with_instances(app, &[vanilla]);
        });
        harness.run_steps(2);
        text(&harness, "Vanilla 26.4");
        assert_eq!(count(&harness, "Modrinth"), 0);
        app(&mut harness).instances_view = View::Inside(Part::Content(Kind::Resourcepack));
        harness.run_steps(2);
        assert_eq!(count(&harness, "Modrinth"), 1);
    }

    #[test]
    fn sidebar_can_add_from_play() {
        let mut harness = harness(window, |_| {});
        harness.set_size(egui::vec2(900.0, 600.0));
        harness.run_steps(3);
        let add = button(&harness, "Adicionar instância");
        let title = button(&harness, "INSTÂNCIAS").rect();
        assert!((add.rect().center().y - title.center().y).abs() <= 1.0);
        assert!(add.rect().width() <= 22.0 && add.rect().height() <= 22.0);
        add.click();
        harness.run_steps(2);
        assert!(app(&mut harness).new_instance.is_some());
        button(&harness, "Cancelar").click();
        harness.run_steps(2);
        assert!(app(&mut harness).tab == Tab::Play);
    }

    #[test]
    fn the_menu_always_opens_on_the_list() {
        let mut harness = harness(window, |app| {
            app.tab = Tab::Instances;
            app.instances_view = View::Inside(Part::Content(Kind::Mod));
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Nova instância"), 0);
        button(&harness, "INSTÂNCIAS").click();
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
            let mut played = instance("sobrevivencia", "Sobrevivência", "1.21.11");
            played.last_played = Some(Utc::now() - chrono::Duration::minutes(185));
            with_instances(app, &[played, instance("criativo", "Criativo", "26.4"), instance("antiga", "Antiga", "1.20.1")]);
            app.model.instances[0].mods = Some(12);
            app.model.instances[1].mods = Some(1);
            let open = GameInfo { instance: "criativo".into(), ..game(1, &player("Alt_01")) };
            app.model.apply(Event::Games(vec![open]));
        });
        text(&harness, "Instâncias");
        text(&harness, "Fabric 1.21.11 · 12 mods · jogada há 3 h");
        text(&harness, "Fabric 26.4 · 1 mod · nunca jogada");
        text(&harness, "Fabric 1.20.1 · nunca jogada");
        for name in ["Sobrevivência", "Criativo", "Antiga"] {
            text(&harness, name);
        }
        assert_eq!(count(&harness, "selecionada"), 1);
        assert_eq!(count(&harness, "aberta"), 1);
        assert_eq!(harness.query_all_by_role_and_label(Role::Button, "Abrir").count(), 3);
        assert!(sent.borrow().is_empty(), "the list asks for nothing by itself");
    }

    #[test]
    fn opening_selects_the_instance_and_goes_inside() {
        let two = [instance("sobrevivencia", "Sobrevivência", "1.21.11"), instance("criativo", "Criativo", "26.4")];
        let (mut harness, sent) = recording(|app| with_instances(app, &two));
        harness.query_all_by_role_and_label(Role::Button, "Abrir").nth(1).expect("a second row").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::SelectInstance(id), Command::LoadWorlds(worlds), Command::LoadServers { instance, .. }]
            if id == "criativo" && worlds == id && instance == id), "{:?}", sent.borrow());
        assert_eq!(app(&mut harness).instances_view, View::Inside(Part::Quickplay));
        assert_eq!(app(&mut harness).model.selected.as_deref(), Some("criativo"), "what is inside is the one that was opened");

        // The selected one is already what the launcher works on.
        let (mut harness, sent) = recording(|app| with_instances(app, &two));
        harness.query_all_by_role_and_label(Role::Button, "Abrir").next().expect("a first row").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::LoadWorlds(_), Command::LoadServers { .. }]), "{:?}", sent.borrow());
        assert_eq!(app(&mut harness).instances_view, View::Inside(Part::Quickplay));
    }

    #[test]
    fn an_exported_file_carries_the_name_of_the_launcher() {
        assert_eq!(export_name("26.4"), "pericles-o-launcher-26.4");
        assert_eq!(export_name("Meu mundo: 2"), "pericles-o-launcher-Meu-mundo--2");
    }

    #[test]
    fn the_new_instance_window_refuses_a_bad_name_and_creates_a_good_one() {
        let (mut harness, sent) = recording(|_| {});
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        assert!(is_enabled(&button(&harness, "Criar")), "the version is the name when nothing is typed");
        let imports: Vec<_> = harness.query_all_by_role_and_label(Role::Button, "Importar").map(|node| node.rect()).collect();
        let cancel = button(&harness, "Cancelar").rect();
        assert!(imports.iter().any(|rect| rect.left() > cancel.right() && (rect.center().y - cancel.center().y).abs() < 1.0), "{imports:?} {cancel:?}");
        text(&harness, "Vem só com o que você adicionar.");

        name_field(&harness).type_text("sobrevivência");
        harness.run_steps(2);
        text(&harness, "Já existe uma instância com esse nome.");
        assert!(!is_enabled(&button(&harness, "Criar")));
        harness.key_press(egui::Key::Enter);
        harness.run_steps(2);
        assert!(sent.borrow().is_empty(), "Enter on a name that does not serve creates nothing");
        assert!(app(&mut harness).new_instance.is_some());

        app(&mut harness).new_instance.as_mut().unwrap().name = "  Com amigos ".into();
        // The complaint leaves and what is under it moves up: clicks aim at what the last frame drew.
        harness.run_steps(2);
        version_choice(&harness).click();
        harness.run_steps(3);
        harness.get_by_label("26.4").click();
        harness.run_steps(3);
        assert_eq!(count(&harness, "Já existe uma instância com esse nome."), 0);
        button(&harness, "Criar").click();
        harness.run_steps(2);
        assert!(
            matches!(sent.borrow().as_slice(), [Command::CreateInstance { name, minecraft, loader: Loader::Fabric }] if name == "Com amigos" && minecraft == "26.4"),
            "{:?}",
            sent.borrow()
        );
        let app = app(&mut harness);
        assert!(app.new_instance.is_none(), "the window closes");
        assert_eq!(app.instances_view, View::Inside(Part::Content(Kind::Mod)));
    }

    #[test]
    fn without_a_name_the_version_is_the_name_unless_it_is_taken() {
        let (mut harness, sent) = recording(|_| {});
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        button(&harness, "Criar").click();
        harness.run_steps(2);
        assert!(
            matches!(sent.borrow().as_slice(), [Command::CreateInstance { name, minecraft, loader: Loader::Fabric }] if name == "26.4.1" && minecraft == "26.4.1"),
            "{:?}",
            sent.borrow()
        );

        let (mut harness, sent) = recording(|app| with_instances(app, &[instance("26-4-1", "26.4.1", "26.4.1")]));
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        text(&harness, "Já existe uma instância chamada 26.4.1. Escolha outro nome.");
        assert!(!is_enabled(&button(&harness, "Criar")));
        harness.key_press(egui::Key::Enter);
        harness.run_steps(2);
        assert!(sent.borrow().is_empty());
        assert!(app(&mut harness).new_instance.is_some());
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
            matches!(sent.borrow().as_slice(), [Command::CreateInstance { name, minecraft, loader: Loader::Fabric }] if name == "Criativo" && minecraft == "26.4.1"),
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
    fn snapshots_are_listed_only_when_asked_for() {
        let snapshot = Offered { minecraft: "26.5-snapshot-1".into(), snapshot: true };
        let (mut harness, sent) = recording(|app| app.model.versions.push(snapshot));
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        version_choice(&harness).click();
        harness.run_steps(3);
        assert_eq!(count(&harness, "1.21.11"), 1, "the list is open");
        assert_eq!(count(&harness, "26.5-snapshot-1"), 0);
        version_choice(&harness).click();
        harness.run_steps(3);

        harness.get_by_role(Role::Switch).click();
        harness.run_steps(3);
        version_choice(&harness).click();
        harness.run_steps(3);
        harness.get_by_label("26.5-snapshot-1").click();
        harness.run_steps(3);
        assert_eq!(app(&mut harness).new_instance.as_ref().unwrap().minecraft, "26.5-snapshot-1");

        // Hiding them gives up the one that was chosen.
        harness.get_by_role(Role::Switch).click();
        harness.run_steps(3);
        assert_eq!(app(&mut harness).new_instance.as_ref().unwrap().minecraft, "26.4.1");
        assert!(sent.borrow().is_empty());
    }

    #[test]
    fn the_newest_release_is_chosen_until_the_player_picks_another() {
        let offer = |minecraft: &str, snapshot| Offered { minecraft: minecraft.into(), snapshot };
        let (mut harness, _) = recording(|_| {});
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        assert_eq!(app(&mut harness).new_instance.as_ref().unwrap().minecraft, "26.4.1");

        // The list arrives with the window already open: a snapshot is not a release.
        app(&mut harness).model.versions.splice(0..0, [offer("26.6-snapshot-1", true), offer("26.5", false)]);
        harness.run_steps(3);
        assert_eq!(app(&mut harness).new_instance.as_ref().unwrap().minecraft, "26.5");

        version_choice(&harness).click();
        harness.run_steps(3);
        harness.get_by_label("26.4").click();
        harness.run_steps(3);
        app(&mut harness).model.versions.insert(0, offer("26.7", false));
        harness.run_steps(3);
        assert_eq!(app(&mut harness).new_instance.as_ref().unwrap().minecraft, "26.4", "what was picked stays");
    }

    #[test]
    fn the_window_says_what_an_instance_of_each_loader_comes_with() {
        let (mut harness, _) = recording(|_| {});
        button(&harness, "Nova instância").click();
        for (loader, comes_with) in [
            (Loader::Vanilla, "O jogo puro, sem mods."),
            (Loader::Fabric, "Vem só com o que você adicionar."),
            (Loader::Forge, "Vem só com o que você adicionar."),
            (Loader::NeoForge, "Vem só com o que você adicionar."),
        ] {
            harness.run_steps(3);
            app(&mut harness).new_instance.as_mut().unwrap().loader = loader;
            harness.run_steps(2);
            text(&harness, comes_with);
        }
    }

    #[test]
    fn without_versions_nothing_can_be_created() {
        let (mut harness, sent) = recording(|app| app.model.versions.clear());
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        text(&harness, "Buscando as versões do Minecraft. Se demorar, confira a internet.");
        assert!(!is_enabled(&button(&harness, "Criar")));

        name_field(&harness).type_text("Criativo");
        harness.run_steps(2);
        assert!(!is_enabled(&button(&harness, "Criar")), "a name alone is not enough");
        harness.key_press(egui::Key::Enter);
        harness.run_steps(2);
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());

        button(&harness, "Tentar de novo").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::LoadVersions]), "{:?}", sent.borrow());

        // The window is still there, with what was typed, when the list arrives.
        app(&mut harness).model.versions = vec![Offered { minecraft: "26.4".into(), snapshot: false }];
        harness.run_steps(3);
        assert_eq!(count(&harness, "Tentar de novo"), 0);
        button(&harness, "Criar").click();
        harness.run_steps(2);
        assert!(
            matches!(sent.borrow().as_slice(), [_, Command::CreateInstance { name, minecraft, .. }] if name == "Criativo" && minecraft == "26.4"),
            "{:?}",
            sent.borrow()
        );
    }

    #[test]
    fn the_test_window_asks_no_one_for_versions() {
        let (mut harness, sent) = recording(|_| {});
        button(&harness, "Nova instância").click();
        harness.run_steps(3);
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());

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
            let open = GameInfo { instance: "w".into(), ..game(1, &player("Alt_01")) };
            app.model.apply(Event::Games(vec![open]));
        });
        harness.set_size(egui::vec2(900.0, 600.0));
        harness.run_steps(3);
        // Where a card's contents end in the smallest window: the sheet's
        // margins (10 and 30) and the card's own (20) off the window's 900.
        let open = button(&harness, "Abrir").rect();
        assert!(open.right() <= 840.0, "the button ends at {}", open.right());
        let name = harness.query_all_by_label_contains("WWWW").find(|node| node.rect().left() > 214.0).expect("the long name").rect();
        for label in ["selecionada", "aberta"] {
            let tag = text(&harness, label).rect();
            assert!(tag.left() >= name.right(), "{label} starts at {}, the name ends at {}", tag.left(), name.right());
            assert!(tag.right() <= open.left(), "{label} ends at {}, the button starts at {}", tag.right(), open.left());
        }
    }

    fn inside(part: Part, setup: impl FnOnce(&mut App)) -> (Harness<'static, Option<TestApp>>, Rc<RefCell<Vec<Command>>>) {
        recording(|app| {
            setup(app);
            app.instances_view = View::Inside(part);
        })
    }

    fn entry(kind: Kind, project: &str, title: &str) -> LockEntry {
        LockEntry {
            project_id: project.into(),
            title: title.into(),
            version_id: "v".into(),
            version_number: "1.0".into(),
            filename: format!("{project}.jar"),
            sha1: "0".repeat(40),
            url: "http://127.0.0.1:9/never".into(),
            kind,
            ..LockEntry::default()
        }
    }

    fn two_of_the_network() -> [Instance; 2] {
        [instance("sobrevivencia", "Sobrevivência", "1.21.11"), instance("criativo", "Criativo", "26.4")]
    }

    #[test]
    fn inside_an_instance_the_content_is_the_same_screen() {
        let (mut harness, sent) = inside(Part::Content(Kind::Mod), |app| {
            current(app).extra_mods = vec!["m1".into()];
            current(app).extra_resourcepacks = vec!["r1".into()];
            let entries = vec![entry(Kind::Mod, "m1", "Minimapa"), entry(Kind::Resourcepack, "r1", "Faithful 64x")];
            app.model.lock = Some(Lock { mc_version: "1.21.11".into(), entries, ..Lock::default() });
        });
        text(&harness, "Sobrevivência");
        text(&harness, "Fabric 1.21.11");
        text(&harness, "Minimapa");
        button(&harness, "Excluir Minimapa");
        assert_eq!(count(&harness, "Faithful 64x"), 0);
        assert_eq!(count(&harness, "Nova instância"), 0, "the list is not what is showing");

        button(&harness, "Texturas").click();
        harness.run_steps(2);
        assert_eq!(app(&mut harness).instances_view, View::Inside(Part::Content(Kind::Resourcepack)));
        text(&harness, "Faithful 64x");
        assert_eq!(count(&harness, "Minimapa"), 0);
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());

        button(&harness, "Modrinth").click();
        harness.run_steps(2);
        assert!(
            matches!(sent.borrow().as_slice(), [Command::Search { source: launcher::mods::Source::Modrinth, kind: Kind::Resourcepack, query, offset: 0 }] if query.is_empty()),
            "{:?}",
            sent.borrow()
        );
    }

    #[test]
    fn the_way_back_leads_to_the_list() {
        let (mut harness, _) = inside(Part::Content(Kind::Mod), |_| {});
        button(&harness, "‹ Instâncias").click();
        harness.run_steps(2);
        assert_eq!(app(&mut harness).instances_view, View::List);
        button(&harness, "Nova instância");
    }

    #[test]
    fn the_play_button_inside_plays_this_instance() {
        let account = player("Alt_01");
        let wanted = account.uuid;
        let (mut harness, sent) = inside(Part::Content(Kind::Mod), move |app| with_accounts(app, &[account]));
        button(&harness, "Jogar").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::Play { account }] if *account == wanted), "{:?}", sent.borrow());
        assert!(app(&mut harness).tab == Tab::Instances);
        assert_eq!(app(&mut harness).instances_view, View::Inside(Part::Log), "the log of what was just asked for");

        // Without an account the Play screen is where one is made: nothing is asked for.
        let (mut harness, sent) = inside(Part::Worlds, |_| {});
        sent.borrow_mut().clear();
        button(&harness, "Jogar").click();
        harness.run_steps(2);
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());
        assert!(app(&mut harness).tab == Tab::Play);
    }

    #[test]
    fn worlds_are_asked_for_and_listed() {
        let (mut harness, sent) = inside(Part::Content(Kind::Mod), |_| {});
        button(&harness, "Mundos").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::LoadWorlds(id)] if id == "sobrevivencia"), "{:?}", sent.borrow());
        assert_eq!(app(&mut harness).instances_view, View::Inside(Part::Worlds));
        assert_eq!(count(&harness, NO_WORLDS), 0, "nothing is said before the answer");

        let answer = |worlds: Vec<World>, screenshots| Event::Worlds { instance: "sobrevivencia".into(), worlds, screenshots };
        app(&mut harness).model.apply(answer(Vec::new(), 0));
        harness.run_steps(2);
        text(&harness, NO_WORLDS);
        text(&harness, "Nenhuma captura de tela");

        let touched = std::time::SystemTime::now() - std::time::Duration::from_secs(185 * 60);
        let worlds = vec![World { name: "Ilha".into(), modified: Some(touched), ..Default::default() }, World { name: "Criativo".into(), ..Default::default() }];
        app(&mut harness).model.apply(answer(worlds, 2));
        harness.run_steps(2);
        text(&harness, "Ilha");
        text(&harness, "mexido há 3 h");
        text(&harness, "Criativo");
        text(&harness, "2 capturas de tela");
        assert_eq!(count(&harness, NO_WORLDS), 0);

        // The answer about another instance is not about this one.
        let other = Event::Worlds { instance: "outra".into(), worlds: vec![World { name: "Alheio".into(), ..Default::default() }], screenshots: 1 };
        app(&mut harness).model.apply(other);
        harness.run_steps(2);
        assert_eq!(count(&harness, "Alheio"), 0);
        assert_eq!(count(&harness, "1 captura de tela"), 0);
    }

    #[test]
    fn renaming_asks_only_for_a_name_that_serves() {
        let (mut harness, sent) = inside(Part::Settings, |app| {
            with_instances(app, &[instance("a", "Sobrevivência", "1.21.11"), instance("b", "Criativo", "1.21.11")]);
        });
        assert_eq!(name_box(&harness).value().as_deref(), Some("Sobrevivência"), "the field starts with the name");
        assert!(!is_enabled(&button(&harness, "Renomear")), "nothing changed yet");

        app(&mut harness).rename.text = "criativo".into();
        harness.run_steps(2);
        text(&harness, "Já existe uma instância com esse nome.");
        assert!(!is_enabled(&button(&harness, "Renomear")));

        app(&mut harness).rename.text = "   ".into();
        harness.run_steps(2);
        assert!(!is_enabled(&button(&harness, "Renomear")));
        assert_eq!(count(&harness, &NameError::Empty.to_string()), 0);

        // Its own name written another way is no one else's.
        app(&mut harness).rename.text = "  SOBREVIVÊNCIA ".into();
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Renomear")));
        assert!(sent.borrow().is_empty());
        button(&harness, "Renomear").click();
        harness.run_steps(2);
        assert!(
            matches!(sent.borrow().as_slice(), [Command::RenameInstance { id, name }] if id == "a" && name == "SOBREVIVÊNCIA"),
            "{:?}",
            sent.borrow()
        );
    }

    #[test]
    fn the_name_field_is_of_the_instance_on_screen() {
        let (mut harness, _) = inside(Part::Settings, |app| {
            with_instances(app, &[instance("a", "Sobrevivência", "1.21.11"), instance("b", "Criativo", "1.21.11")]);
        });
        app(&mut harness).rename.text = "meio digitado".into();
        app(&mut harness).model.selected = Some("b".into());
        harness.run_steps(2);
        assert_eq!(name_box(&harness).value().as_deref(), Some("Criativo"));
        text(&harness, "Para outra versão, crie outra instância.");
    }

    #[test]
    fn an_instance_memory_of_its_own_is_sent() {
        let (mut harness, sent) = inside(Part::Settings, |app| app.model.config.memory_mb = 6144);
        assert_eq!(harness.query_all_by_role(Role::Slider).count(), 0, "it uses the default memory");
        harness.get_by_role(Role::Switch).click();
        harness.run_steps(2);
        assert!(
            matches!(sent.borrow().as_slice(), [Command::SetInstanceMemory { id, memory_mb: Some(6144) }] if id == "sobrevivencia"),
            "{:?}",
            sent.borrow()
        );
        assert_eq!(harness.query_all_by_role(Role::Slider).count(), 1, "its own memory can now be set");

        sent.borrow_mut().clear();
        harness.get_by_role(Role::Switch).click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::SetInstanceMemory { id, memory_mb: None }] if id == "sobrevivencia"), "{:?}", sent.borrow());
        assert_eq!(harness.query_all_by_role(Role::Slider).count(), 0);
    }

    #[test]
    fn what_is_lost_is_said_by_how_many_worlds_there_are() {
        assert_eq!(what_is_lost(0), "As opções e os mods desta instância são apagados e não voltam.");
        assert_eq!(what_is_lost(1), "O mundo, as opções e os mods desta instância são apagados e não voltam.");
        assert_eq!(what_is_lost(2), "Os 2 mundos, as opções e os mods desta instância são apagados e não voltam.");
        assert_eq!(what_is_lost(14), "Os 14 mundos, as opções e os mods desta instância são apagados e não voltam.");
    }

    #[test]
    fn deleting_names_the_worlds_and_asks_once() {
        let (mut harness, sent) = inside(Part::Settings, |app| {
            with_instances(app, &two_of_the_network());
            app.model.instances[1].worlds = 2;
            app.model.selected = Some("criativo".into());
        });
        assert_eq!(count(&harness, "Apagar Criativo?"), 0);
        button(&harness, "Apagar…").scroll_to_me();
        harness.run_steps(3);
        button(&harness, "Apagar…").click();
        harness.run_steps(3);
        text(&harness, "Apagar Criativo?");
        text(&harness, "Os 2 mundos, as opções e os mods desta instância são apagados e não voltam.");
        assert!(sent.borrow().is_empty(), "asking is not deleting");

        button(&harness, "Apagar instância").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::DeleteInstance(id)] if id == "criativo"), "{:?}", sent.borrow());
        let app = app(&mut harness);
        assert!(app.deleting.is_none(), "the window closes");
        assert_eq!(app.instances_view, View::List);
    }

    #[test]
    fn cancelling_the_delete_leaves_everything() {
        let (mut harness, sent) = inside(Part::Settings, |app| with_instances(app, &two_of_the_network()));
        button(&harness, "Apagar…").scroll_to_me();
        harness.run_steps(3);
        button(&harness, "Apagar…").click();
        harness.run_steps(3);
        button(&harness, "Cancelar").click();
        harness.run_steps(2);
        assert!(sent.borrow().is_empty());
        let app = app(&mut harness);
        assert!(app.deleting.is_none());
        assert_eq!(app.instances_view, View::Inside(Part::Settings));
    }

    #[test]
    fn the_only_instance_can_be_deleted_and_one_in_use_cannot() {
        let (harness, _) = inside(Part::Settings, |app| with_instances(app, &[instance("sobrevivencia", "Sobrevivência", "1.21.11")]));
        assert!(is_enabled(&button(&harness, "Apagar…")));

        let (harness, _) = inside(Part::Settings, |app| {
            with_instances(app, &two_of_the_network());
            let open = GameInfo { instance: "sobrevivencia".into(), ..game(1, &player("Alt_01")) };
            app.model.apply(Event::Games(vec![open]));
        });
        assert!(!is_enabled(&button(&harness, "Apagar…")));
        assert_eq!(count(&harness, "Feche o jogo desta instância primeiro."), 2, "neither exported nor deleted");

        let (harness, _) = inside(Part::Settings, |app| {
            with_instances(app, &two_of_the_network());
            app.model.preparing = true;
        });
        assert!(!is_enabled(&button(&harness, "Apagar…")));
        assert_eq!(count(&harness, "Espere o launcher terminar o que está fazendo."), 2);

        let (harness, _) = inside(Part::Settings, |app| with_instances(app, &two_of_the_network()));
        assert!(is_enabled(&button(&harness, "Apagar…")));
        text(&harness, "Apaga a pasta inteira: mundos, opções e mods.");
    }

    #[test]
    fn going_inside_without_an_instance_shows_the_list() {
        let (mut harness, _) = inside(Part::Settings, |app| with_instances(app, &[]));
        assert_eq!(app(&mut harness).instances_view, View::List);
        text(&harness, "Nenhuma instância ainda. Crie a primeira em Nova instância.");
        button(&harness, "Nova instância");
    }

    #[test]
    fn playtime_is_aligned_on_quickplay_and_only_there() {
        let (mut harness, _) = inside(Part::Quickplay, |app| current(app).playtime_secs = 42960);
        harness.set_size(egui::vec2(900.0, 600.0));
        harness.run_steps(3);
        let session = text(&harness, "Sessão atual").rect();
        for label in ["0 s", "Tempo total", "11 h 56 min"] {
            let rect = text(&harness, label).rect();
            assert!((rect.center().y - session.center().y).abs() <= 1.0, "{label}: {rect:?} {session:?}");
        }
        assert!(session.top() > button(&harness, "Jogo rápido").rect().bottom());
        for part in [Part::Content(Kind::Mod), Part::Worlds, Part::Settings] {
            assert_eq!(count(&inside(part, |_| {}).0, "Sessão atual"), 0, "{part:?}");
        }
    }

    #[test]
    fn quickplay_opens_a_world_or_a_server_with_one_click() {
        let open = || {
            let (mut harness, sent) = inside(Part::Quickplay, |app| with_accounts(app, &[player("Alt_01")]));
            let request = match sent.borrow().as_slice() {
                [Command::LoadWorlds(id), Command::LoadServers { instance, request }] if id == instance => *request,
                other => panic!("{other:?}"),
            };
            sent.borrow_mut().clear();
            let world = |folder: &str, name: &str, playable| World { folder: folder.into(), name: name.into(), playable, ..Default::default() };
            let worlds = vec![world("New World", "Vila", true), world("Outro", "Ilha", true), world("lixo", "lixo", false)];
            app(&mut harness).on_event(Event::Worlds { instance: "sobrevivencia".into(), worlds, screenshots: 0 });
            let entries = Some(vec![("Survival".into(), "localhost:25599".into()), ("Lobby".into(), "exemplo.com".into())]);
            app(&mut harness).on_event(Event::Servers { request, entries });
            // The answer to an older question changes nothing.
            app(&mut harness).on_event(Event::Servers { request: uuid::Uuid::nil(), entries: None });
            let status = launcher::ping::PingResult {
                online: 150,
                max: 2026,
                latency_ms: 31,
                motd: String::new(),
                description: schema::text_component::FlatTextComponent { content: "   Bem-vindo!\n  Segunda linha".into(), runs: vec![] },
                icon: None,
                version: "1.21.11".into(),
            };
            app(&mut harness).on_event(Event::ServerPing { request, index: 0, status: Some(status) });
            app(&mut harness).on_event(Event::ServerPing { request, index: 1, status: None });
            harness.set_size(egui::vec2(900.0, 600.0));
            harness.run_steps(3);
            (harness, sent)
        };

        let (mut harness, sent) = open();
        for label in ["Vila", "New World", "Ilha", "Survival", "localhost:25599", "150/2026", "31 ms", "   Bem-vindo!\n  Segunda linha", "Offline"] {
            text(&harness, label);
        }
        assert_eq!(count(&harness, "lixo"), 0, "a folder the game can't open is no world to play");
        assert!(text(&harness, "Vila").rect().right() < text(&harness, "Survival").rect().left(), "worlds at the left");
        assert!(button(&harness, "Jogo rápido").rect().right() <= button(&harness, "Mods").rect().left());
        assert!(harness.query_by_role_and_label(Role::Button, "Servidores").is_none(), "the servers are here, not in a part of their own");
        // With room, the message goes beside the picture, right under the name.
        harness.set_size(egui::vec2(1700.0, 700.0));
        harness.run_steps(3);
        text(&harness, "150/2026  ·  31 ms");
        text(&harness, "Sem resposta");
        let [name, address, message] =
            ["Survival", "localhost:25599", "   Bem-vindo!\n  Segunda linha"].map(|label| text(&harness, label).rect());
        assert_eq!(name.bottom(), address.bottom());
        assert!(name.right() < address.left());
        assert_eq!(message.left(), name.left());
        assert!(message.top() >= name.bottom() - 4.0, "{name:?} {message:?}");
        button(&harness, "Jogar em Vila").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::PlayWorld { instance, folder, .. }]
            if instance == "sobrevivencia" && folder == "New World"), "{:?}", sent.borrow());
        assert_eq!(app(&mut harness).instances_view, View::Inside(Part::Log));

        let (mut harness, sent) = open();
        button(&harness, "Jogar em Survival").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::Join { address, .. }] if address == "localhost:25599"), "{:?}", sent.borrow());

        let (mut harness, sent) = open();
        let down = harness.query_all_by_role_and_label(Role::Button, "↓").next().expect("an arrow");
        down.click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::EditServers { edit: launcher::servers::Edit::Move { from: 0, to: 1 }, .. }]), "{:?}", sent.borrow());

        // Each search is about its own column.
        let (mut harness, _) = open();
        app(&mut harness).servers.query = "lob".into();
        harness.run_steps(2);
        assert_eq!((count(&harness, "Survival"), count(&harness, "Lobby"), count(&harness, "Vila")), (0, 1, 1));
    }

    #[test]
    fn a_server_is_dragged_to_another_place() {
        use launcher::servers::Edit;
        let names = ["Um", "Dois", "Tres"];
        let entries = |names: &[&str]| Some(names.iter().map(|name| (name.to_string(), format!("{}.com", name.to_lowercase()))).collect::<Vec<_>>());
        let open = || {
            let (mut harness, sent) = inside(Part::Quickplay, |app| with_accounts(app, &[player("Alt_01")]));
            let Some(Command::LoadServers { request, .. }) = sent.borrow_mut().pop() else { panic!("missing query") };
            sent.borrow_mut().clear();
            app(&mut harness).on_event(Event::Servers { request, entries: entries(&names) });
            app(&mut harness).on_event(Event::ServerPing { request, index: 0, status: None });
            harness.set_size(egui::vec2(1700.0, 900.0));
            harness.run_steps(3);
            (harness, sent)
        };
        let order = |harness: &Harness<'_, Option<TestApp>>| {
            let mut found = names.map(|name| (text(harness, name).rect().top() as i32, name));
            found.sort();
            found.map(|(_, name)| name)
        };
        // Takes a card by its name and leaves the pointer where the other one is.
        let hold = |harness: &mut Harness<'_, Option<TestApp>>, from: &str, to: &str| {
            let [from, to] = [from, to].map(|name| text(harness, name).rect().center());
            harness.hover_at(from);
            harness.run_steps(2);
            harness.drag_at(from);
            harness.run_steps(2);
            for part in [0.3, 0.7, 1.0] {
                harness.hover_at(from.lerp(to, part));
                harness.run_steps(2);
            }
            harness.run_steps(20);
            to
        };

        for (from, to, indices, expected) in
            [("Um", "Tres", (0, 2), ["Dois", "Tres", "Um"]), ("Tres", "Um", (2, 0), ["Tres", "Um", "Dois"]), ("Um", "Dois", (0, 1), ["Dois", "Um", "Tres"])]
        {
            let (mut harness, sent) = open();
            let at = hold(&mut harness, from, to);
            assert_eq!(order(&harness), expected, "the others already made room");
            assert!(sent.borrow().is_empty(), "nothing is saved while it is held");
            harness.drop_at(at);
            harness.run_steps(3);
            let request = match sent.borrow().as_slice() {
                [Command::EditServers { request, expected, edit: Edit::Move { from, to }, .. }] => {
                    assert_eq!((*from, *to), indices);
                    assert_eq!(Some(expected.clone()), entries(&names), "the list as it was before");
                    *request
                },
                other => panic!("{other:?}"),
            };
            assert_eq!(order(&harness), expected, "it does not wait for the disk");
            app(&mut harness).on_event(Event::Servers { request, entries: entries(&expected) });
            harness.run_steps(2);
            assert_eq!(order(&harness), expected);
            text(&harness, "Sem resposta");

            // One that could not be saved goes back.
            app(&mut harness).on_event(Event::Servers { request, entries: entries(&names) });
            harness.run_steps(2);
            assert_eq!(order(&harness), names);
        }

        // Let go where it was, or given up with Esc: nothing changes.
        let (mut harness, sent) = open();
        let at = hold(&mut harness, "Um", "Um");
        harness.drop_at(at);
        harness.run_steps(3);
        let at = hold(&mut harness, "Um", "Tres");
        harness.key_press(egui::Key::Escape);
        harness.run_steps(3);
        assert_eq!(order(&harness), names);
        harness.drop_at(at);
        harness.run_steps(3);
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());

        // Not with a search, nor with the game that writes the same list open.
        app(&mut harness).servers.query = "s".into();
        harness.run_steps(2);
        let at = hold(&mut harness, "Dois", "Tres");
        harness.drop_at(at);
        harness.run_steps(3);
        app(&mut harness).servers.query.clear();
        app(&mut harness).on_event(Event::Games(vec![GameInfo { instance: "sobrevivencia".into(), ..game(1, &player("Alt_02")) }]));
        harness.run_steps(2);
        let at = hold(&mut harness, "Um", "Tres");
        harness.drop_at(at);
        harness.run_steps(3);
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());
        assert_eq!(order(&harness), names);
    }

    #[test]
    fn the_live_log_is_of_the_games_of_this_instance() {
        let accounts = [player("Alt_01"), player("Alt_02")];
        let own = |id, account| GameInfo { instance: "sobrevivencia".into(), ..game(id, account) };
        let (one, two) = (own(1, &accounts[0]), own(2, &accounts[1]));
        let other = GameInfo { instance: "outra".into(), ..game(3, &player("Alt_03")) };
        let line = |id, line: &str| Event::Log { game: Some(id), line: line.into() };
        let (mut harness, sent) = inside(Part::Log, |_| {});
        text(&harness, "Clique em Jogar: o log do jogo aparece aqui, ao vivo.");

        app(&mut harness).on_event(Event::Busy(true));
        app(&mut harness).on_event(Event::Progress { label: "Baixando o jogo".into(), done: 3, total: 84 });
        harness.run_steps(2);
        text(&harness, "Baixando o jogo…");
        text(&harness, "O log aparece aqui assim que o jogo abrir.");

        app(&mut harness).on_event(Event::Games(vec![other.clone(), one.clone()]));
        app(&mut harness).on_event(Event::Busy(false));
        app(&mut harness).on_event(line(1, "primeira linha"));
        app(&mut harness).on_event(line(3, "linha de outra"));
        harness.run_steps(2);
        text(&harness, "Ao vivo");
        text(&harness, "primeira linha");
        assert_eq!(count(&harness, "linha de outra"), 0);
        assert!(harness.query_by_role(Role::ComboBox).is_none(), "one game, nothing to pick");

        // Another account opens here: its log takes the place, and both can be picked.
        app(&mut harness).on_event(Event::Games(vec![other.clone(), one.clone(), two]));
        app(&mut harness).on_event(line(2, "da segunda conta"));
        harness.run_steps(2);
        text(&harness, "da segunda conta");
        assert_eq!(count(&harness, "primeira linha"), 0);
        assert!(harness.query_by_role(Role::ComboBox).is_some());
        button(&harness, "Fechar jogo").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::Kill(2)]), "{:?}", sent.borrow());

        // Closed, the log stays to be read.
        app(&mut harness).on_event(Event::Games(vec![other]));
        harness.run_steps(2);
        text(&harness, "Jogo fechado");
        text(&harness, "da segunda conta");
        assert_eq!(count(&harness, "Fechar jogo"), 0);
        button(&harness, "Limpar").click();
        harness.run_steps(2);
        assert_eq!(count(&harness, "da segunda conta"), 0);
    }

    #[test]
    fn quickplay_asks_for_an_account_first() {
        let (mut harness, _) = inside(Part::Quickplay, |_| {});
        let worlds = vec![World { folder: "a".into(), name: "Vila".into(), playable: true, ..Default::default() }];
        app(&mut harness).on_event(Event::Worlds { instance: "sobrevivencia".into(), worlds, screenshots: 0 });
        harness.run_steps(2);
        assert!(!is_enabled(&button(&harness, "Jogar em Vila")));
    }

    #[test]
    fn the_parts_and_the_switch_never_overlap() {
        let draw = |width: f32| {
            let mut harness = harness(window, |app| {
                app.tab = Tab::Instances;
                app.instances_view = View::Inside(Part::Content(Kind::Resourcepack));
                with_instances(app, &[instance("w", &"W".repeat(32), "1.21.11")]);
            });
            harness.set_size(egui::vec2(width, 600.0));
            harness.run_steps(3);
            harness
        };
        // The menu may have buttons of the same names, further left.
        let rightmost = |harness: &Harness<'_, Option<TestApp>>, label: &str| {
            let all = harness.query_all_by_role_and_label(Role::Button, label).map(|node| node.rect());
            all.max_by(|a, b| a.left().total_cmp(&b.left())).expect("a button")
        };

        // Wide enough, the two share a line: the switch at its end.
        let harness = draw(1300.0);
        let (last_part, installed) = (rightmost(&harness, "Ajustes"), button(&harness, "Instaladas").rect());
        assert!((installed.center().y - last_part.center().y).abs() <= 1.0, "{installed:?} {last_part:?}");
        assert!(installed.left() >= last_part.right(), "the switch starts at {}, the parts end at {}", installed.left(), last_part.right());
        assert!(button(&harness, "Importar").rect().right() <= 1260.0);

        // In the smallest window the switch goes under the parts, as it does
        // in the starting one. The sheet's contents end 40 short of the window's 900.
        let harness = draw(900.0);
        let (last_part, installed) = (rightmost(&harness, "Ajustes"), button(&harness, "Instaladas").rect());
        assert!(last_part.right() <= 860.0, "the parts end at {}", last_part.right());
        assert!(installed.top() >= last_part.bottom(), "{installed:?} {last_part:?}");
        assert!(button(&harness, "Importar").rect().right() <= 860.0);

        // "Jogar" keeps its place beside a name too long for one line.
        let play = rightmost(&harness, "Jogar");
        assert!(play.right() <= 860.0, "Jogar ends at {}", play.right());
        let name = harness.query_all_by_label_contains("WWWW").find(|node| node.rect().left() > 214.0).expect("the name").rect();
        assert!(name.right() <= play.left(), "the name ends at {}, Jogar starts at {}", name.right(), play.left());
    }

    #[test]
    fn another_instance_taking_the_place_starts_at_its_first_part() {
        let ctx = egui::Context::default();
        let mut test = TestApp::new(&ctx);
        let app = &mut test.app;
        let list = |selected: &str| Event::Instances {
            list: two_of_the_network().into_iter().map(|instance| Listed { instance, mods: None, worlds: 0 }).collect(),
            selected: Some(selected.into()),
        };
        app.on_event(list("sobrevivencia"));
        app.instances_view = View::Inside(Part::Worlds);

        // The same one again (a rename, a mod added): the player stays where they are.
        app.on_event(list("sobrevivencia"));
        assert_eq!(app.instances_view, View::Inside(Part::Worlds));

        // The launcher moved to another one: its worlds were never asked for.
        app.on_event(list("criativo"));
        assert_eq!(app.instances_view, View::Inside(Part::Quickplay));

        app.instances_view = View::List;
        app.on_event(list("sobrevivencia"));
        assert_eq!(app.instances_view, View::List, "the list stays the list");
    }
}
