//! The window: the navigation sidebar, one screen on the dark sheet.

mod accounts;
mod instances;
mod logs;
pub mod model;
mod mods;
mod play;
mod settings;
mod servers;
#[cfg(test)]
mod testing;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Duration, Instant},
};

use eframe::egui::{self, Align, Align2, Color32, Layout, Margin, Stroke};
use launcher::{
    account::{IS_DEV_CLIENT_ID, MICROSOFT_LOGIN},
    accounts::Accounts,
    backend::{Backend, Command, Event},
    dirs::Dirs,
    icons::{IconRequest, SIDE as ICON_SIDE},
    mods::Kind,
    pack::{Pack, PackModSource, Published},
    skins::SIDE as HEAD_SIDE,
    update::Outcome,
    versions,
};
use uuid::Uuid;

use crate::theme::{self, Art};
use model::{LogView, Model, ServerStatus};

const WINDOW_TITLE: &str = "Screen Launcher";
const PING_EVERY: Duration = Duration::from_secs(30);
/// The network's store, opened in the player's browser.
const STORE_URL: &str = "https://loja.redescreen.com";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Play,
    Instances,
    Logs,
    Settings,
}

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Tab::Play => "Jogar",
            Tab::Instances => "Instâncias",
            Tab::Logs => "Logs",
            Tab::Settings => "Ajustes",
        }
    }
}

