//! The window: the navigation sidebar, one screen on the dark sheet.

mod accounts;
mod instances;
mod logs;
pub mod model;
mod mods;
mod play;
mod quickplay;
mod servers;
mod skins;
#[cfg(test)]
mod testing;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::Duration,
};

use eframe::egui::{self, Align, Align2, Color32, Layout, Margin, Stroke};
use launcher::{
    account::{IS_DEV_CLIENT_ID, MICROSOFT_LOGIN},
    accounts::Accounts,
    backend::{Backend, Command, Event},
    curseforge,
    dirs::Dirs,
    games::GameId,
    icons::{IconRequest, SIDE as ICON_SIDE},
    mods::{Kind, Source},
    pack::{Pack, PackModSource, Published},
    skins::SIDE as HEAD_SIDE,
    update::Outcome,
    versions,
};
use uuid::Uuid;

use crate::theme::{self, Art};
use model::Model;

const WINDOW_TITLE: &str = "Péricles, o launcher";
/// How often the window is drawn again with nothing happening, for its times and its log.
const REFRESH_EVERY: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Play,
    Skins,
    Instances,
}

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Tab::Play => "Início",
            Tab::Skins => "Skins",
            Tab::Instances => "Instâncias",
        }
    }
}

pub fn run(dirs: Dirs, pack: Pack, exe: Option<PathBuf>) -> Result<(), String> {
    let viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_app_id("com.redescreen.launcher")
        .with_inner_size([1060.0, 690.0])
        .with_maximized(true)
        .with_min_inner_size([900.0, 600.0])
        .with_icon(theme::icon());
    let options = eframe::NativeOptions { viewport, ..Default::default() };

    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(move |creation| {
            theme::apply(&creation.egui_ctx);
            Ok(Box::new(App::new(&creation.egui_ctx, dirs, pack, exe)))
        }),
    )
    .map_err(|error| format!("não consegui abrir a janela: {error}"))
}

/// Development builds can open on another screen, to take pictures of each
/// one without clicking: `SCREEN_LAUNCHER_TAB=mods|texturas|shaders|buscar|instancias|quickplay|log|ajustes|skins`.
fn first_screen() -> (Tab, mods::View, instances::View) {
    use instances::{Part::{Content, Log, Quickplay, Settings}, View::{Inside, List}};
    let wanted = if cfg!(debug_assertions) { std::env::var("SCREEN_LAUNCHER_TAB").unwrap_or_default() } else { String::new() };
    match wanted.as_str() {
        "quickplay" => (Tab::Instances, mods::View::Installed, Inside(Quickplay)),
        "log" => (Tab::Instances, mods::View::Installed, Inside(Log)),
        "ajustes" => (Tab::Instances, mods::View::Installed, Inside(Settings)),
        "mods" => (Tab::Instances, mods::View::Installed, Inside(Content(Kind::Mod))),
        "texturas" => (Tab::Instances, mods::View::Installed, Inside(Content(Kind::Resourcepack))),
        "shaders" => (Tab::Instances, mods::View::Installed, Inside(Content(Kind::Shader))),
        "buscar" => (Tab::Instances, mods::View::Browse(Source::Modrinth), Inside(Content(Kind::Mod))),
        "instancias" => (Tab::Instances, mods::View::Installed, List),
        "skins" => (Tab::Skins, mods::View::Installed, List),
        _ => (Tab::Play, mods::View::Installed, List),
    }
}