pub fn run(dirs: Dirs, pack: Pack, exe: Option<PathBuf>) -> Result<(), String> {
    let viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_app_id("com.redescreen.launcher")
        .with_inner_size([1060.0, 690.0])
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
/// one without clicking: `SCREEN_LAUNCHER_TAB=mods|texturas|shaders|buscar|instancias|logs|ajustes`.
fn first_screen() -> (Tab, mods::View, instances::View) {
    use instances::{Part::Content, View::{Inside, List}};
    let wanted = if cfg!(debug_assertions) { std::env::var("SCREEN_LAUNCHER_TAB").unwrap_or_default() } else { String::new() };
    match wanted.as_str() {
        "mods" => (Tab::Instances, mods::View::Installed, Inside(Content(Kind::Mod))),
        "texturas" => (Tab::Instances, mods::View::Installed, Inside(Content(Kind::Resourcepack))),
        "shaders" => (Tab::Instances, mods::View::Installed, Inside(Content(Kind::Shader))),
        "buscar" => (Tab::Instances, mods::View::Modrinth, Inside(Content(Kind::Mod))),
        "instancias" => (Tab::Instances, mods::View::Installed, List),
        "logs" => (Tab::Logs, mods::View::Installed, List),
        "ajustes" => (Tab::Settings, mods::View::Installed, List),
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
    /// The window that makes an instance, while it is open.
    new_instance: Option<instances::NewInstance>,
    /// The instance the window that asks before deleting is about, while it is open.
    deleting: Option<String>,
    /// The name being typed in an instance's settings.
    rename: instances::Rename,
    /// Whose log the Logs screen shows.
    log_view: LogView,
    last_ping: Instant,
    search_text: String,
    java_text: String,
    /// What is typed in a nick field (the Play screen's or the Settings one).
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
        backend.send(Command::Ping);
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
            rename: instances::Rename::default(),
            log_view: LogView::Launcher,
            last_ping: Instant::now(),
            search_text: String::new(),
            java_text: String::new(),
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
        self.pack.covers(&self.mc_version())
    }

    fn save_config(&self) {
        self.backend.send(Command::SaveConfig(self.model.config.clone()));
    }

    fn take_events(&mut self) {
        for line in crate::logbuf::LAUNCHER_LOG.take() {
            self.model.apply(Event::Log { game: None, line });
        }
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
            Event::Config(config) => {
                self.java_text = config.java_path.as_ref().map(|path| path.display().to_string()).unwrap_or_default();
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
            Event::Servers { .. } | Event::ServerPing { .. } => self.servers.apply(&self.ctx, &event),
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
                    self.instances_view = instances::View::Inside(instances::Part::Content(Kind::Mod));
                }
            },
            Event::Pack(pack) => {
                // The server or the version in effect may have changed with it.
                self.pack = pack.clone();
                self.backend.send(Command::Ping);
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
        let logo = self.art.logo.resolution_vec2();
        ui.add(egui::Image::from_texture(&self.art.logo).fit_to_exact_size(logo * (40.0 / logo.y)));
        ui.add_space(20.0);

        self.nav_item(ui, Tab::Play, Icon::Play);
        link_item(ui, "Loja", Icon::Bag, STORE_URL);
        section(ui, "LAUNCHER");
        self.nav_item(ui, Tab::Logs, Icon::Lines);
        self.nav_item(ui, Tab::Settings, Icon::Sliders);

        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            ui.add_space(4.0);
            ui.label(theme::text(concat!("v", env!("CARGO_PKG_VERSION")), 12.5).color(theme::white(0xc0)));
            if IS_DEV_CLIENT_ID {
                ui.label(theme::bold("build de desenvolvimento", 12.5).color(Color32::WHITE));
            }
            self.update_notice(ui);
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
                    self.new_instance = Some(instances::NewInstance::new(self));
                    if self.network {
                        self.backend.send(Command::LoadVersions);
                    }
                }
            });
        });
        let mut open = None;
        egui::ScrollArea::vertical().id_salt("sidebar_instances").auto_shrink(false).show(ui, |ui| {
            for listed in &self.model.instances {
                let instance = &listed.instance;
                let selected = self.model.selected.as_ref() == Some(&instance.id);
                let icon = instances::icon(self, &instance.id);
                let row = Self::menu_row(ui, &instance.name, Icon::Instance(icon.id()), selected);
                if row.on_hover_text(format!("{} · Fabric {}", instance.name, instance.minecraft)).clicked() {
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

    /// A newer launcher, at the foot of the menu. Laid out from the bottom,
    /// so what is added first ends up lowest.
    fn update_notice(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width() - 8.0;
        match self.model.update.clone() {
            None | Some(Outcome::UpToDate) => {},
            Some(Outcome::Installed { version }) => {
                ui.add_space(8.0);
                ui.label(theme::text(format!("v{version} instalada"), 12.5).color(theme::white(0xd8)));
                let idle = self.model.idle();
                let restart = ui
                    .add_enabled(idle, theme::menu_button("Reiniciar para atualizar", width))
                    .on_disabled_hover_text("Feche os jogos primeiro");
                if restart.clicked() {
                    self.restart(ui.ctx());
                }
            },
            Some(Outcome::Manual { version, page }) => {
                ui.add_space(8.0);
                let download = ui
                    .add(theme::menu_quiet_button(&format!("Baixar v{version}"), width))
                    .on_hover_text("Não consegui atualizar sozinho. Abre a página da versão nova.");
                if download.clicked()
                    && let Err(error) = open::that(&page)
                {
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
        if Self::menu_row(ui, tab.title(), icon, self.tab == tab).clicked() {
            self.open_tab(tab);
        }
    }

    fn menu_row(ui: &mut egui::Ui, title: &str, icon: Icon, selected: bool) -> egui::Response {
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
        job.wrap = egui::text::TextWrapping::truncate_at_width((rect.width() - 52.0).max(0.0));
        let text = painter.layout_job(job);
        painter.galley(egui::pos2(rect.left() + 44.0, rect.center().y - text.size().y / 2.0), text, ink);
        response
    }

    /// Goes to a screen of the menu.
    fn open_tab(&mut self, tab: Tab) {
        if tab == Tab::Instances {
            // The list is what is on disk, where folders come and go by hand too.
            self.instances_view = instances::View::List;
            self.backend.send(Command::LoadInstances);
        }
        self.tab = tab;
    }

    /// The line at the top of the sheet: who is playing on the left, the account on the right.
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            pill(ui, |ui| match &self.model.server {
                ServerStatus::Checking => {
                    ui.label(theme::muted("conferindo o servidor…", 13.5));
                },
                ServerStatus::Offline => {
                    theme::dot(ui, theme::BAD);
                    ui.label(theme::bold("servidor sem resposta", 13.5).color(theme::BAD));
                },
                ServerStatus::Online(ping) => {
                    ui.label(theme::bold(ping.online.to_string(), 13.5));
                    ui.label(theme::muted("jogando", 13.5));
                    divider(ui);
                    ui.label(theme::muted(format!("{} ms", ping.latency_ms), 13.5));
                },
            });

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

    /// Takes what the backend sent and pings the server now and then. Runs
    /// before every frame is drawn.
    fn tick(&mut self, ctx: &egui::Context) {
        self.take_events();
        if self.last_ping.elapsed() >= PING_EVERY {
            self.backend.send(Command::Ping);
            self.last_ping = Instant::now();
        }
        ctx.request_repaint_after(PING_EVERY.saturating_sub(self.last_ping.elapsed()));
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
                Tab::Instances => instances::show(self, ui),
                Tab::Logs => logs::show(self, ui),
                Tab::Settings => settings::show(self, ui),
            }
        });
        accounts::offline_modal(self, ui);
        instances::new_modal(self, ui);
        instances::delete_modal(self, ui);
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

/// A menu entry that leaves the launcher: it opens `url` in the browser.
/// The arrow at the end tells it apart from the screens.
fn link_item(ui: &mut egui::Ui, title: &str, icon: Icon, url: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, title));
    let response = response.on_hover_text(url);

    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 11.0, theme::white(0x1c));
    }
    let icon_rect = egui::Rect::from_center_size(egui::pos2(rect.left() + 22.0, rect.center().y), egui::Vec2::splat(18.0));
    icon.paint(painter, icon_rect, theme::INK);
    painter.text(egui::pos2(rect.left() + 44.0, rect.center().y), Align2::LEFT_CENTER, title, egui::FontId::proportional(15.0), theme::INK);
    let arrow_rect = egui::Rect::from_center_size(egui::pos2(rect.right() - 18.0, rect.center().y), egui::Vec2::splat(12.0));
    Icon::Outward.paint(painter, arrow_rect, theme::white(0x90));

    if response.clicked()
        && let Err(error) = open::that(url)
    {
        log::warn!("não consegui abrir o navegador: {error}");
    }
}

/// A small label over a group of menu entries.
fn section(ui: &mut egui::Ui, label: &str) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(theme::bold(label, 11.5).color(theme::white(0xd8)).extra_letter_spacing(1.2));
    });
    ui.add_space(2.0);
}