struct App {
    backend: Backend,
    dirs: Dirs,
    pack: Pack,
    /// The file this program was started from, to update and to start again.
    exe: Option<PathBuf>,
    art: Art,
    model: Model,
    tab: Tab,
    mods_view: mods::View,
    /// The list of instances, or the inside of the selected one.
    instances_view: instances::View,
    servers: servers::List,
    quickplay: quickplay::Quickplay,
    home: play::Home,
    /// The pictures of the worlds the model has, by their folders.
    world_icons: HashMap<String, egui::TextureHandle>,
    /// The window that makes an instance, while it is open.
    new_instance: Option<instances::NewInstance>,
    /// The instance the window that asks before deleting is about, while it is open.
    deleting: Option<String>,
    /// The name being typed in an instance's settings.
    rename: instances::Typed,
    /// The Java options being typed there.
    flags: instances::Typed,
    /// What is chosen in the window that exports an instance, while it is open.
    exporting: Option<instances::Export>,
    /// The game whose log was picked in Log ao vivo.
    log_view: Option<GameId>,
    /// What is being looked for in that log.
    log_find: logs::Find,
    search_text: String,
    /// What is typed in a nick field of the Play screen.
    nick_text: String,
    /// The nick field is open on the Play screen.
    offline_form: bool,
    /// The window that creates an offline account is open, over whatever screen.
    offline_modal: bool,
    /// What is typed in that window. Its own text, so a nick half typed on the
    /// Play screen is not what it opens with.
    modal_nick: String,
    /// The nick field of that window takes the focus the next time it is drawn.
    focus_nick: bool,
    /// [`MICROSOFT_LOGIN`], kept here so tests can draw the screens of a build without it.
    microsoft_login: bool,
    /// To turn the heads and the icons the backend sends into pictures.
    ctx: egui::Context,
    /// The head of each account's skin, for the accounts that have one.
    heads: HashMap<Uuid, egui::TextureHandle>,
    /// Accounts whose head was already asked for, so each is asked for once.
    heads_asked: HashSet<Uuid>,
    /// The icon of each Modrinth project, under what it was asked for by: its id or its slug.
    icons: HashMap<String, egui::TextureHandle>,
    instance_icons: HashMap<String, egui::TextureHandle>,
    /// The picture inside each file of the player's own.
    file_icons: HashMap<(Kind, String), egui::TextureHandle>,
    closet: skins::Closet,
    /// The file of the player's whose row asks before deleting it.
    deleting_file: Option<(Kind, String)>,
    /// Whether this build can search CurseForge.
    curseforge: bool,
    /// The answer of the system's window for choosing files, while it is open.
    picking: Option<Receiver<Picked>>,
    /// Projects whose icon was already asked for, so each is asked for once.
    icons_asked: HashSet<String>,
    /// Whether anything outside this machine is asked for at all: heads and
    /// icons reach Mojang and Modrinth, so a test's window asks for none.
    network: bool,
}

impl App {
    fn new(ctx: &egui::Context, dirs: Dirs, pack: Pack, exe: Option<PathBuf>) -> App {
        let published = Published::configured(&dirs);
        let backend = Backend::start(dirs.clone(), pack.clone(), published, waker(ctx));
        backend.send(Command::LoadMods);
        backend.send(Command::RefreshPack);
        if let Some(exe) = &exe {
            backend.send(Command::CheckUpdate { exe: exe.clone() });
        }
        let mut app = App::with_backend(ctx, backend, dirs, pack, exe);
        app.network = true;
        app
    }

    /// The window's state around a backend that is already running. Sends nothing.
    fn with_backend(ctx: &egui::Context, backend: Backend, dirs: Dirs, pack: Pack, exe: Option<PathBuf>) -> App {
        // What an instance can be made for, as far as this machine knows
        // without asking: the pack's versions, and the list kept from the last time.
        let model = Model { versions: versions::kept(&dirs, &pack), ..Model::default() };
        let (tab, mods_view, _) = first_screen();
        App {
            backend,
            dirs,
            pack,
            exe,
            art: Art::load(ctx),
            model,
            tab,
            mods_view,
            instances_view: instances::View::List,
            servers: servers::List::default(),
            new_instance: None,
            deleting: None,
            rename: Default::default(),
            flags: Default::default(),
            exporting: None,
            log_view: None,
            log_find: logs::Find::default(),
            search_text: String::new(),
            nick_text: String::new(),
            offline_form: false,
            offline_modal: false,
            modal_nick: String::new(),
            focus_nick: false,
            microsoft_login: MICROSOFT_LOGIN,
            ctx: ctx.clone(),
            heads: HashMap::new(),
            heads_asked: HashSet::new(),
            icons: HashMap::new(),
            instance_icons: HashMap::new(),
            world_icons: HashMap::new(),
            quickplay: Default::default(),
            home: Default::default(),
            file_icons: HashMap::new(),
            closet: Default::default(),
            deleting_file: None,
            curseforge: curseforge::available(),
            picking: None,
            icons_asked: HashSet::new(),
            network: false,
        }
    }

    /// Opens the window that creates an offline account, empty and ready to type in.
    fn open_offline_modal(&mut self) {
        self.offline_modal = true;
        self.focus_nick = true;
        self.modal_nick.clear();
    }

    /// The Minecraft version the play button would open right now: the
    /// selected instance's. Before there is one, the pack's own.
    fn mc_version(&self) -> String {
        self.model.current().map_or_else(|| self.pack.default_version.clone(), |instance| instance.minecraft.clone())
    }

    /// The pack applies to the selected instance: its mods go in, and its
    /// server is there to be joined.
    fn covered(&self) -> bool {
        match self.model.current() {
            Some(instance) => instance.gets_pack(&self.pack),
            None => self.pack.covers(&self.mc_version()),
        }
    }

    fn take_events(&mut self) {
        while let Some(event) = self.backend.poll() {
            self.on_event(event);
        }
    }

    fn on_event(&mut self, event: Event) {
        // Each of these can put a project on screen that was not there before.
        let lists_changed = matches!(event, Event::Mods(_) | Event::Pack(_) | Event::Instances { .. } | Event::SearchResults { .. });
        match &event {
            Event::LoginUrl(Some(url)) => {
                if let Err(error) = open::that(url) {
                    log::warn!("não consegui abrir o navegador: {error}");
                }
            },
            Event::Accounts { list, .. } => {
                for uuid in self.heads_to_ask(list) {
                    self.backend.send(Command::LoadHead(uuid));
                }
            },
            Event::Head { account, pixels: Some(pixels) } if pixels.len() == HEAD_SIDE * HEAD_SIDE * 4 => {
                let image = egui::ColorImage::from_rgba_unmultiplied([HEAD_SIDE, HEAD_SIDE], pixels);
                // Eight pixels drawn much bigger: they stay squares, not a blur.
                let head = self.ctx.load_texture(format!("head-{account}"), image, egui::TextureOptions::NEAREST);
                self.heads.insert(*account, head);
            },
            Event::Head { account, .. } => {
                self.heads.remove(account);
            },
            Event::Icon { project, pixels } if pixels.len() == ICON_SIDE * ICON_SIDE * 4 => {
                let image = egui::ColorImage::from_rgba_unmultiplied([ICON_SIDE, ICON_SIDE], pixels);
                let icon = self.ctx.load_texture(format!("icon-{project}"), image, egui::TextureOptions::LINEAR);
                self.icons.insert(project.clone(), icon);
            },
            Event::Files(files) => {
                self.deleting_file = None;
                self.file_icons.clear();
                for file in files {
                    if let Some(pixels) = file.icon.as_ref().filter(|pixels| pixels.len() == ICON_SIDE * ICON_SIDE * 4) {
                        let image = egui::ColorImage::from_rgba_unmultiplied([ICON_SIDE, ICON_SIDE], pixels);
                        let icon = self.ctx.load_texture(format!("file-{}", file.filename), image, egui::TextureOptions::LINEAR);
                        self.file_icons.insert((file.kind, file.filename.clone()), icon);
                    }
                }
            },
            Event::Worlds { worlds, .. } => {
                self.world_icons.clear();
                for world in worlds {
                    if let Some(pixels) = world.icon.as_ref().filter(|pixels| pixels.len() == ICON_SIDE * ICON_SIDE * 4) {
                        let image = egui::ColorImage::from_rgba_unmultiplied([ICON_SIDE, ICON_SIDE], pixels);
                        let icon = self.ctx.load_texture(format!("world-{}", world.folder), image, egui::TextureOptions::LINEAR);
                        self.world_icons.insert(world.folder.clone(), icon);
                    }
                }
            },
            // A place the player just left is the latest one.
            Event::Games(games) if self.tab == Tab::Play && games.len() < self.model.games.len() => self.home.refresh(),
            // The one that just opened is the one being watched.
            Event::Games(games) if self.instances_view == instances::View::Inside(instances::Part::Log) => {
                let new = games.iter().find(|game| !self.model.games.iter().any(|known| known.id == game.id));
                if let Some(game) = new.filter(|game| self.model.selected.as_ref() == Some(&game.instance)) {
                    self.log_view = Some(game.id);
                }
            },
            // A game that closed may have left a new world, or played an old one.
            Event::Games(games) if games.len() < self.model.games.len() => {
                use instances::{Part::{Quickplay, Worlds}, View::Inside};
                if let (Inside(Quickplay | Worlds), Some(id)) = (self.instances_view, self.model.selected.clone()) {
                    self.backend.send(Command::LoadWorlds(id));
                }
            },
            Event::Skins(_) | Event::Wardrobe { .. } => self.closet.apply(&self.ctx, &event),
            Event::Servers { .. } => self.servers.apply(&self.ctx, &event),
            Event::ServerPing { .. } => {
                self.servers.apply(&self.ctx, &event);
                self.home.apply(&self.ctx, &event);
            },
            Event::Recent { .. } => self.home.apply(&self.ctx, &event),
            Event::Instances { selected, list } => {
                self.instance_icons.retain(|id, _| list.iter().any(|item| &item.instance.id == id));
                for item in list {
                    let id = &item.instance.id;
                    if !self.instance_icons.contains_key(id) {
                        instances::load_icon(self, id);
                    }
                }
                // Inside an instance, another one taking its place starts at its
                // first part: the worlds on screen were asked for the old one.
                if self.model.selected.is_none() && self.tab == Tab::Instances && selected.is_some() {
                    // Development shortcuts need the first instance before opening its content.
                    self.instances_view = first_screen().2;
                } else if *selected != self.model.selected && matches!(self.instances_view, instances::View::Inside(_)) {
                    self.instances_view = instances::View::Inside(instances::Part::Quickplay);
                }
            },
            Event::Imported(_) => {
                self.new_instance = None;
                self.tab = Tab::Instances;
                self.instances_view = instances::View::Inside(instances::Part::Quickplay);
                self.quickplay = Default::default();
            },
            Event::Pack(pack) => {
                self.pack = pack.clone();
                self.backend.send(Command::LoadMods);
            },
            _ => {},
        }
        self.model.apply(event);
        if lists_changed {
            let wanted = self.icons_wanted();
            let requests = self.icons_to_ask(wanted);
            if !requests.is_empty() {
                self.backend.send(Command::LoadIcons(requests));
            }
        }
    }