/// An outlined capsule, for the status line and the account.
fn pill<R>(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    pill_frame()
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            ui.horizontal(contents).inner
        })
        .inner
}

/// The capsule's outline, for a pill that does more than show its contents.
fn pill_frame() -> egui::Frame {
    egui::Frame::NONE.stroke(Stroke::new(1.0, theme::HAIRLINE_2)).corner_radius(255).inner_margin(Margin::symmetric(14, 7))
}

fn divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(1.0, 14.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme::HAIRLINE_2);
}

/// A small outlined label, for things like "do pack".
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
                    if ui.add(button).clicked() {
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
    Play,
    Bag,
    Lines,
    Instance(egui::TextureId),
    Sliders,
    /// An arrow pointing up and out, for what opens in the browser.
    Outward,
    /// The mark beside the selected account. None of the fonts has `✓`.
    Check,
}

impl Icon {
    fn paint(self, painter: &egui::Painter, rect: egui::Rect, color: Color32) {
        let stroke = Stroke::new(1.7, color);
        let unit = rect.width() / 24.0;
        let at = |x: f32, y: f32| rect.min + egui::vec2(x, y) * unit;
        let line = |from: (f32, f32), to: (f32, f32)| {
            painter.line_segment([at(from.0, from.1), at(to.0, to.1)], stroke);
        };
        match self {
            Icon::Play => {
                painter.add(egui::Shape::closed_line(vec![at(7.0, 4.0), at(20.0, 12.0), at(7.0, 20.0)], stroke));
            },
            Icon::Bag => {
                painter.add(egui::Shape::closed_line(
                    vec![at(4.5, 8.0), at(19.5, 8.0), at(20.5, 20.5), at(3.5, 20.5)],
                    stroke,
                ));
                painter.add(egui::Shape::line(vec![at(8.5, 11.0), at(8.5, 6.5), at(10.0, 4.0), at(14.0, 4.0), at(15.5, 6.5), at(15.5, 11.0)], stroke));
            },
            Icon::Check => {
                painter.add(egui::Shape::line(vec![at(4.5, 12.5), at(9.5, 17.5), at(19.5, 6.5)], Stroke::new(2.2, color)));
            },
            Icon::Outward => {
                line((6.0, 18.0), (18.0, 6.0));
                line((9.0, 6.0), (18.0, 6.0));
                line((18.0, 6.0), (18.0, 15.0));
            },
            Icon::Instance(texture) => {
                let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                painter.image(texture, rect.expand(2.0), uv, Color32::WHITE);
            },
            Icon::Lines => {
                line((4.0, 6.0), (20.0, 6.0));
                line((4.0, 12.0), (20.0, 12.0));
                line((4.0, 18.0), (14.0, 18.0));
            },
            Icon::Sliders => {
                line((3.0, 7.0), (11.0, 7.0));
                line((19.0, 7.0), (21.0, 7.0));
                painter.circle_stroke(at(15.0, 7.0), 3.0 * unit, stroke);
                line((3.0, 17.0), (5.0, 17.0));
                line((13.0, 17.0), (21.0, 17.0));
                painter.circle_stroke(at(9.0, 17.0), 3.0 * unit, stroke);
            },
        }
    }
}