    /// Opens the system's window for choosing files to put in the selected
    /// instance. The answer comes whenever the player is done, for the
    /// instance that was on screen when they asked.
    fn pick_files(&mut self, kind: Kind) {
        let Some(instance) = self.model.current().map(|instance| instance.id.clone()) else {
            return;
        };
        let extension = kind.extension().trim_start_matches('.');
        self.pick("Importar", &[extension], move |paths| Picked::Send(Command::AddFiles { instance, kind, paths }));
    }

    /// Opens the system's window for choosing files that end in one of
    /// `extensions` and does what `wanted` makes of them.
    fn pick(&mut self, title: &str, extensions: &[&str], wanted: impl FnOnce(Vec<PathBuf>) -> Picked + Send + 'static) {
        if self.picking.is_some() {
            return;
        }
        let name = extensions.iter().map(|extension| format!(".{extension}")).collect::<Vec<_>>().join(", ");
        let chosen = rfd::AsyncFileDialog::new().set_title(title).add_filter(name, extensions).pick_files();
        self.wait_for_pick(async move {
            let paths: Vec<PathBuf> = chosen.await.into_iter().flatten().map(|file| file.path().to_path_buf()).collect();
            (!paths.is_empty()).then(|| wanted(paths))
        });
    }

    /// Opens the system's window for choosing where to save a file, called
    /// `name` until the player says otherwise.
    fn pick_target(&mut self, title: &str, name: &str, extension: &'static str, wanted: impl FnOnce(PathBuf) -> Picked + Send + 'static) {
        if self.picking.is_some() {
            return;
        }
        let file = format!("{name}.{extension}");
        let chosen = rfd::AsyncFileDialog::new().set_title(title).set_file_name(file).add_filter(format!(".{extension}"), &[extension]).save_file();
        self.wait_for_pick(async move {
            let mut path = chosen.await?.path().to_path_buf();
            if path.extension().is_none() {
                path.set_extension(extension);
            }
            Some(wanted(path))
        });
    }

    fn wait_for_pick(&mut self, picked: impl Future<Output = Option<Picked>> + Send + 'static) {
        let (sender, receiver) = channel();
        let wake = waker(&self.ctx);
        std::thread::spawn(move || {
            if let Some(picked) = futures_executor::block_on(picked) {
                let _ = sender.send(picked);
            }
            // Cancelled, the channel closes and says so.
            drop(sender);
            wake();
        });
        self.picking = Some(receiver);
    }

    fn take_picked(&mut self) {
        let Some(answer) = self.picking.as_ref().map(Receiver::try_recv) else {
            return;
        };
        if !matches!(answer, Err(TryRecvError::Empty)) {
            self.picking = None;
        }
        match answer {
            Ok(Picked::Send(command)) => self.backend.send(command),
            Ok(Picked::Icon { instance, path }) => instances::wear(self, &instance, &path),
            Ok(Picked::LogSaved { game, to }) => self.log_find.saved = Some((game, to)),
            Ok(Picked::Failed(message)) => self.model.error = Some(message),
            Err(_) => {},
        }
    }

    /// The accounts of `list` whose head was not asked for yet, each handed
    /// out once. An account that left the list loses its picture, and would be
    /// asked for again if it came back.
    fn heads_to_ask(&mut self, list: &Accounts) -> Vec<Uuid> {
        let listed: HashSet<Uuid> = list.accounts.iter().map(|account| account.uuid).collect();
        self.heads.retain(|uuid, _| listed.contains(uuid));
        self.heads_asked.retain(|uuid| listed.contains(uuid));
        if !self.network {
            return Vec::new();
        }
        list.accounts.iter().map(|account| account.uuid).filter(|uuid| self.heads_asked.insert(*uuid)).collect()
    }

    /// Every icon the content screen has a use for right now: what is
    /// installed (before the first play, what the pack will install), what the
    /// player added, and the search hits on screen. A hit comes with the
    /// address of its icon; a hit without one has no icon to ask for.
    fn icons_wanted(&self) -> Vec<IconRequest> {
        let version = self.mc_version();
        let mut projects: Vec<&str> = match &self.model.lock {
            Some(lock) => lock.entries.iter().chain(&lock.conflicts).map(|entry| entry.project_id.as_str()).collect(),
            None => {
                let slugs = self.pack.mods_for(&version).filter_map(|wanted| match &wanted.source {
                    PackModSource::Modrinth { modrinth, .. } => Some(modrinth.as_str()),
                    PackModSource::Url { .. } => None,
                });
                slugs.collect()
            },
        };
        let extras = self.model.extras();
        projects.extend(Kind::ALL.iter().flat_map(|kind| extras.of(*kind)).map(String::as_str));

        let installed = projects.into_iter().filter(|project| !hosted_by_the_pack(project)).map(|project| (project, None));
        let hits = self.model.search.hits.iter().filter_map(|hit| {
            let url = hit.icon_url.as_deref().filter(|url| !url.is_empty())?;
            Some((&*hit.project_id, Some(url)))
        });
        let mut seen = HashSet::new();
        installed
            .chain(hits)
            .filter(|(project, _)| seen.insert(*project))
            .map(|(project, url)| IconRequest { project: project.to_string(), url: url.map(str::to_string) })
            .collect()
    }

    /// Those of `wanted` not asked for yet, each handed out once.
    fn icons_to_ask(&mut self, wanted: Vec<IconRequest>) -> Vec<IconRequest> {
        if !self.network {
            return Vec::new();
        }
        wanted.into_iter().filter(|request| self.icons_asked.insert(request.project.clone())).collect()
    }

    /// The picture of a project on the content screen: its Modrinth icon once
    /// it arrived, and the Screen mark for what the pack hosts itself.
    fn icon_of(&self, project: &str) -> Option<&egui::TextureHandle> {
        if hosted_by_the_pack(project) {
            return Some(&self.art.mark);
        }
        self.icons.get(project)
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(egui::Image::from_texture(&self.art.slime).fit_to_exact_size(egui::Vec2::splat(44.0)));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(theme::bold("Péricles,", 22.0));
                ui.label(theme::bold("o launcher", 14.0).color(theme::PRIMARY));
            });
        });
        ui.add_space(20.0);

        self.update_notice(ui);
        self.nav_item(ui, Tab::Play, Icon::Home);
        self.nav_item(ui, Tab::Skins, Icon::Shirt);

        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            ui.add_space(4.0);
            ui.label(theme::text(concat!("v", env!("CARGO_PKG_VERSION")), 12.5).color(theme::white(0xc0)));
            if IS_DEV_CLIENT_ID {
                ui.label(theme::bold("build de desenvolvimento", 12.5).color(Color32::WHITE));
            }
            ui.with_layout(Layout::top_down(Align::LEFT), |ui| self.instance_menu(ui));
        });
    }

    fn instance_menu(&mut self, ui: &mut egui::Ui) {
        ui.add_space(14.0);
        let side = 22.0;
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), side), Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().interact_size.y = side;
            ui.spacing_mut().button_padding = egui::Vec2::ZERO;
            ui.add_space(12.0);
            let title = theme::bold("INSTÂNCIAS", 11.5).color(theme::white(0xd8)).extra_letter_spacing(1.2);
            if ui.add(egui::Button::new(title).frame(false)).on_hover_text("Ver todas as instâncias").clicked() {
                self.open_tab(Tab::Instances);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let add = ui.add(egui::Button::new("").min_size(egui::Vec2::splat(side)));
                add.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Adicionar instância"));
                let center = add.rect.center();
                for arm in [egui::vec2(4.5, 0.0), egui::vec2(0.0, 4.5)] {
                    ui.painter().line_segment([center - arm, center + arm], Stroke::new(1.7, theme::PRIMARY));
                }
                if add.on_hover_text("Adicionar instância").clicked() {
                    if let Some(command) = instances::open_new(self) {
                        self.backend.send(command);
                    }
                }
            });
        });
        let mut open = None;
        let inside = self.tab == Tab::Instances && matches!(self.instances_view, instances::View::Inside(_));
        egui::ScrollArea::vertical().id_salt("sidebar_instances").auto_shrink(false).show(ui, |ui| {
            for listed in &self.model.instances {
                let instance = &listed.instance;
                let selected = inside && self.model.selected.as_ref() == Some(&instance.id);
                let icon = instances::icon(self, &instance.id);
                let playing = self.model.is_open(&instance.id);
                let row = Self::menu_row(ui, &instance.name, Icon::Instance(icon.id()), selected, playing);
                let state = if playing { " · jogo aberto" } else { "" };
                if row.on_hover_text(format!("{} · {}{state}", instance.name, instance.runs())).clicked() {
                    open = Some(instance.id.clone());
                }
            }
        });
        if let Some(id) = open {
            if let Some(command) = instances::open(self, id) {
                self.backend.send(command);
            }
        }
    }

    /// A newer launcher: a green line above the menu, there only when there
    /// is one, that a click takes the player to.
    fn update_notice(&mut self, ui: &mut egui::Ui) {
        let (version, page) = match self.model.update.clone() {
            None | Some(Outcome::UpToDate) => return,
            Some(Outcome::Installed { version }) => (version, None),
            Some(Outcome::Manual { version, page }) => (version, Some(page)),
        };
        // Starting again closes this window, which a game still needs.
        let enabled = page.is_some() || self.model.idle();
        let hint = match page {
            Some(_) => "Não consegui atualizar sozinho. Abre a página da versão nova.",
            None => "Já baixei. Clique para reiniciar o launcher.",
        };
        let notice = ui
            .horizontal(|ui| {
                ui.add_space(12.0);
                let label = theme::bold(format!("Atualizar para v{version}"), 13.5).color(theme::GOOD);
                ui.add_enabled(enabled, egui::Button::new(label).frame(false))
            })
            .inner
            .on_hover_text(hint)
            .on_disabled_hover_text("Feche os jogos primeiro");
        ui.add_space(4.0);
        if !notice.clicked() {
            return;
        }
        match page {
            None => self.restart(ui.ctx()),
            Some(page) => {
                if let Err(error) = open::that(&page) {
                    log::warn!("não consegui abrir o navegador: {error}");
                }
            },
        }
    }

    /// Starts the executable again, now the new one, and closes this window.
    fn restart(&self, ctx: &egui::Context) {
        let Some(exe) = &self.exe else {
            return;
        };
        match std::process::Command::new(exe).spawn() {
            Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(error) => log::warn!("não consegui abrir o launcher novo ({}): {error}", exe.display()),
        }
    }

    fn nav_item(&mut self, ui: &mut egui::Ui, tab: Tab, icon: Icon) {
        if Self::menu_row(ui, tab.title(), icon, self.tab == tab, false).clicked() {
            self.open_tab(tab);
        }
    }

    /// `playing` puts the green light at the end of the row.
    fn menu_row(ui: &mut egui::Ui, title: &str, icon: Icon, selected: bool, playing: bool) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, title));

        let fill = match (selected, response.hovered()) {
            (true, _) => theme::faded(theme::PRIMARY, 42),
            (false, true) => theme::white(0x1c),
            (false, false) => Color32::TRANSPARENT,
        };
        let painter = ui.painter();
        painter.rect_filled(rect, 11.0, fill);
        let icon_rect = egui::Rect::from_center_size(egui::pos2(rect.left() + 22.0, rect.center().y), egui::Vec2::splat(18.0));
        let ink = if selected { theme::PRIMARY } else { theme::INK };
        icon.paint(painter, icon_rect, ink);
        let font = if selected { theme::bold_font(15.0) } else { egui::FontId::proportional(15.0) };
        let mut job = egui::text::LayoutJob::simple_singleline(title.to_owned(), font, ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width((rect.width() - if playing { 80.0 } else { 52.0 }).max(0.0));
        let text = painter.layout_job(job);
        painter.galley(egui::pos2(rect.left() + 44.0, rect.center().y - text.size().y / 2.0), text, ink);
        if playing {
            theme::playing_light(painter, egui::pos2(rect.right() - 18.0, rect.center().y));
        }
        response
    }

    /// Goes to a screen of the menu.
    fn open_tab(&mut self, tab: Tab) {
        if tab == Tab::Instances {
            // The list is what is on disk, where folders come and go by hand too.
            self.instances_view = instances::View::List;
            self.backend.send(Command::LoadInstances);
        }
        if tab == Tab::Play {
            self.home.refresh();
        }
        self.tab = tab;
    }

    /// The line at the top of the sheet: who is playing on the left, the account on the right.
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| accounts::menu(self, ui));
        });
        ui.add_space(16.0);
    }

    fn error_banner(&mut self, ui: &mut egui::Ui) {
        let Some(message) = self.model.error.clone() else {
            return;
        };
        egui::Frame::NONE
            .fill(theme::faded(theme::BAD, 26))
            .stroke(Stroke::new(1.0, theme::faded(theme::BAD, 110)))
            .corner_radius(14)
            .inner_margin(Margin::symmetric(16, 10))
            .show(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if ui.button("Fechar").clicked() {
                        self.model.error = None;
                    }
                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                        ui.add(egui::Label::new(message).wrap());
                    });
                });
            });
        ui.add_space(12.0);
    }

    /// Takes what the backend sent and what the player picked. Runs
    /// before every frame is drawn.
    fn tick(&mut self, ctx: &egui::Context) {
        self.take_events();
        self.take_picked();
        ctx.request_repaint_after(REFRESH_EVERY);
    }

    /// The whole window, on the root `Ui`.
    fn draw(&mut self, ui: &mut egui::Ui) {
        theme::paint_texture(ui, &self.art.frame, ui.max_rect(), 0);

        egui::Panel::left("menu")
            .exact_size(214.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.inner_margin(Margin { left: 18, right: 10, top: 16, bottom: 14 }))
            .show(ui, |ui| self.sidebar(ui));

        let sheet = egui::Frame::NONE
            .outer_margin(Margin { left: 0, right: 10, top: 10, bottom: 10 })
            .fill(theme::BG)
            .corner_radius(24)
            .inner_margin(Margin { left: 30, right: 30, top: 22, bottom: 8 });
        egui::CentralPanel::default().frame(sheet).show(ui, |ui| {
            self.top_bar(ui);
            self.error_banner(ui);
            match self.tab {
                Tab::Play => play::show(self, ui),
                Tab::Skins => skins::show(self, ui),
                Tab::Instances => instances::show(self, ui),
            }
        });
        accounts::offline_modal(self, ui);
        instances::new_modal(self, ui);
        instances::delete_modal(self, ui);
        instances::export_modal(self, ui);
    }
}

/// eframe's frame handle is not needed: both halves live on `App` itself, so
/// tests can run them without a window.
impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

/// What comes of a window of the system's for choosing files.
enum Picked {
    Send(Command),
    /// A picture for that instance.
    Icon { instance: String, path: PathBuf },
    /// The log of that game is in that file.
    LogSaved { game: GameId, to: PathBuf },
    /// What went wrong, for the player to read.
    Failed(String),
}

/// A mod the pack downloads from an address of its own is not a Modrinth
/// project: the lock names it `url:<file>`.
fn hosted_by_the_pack(project: &str) -> bool {
    project.starts_with("url:")
}

/// Asks for a new frame; the backend calls it after every event.
fn waker(ctx: &egui::Context) -> impl Fn() + Send + Sync + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}

/// The big title of a screen, a line under it, and room on the right for
/// whatever the screen wants there, level with that line. The right side goes
/// in first, so a long line wraps in the room it leaves instead of running
/// under it.
fn heading(ui: &mut egui::Ui, title: &str, subtitle: &str, right: impl FnOnce(&mut egui::Ui)) {
    let (title, subtitle) = (theme::bold(title, 36.0), theme::muted(subtitle, 15.0));
    let first_line = ui.ctx().fonts_mut(|fonts| fonts.row_height(&theme::bold_font(36.0)) + fonts.row_height(&egui::FontId::proportional(15.0)));
    let room = ui.available_rect_before_wrap();

    let controls_room = room.with_max_y(room.top() + first_line);
    let mut controls = ui.new_child(egui::UiBuilder::new().max_rect(controls_room).layout(Layout::right_to_left(Align::Max)));
    right(&mut controls);
    let controls = controls.min_rect();

    let text_right = if controls.width() > 0.0 { controls.left() - ui.spacing().item_spacing.x } else { room.right() };
    let mut text = ui.new_child(egui::UiBuilder::new().max_rect(room.with_max_x(text_right)).layout(Layout::top_down(Align::Min)));
    text.spacing_mut().item_spacing.y = 0.0;
    text.label(title);
    text.add(egui::Label::new(subtitle).wrap());

    ui.advance_cursor_after_rect(text.min_rect() | controls);
    ui.add_space(14.0);
}

/// An outlined capsule, for the account.
fn pill_frame() -> egui::Frame {
    egui::Frame::NONE.stroke(Stroke::new(1.0, theme::HAIRLINE_2)).corner_radius(255).inner_margin(Margin::symmetric(14, 7))
}

/// A small outlined label.
fn tag(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::NONE
        .fill(theme::faded(color, 28))
        .corner_radius(255)
        .inner_margin(Margin::symmetric(9, 2))
        .show(ui, |ui| ui.label(theme::bold(text, 12.0).color(color)));
}

/// The picture at the start of a row: `texture`, or the initial of `name` on
/// a quiet square while there is none (no icon, or not fetched yet). It
/// takes the same room either way, so nothing moves when the picture arrives.
fn picture(ui: &mut egui::Ui, side: f32, texture: Option<&egui::TextureHandle>, name: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
    let radius = side * 0.25;
    match texture {
        Some(texture) => theme::paint_texture(ui, texture, rect, radius as u8),
        None => {
            let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            ui.painter().rect_filled(rect, radius, theme::SURFACE_2);
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, initial, theme::bold_font(side * 0.5), theme::MUTED);
        },
    }
}

/// A row of choices where one is picked, like the panel's tabs.
fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str)]) {
    segmented_where(ui, value, options, |_| true);
}

/// [`segmented`], where only the choices `enabled` says yes to can be picked.
fn segmented_where<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str)], enabled: impl Fn(&T) -> bool) {
    egui::Frame::NONE
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::HAIRLINE))
        .corner_radius(13)
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                // Next to a title the row is filled from the right, so the first choice goes in last.
                let mut ordered: Vec<_> = options.iter().collect();
                if ui.layout().prefer_right_to_left() {
                    ordered.reverse();
                }
                for (option, label) in ordered {
                    let selected = *value == *option;
                    let text = if selected { theme::bold(*label, 13.5) } else { theme::muted(*label, 13.5) };
                    let fill = if selected { theme::SURFACE_2 } else { Color32::TRANSPARENT };
                    let button = egui::Button::new(text).fill(fill).stroke(Stroke::NONE).corner_radius(9);
                    if ui.add_enabled(enabled(option), button).clicked() {
                        *value = *option;
                    }
                }
            });
        });
}

/// How wide [`segmented`] draws these choices, at the most: each label is
/// measured as the picked one, which is the bold one.
fn segmented_width<T>(ui: &egui::Ui, options: &[(T, &str)]) -> f32 {
    let padding = ui.spacing().button_padding.x * 2.0;
    let label = |text: &str| ui.painter().layout_no_wrap(text.to_string(), theme::bold_font(13.5), theme::INK).size().x;
    let buttons: f32 = options.iter().map(|(_, text)| label(text) + padding).sum();
    // Between the buttons, and the frame around them: its margin and its line.
    buttons + 2.0 * options.len().saturating_sub(1) as f32 + 2.0 * (4.0 + 1.0)
}

/// What the launcher is busy with on the dark sheet, as a bar when it can be counted.
fn progress(ui: &mut egui::Ui, model: &Model) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let Some(progress) = &model.progress else {
            ui.spinner();
            return;
        };
        ui.horizontal(|ui| {
            ui.label(theme::bold(format!("{}…", progress.label), 14.5));
            if progress.total > 0 {
                ui.label(theme::muted(format!("{} de {}", progress.done, progress.total), 13.0));
            } else {
                ui.spinner();
            }
        });
        if progress.total > 0 {
            let fraction = progress.done as f32 / progress.total as f32;
            theme::progress_bar(ui, fraction, ui.available_width(), theme::FILL_2, theme::PRIMARY);
        }
    });
    ui.add_space(6.0);
}

/// Menu pictures, with line icons drawn on a 24 by 24 grid.
#[derive(Clone, Copy)]
enum Icon {
    Home,
    Shirt,
    Instance(egui::TextureId),
    /// The mark beside the selected account. None of the fonts has `✓`.
    Check,
}

impl Icon {
    fn paint(self, painter: &egui::Painter, rect: egui::Rect, color: Color32) {
        let stroke = Stroke::new(1.7, color);
        let unit = rect.width() / 24.0;
        let at = |x: f32, y: f32| rect.min + egui::vec2(x, y) * unit;
        match self {
            Icon::Home => {
                let house = [(3.5, 11.5), (12.0, 4.0), (20.5, 11.5), (18.0, 11.5), (18.0, 20.0), (6.0, 20.0), (6.0, 11.5)];
                painter.add(egui::Shape::closed_line(house.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
            },
            Icon::Check => {
                painter.add(egui::Shape::line(vec![at(4.5, 12.5), at(9.5, 17.5), at(19.5, 6.5)], Stroke::new(2.2, color)));
            },
            Icon::Instance(texture) => {
                let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                painter.image(texture, rect.expand(2.0), uv, Color32::WHITE);
            },
            Icon::Shirt => {
                let outline = [
                    (8.5, 4.0), (10.0, 6.0), (14.0, 6.0), (15.5, 4.0), (21.0, 7.5), (19.0, 12.0), (16.5, 11.0), (16.5, 20.5), (7.5, 20.5),
                    (7.5, 11.0), (5.0, 12.0), (3.0, 7.5),
                ];
                painter.add(egui::Shape::closed_line(outline.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
            },
        }
    }
}
