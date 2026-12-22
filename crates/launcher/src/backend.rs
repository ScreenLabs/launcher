//! The launcher without a window: takes [`Command`]s, answers with [`Event`]s.
//!
//! It runs on its own thread with its own async runtime, so nothing here ever
//! blocks whoever is drawing the interface.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::Duration,
    sync::{
        Arc, Mutex,
    },
};

use schema::modrinth::ModrinthSearchResult;
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, BufReader},
    sync::{Notify, mpsc::UnboundedSender},
};
use uuid::Uuid;

use crate::{
    account::{self, AccountError},
    accounts::{Account, Accounts},
    config::Config,
    dirs::Dirs,
    games::{GameId, GameInfo, Games},
    running::{self, Process, Record, Tail},
    http,
    icons::{self, IconRequest, Modrinth},
    install::{self, Progress, ProgressUpdate},
    instances::{self, Instance, InstanceError, Listed, World},
    launch::{self, LaunchOptions, QuickPlay, Session},
    loader::{self, Loader, LoaderError},
    local::{self, LocalFile},
    mods::{self, Kind, Lock, ModsError, Source},
    pack::{Pack, Published},
    ping::{self, PingResult},
    recent::{self, Place, Recent},
    servers::{self, ServerListChange},
    share::{self, Part},
    skins::{self, Mojang},
    update::{self, Outcome},
    versions::{self, Offered, Sources},
    wardrobe::{self, Change, Services, Skin, Wardrobe, WardrobeError},
};

/// How many places the first screen shows.
const RECENT: usize = 6;

/// What a command that needs an instance says before there is one.
const NO_INSTANCE: &str = "Nenhuma instância ainda. Crie uma para continuar.";

#[derive(Clone, Debug)]
pub enum Command {
    /// Adds a Microsoft account, or logs an existing one in again.
    Login,
    AddOffline(String),
    SelectAccount(Uuid),
    RemoveAccount(Uuid),
    /// Find the head of that account's skin; answers with [`Event::Head`],
    /// first with the one kept from last time, then with a newer one if any.
    LoadHead(Uuid),
    /// Ask what that Microsoft account wears and has; answers with
    /// [`Event::Skins`] and [`Event::Wardrobe`].
    LoadWardrobe(Uuid),
    /// Change what that account wears, on Mojang's side. Same answers.
    Wear { account: Uuid, change: Change },
    /// Put skin files in the player's collection; answers with [`Event::Skins`].
    AddSkins(Vec<PathBuf>),
    /// Take a skin out of it. Same answer.
    RemoveSkin(String),
    /// Find the icons of those Modrinth projects; answers with one
    /// [`Event::Icon`] per icon found, first the one kept from last time,
    /// then a newer one if any.
    LoadIcons(Vec<IconRequest>),
    /// Prepare everything and start a game for `account` in the selected
    /// instance, at the main menu.
    Play { account: Uuid },
    /// Close that game. A game that is not open is nothing to do.
    Kill(GameId),
    /// Show what is installed in the selected instance, without touching the network.
    LoadMods,
    /// Look for newer builds of every mod and install them.
    RefreshMods,
    Search { source: Source, kind: Kind, query: String, offset: usize },
    /// Put a project of that kind in the selected instance, and install it.
    Add { kind: Kind, project: String },
    /// Take a project out of the selected instance, one of the pack included.
    Remove { kind: Kind, project: String },
    /// Turn something the launcher installed on or off, by its [`mods::LockEntry::key`].
    SetEnabled { project: String, enabled: bool },
    /// Put back every mod of the pack the player removed.
    RestoreMods,
    /// Copy files of the player's into that instance.
    AddFiles { instance: String, kind: Kind, paths: Vec<PathBuf> },
    /// Turn a file of the player's own on or off, or delete it.
    SetFileEnabled { kind: Kind, filename: String, enabled: bool },
    DeleteFile { kind: Kind, filename: String, disabled: bool },
    /// Everything but the selected instance, which only the commands below change.
    SaveConfig(Config),
    /// Read the published pack again; answers with [`Event::Pack`] if it
    /// changed. The instances stay as they are.
    RefreshPack,
    /// Read the instances from disk again; answers with [`Event::Instances`].
    LoadInstances,
    /// Work on that instance, by the name of its folder.
    SelectInstance(String),
    /// A new instance for that Minecraft version, selected right away.
    CreateInstance { name: String, minecraft: String, loader: Loader },
    /// Get the files of that Minecraft version in the background, so its
    /// first game opens sooner. Says nothing: a game being opened takes over.
    PreloadGame { minecraft: String, loader: Loader },
    RenameInstance { id: String, name: String },
    /// Memory for that instance's game; `None` goes back to the one in the settings.
    SetInstanceMemory { id: String, memory_mb: Option<u32> },
    /// Java options for that instance's game, as typed.
    SetInstanceFlags { id: String, jvm_args: String },
    /// Open that instance with another loader, with the mods made for it.
    SetInstanceLoader { id: String, loader: Loader },
    /// Delete that instance's folder, worlds and all.
    DeleteInstance(String),
    /// Write the chosen parts of that instance to a file; answers with
    /// [`Event::Exported`].
    ExportInstance { id: String, parts: Vec<Part>, to: PathBuf },
    /// Bring in an instance someone exported, selected right away; answers
    /// with [`Event::Imported`].
    ImportInstance(PathBuf),
    /// Ask which Minecraft versions an instance can be made for; answers
    /// with [`Event::Versions`].
    LoadVersions,
    /// List that instance's worlds; answers with [`Event::Worlds`].
    LoadWorlds(String),
    LoadServers { instance: String, request: Uuid },
    /// Find where the player was last, in every instance; answers with
    /// [`Event::Recent`] and one [`Event::ServerPing`] per server in it.
    LoadRecent { request: Uuid },
    /// Take a place off the recent ones, until the player goes back to it.
    ForgetRecent { instance: String, place: Place },
    EditServers { instance: String, request: Uuid, expected: Vec<(String, String)>, edit: servers::Edit },
    Join { account: Uuid, instance: String, address: String },
    /// Open the game straight into a world: `folder` is its folder in `saves/`.
    PlayWorld { account: Uuid, instance: String, folder: String },
    /// Look for a newer launcher and put it where `exe`, the running
    /// executable, is. Answers with [`Event::Update`] when there is one.
    CheckUpdate { exe: PathBuf },
}

#[derive(Clone, Debug)]
pub enum Event {
    Config(Config),
    /// The accounts as they are now, and those whose session no longer works.
    Accounts { list: Accounts, expired: Vec<Uuid> },
    /// The head of an account's skin: 8 by 8 pixels, RGBA. `None`: it has none.
    Head { account: Uuid, pixels: Option<Vec<u8>> },
    /// The player's collection of skins, sent whole whenever it changes.
    Skins(Vec<Skin>),
    /// What an account wears and has. `None`: Mojang did not say, and an
    /// [`Event::Error`] says why.
    Wardrobe { account: Uuid, found: Option<Wardrobe> },
    /// A project's icon: 64 by 64 pixels, RGBA. A project without one sends nothing.
    Icon { project: String, pixels: Vec<u8> },
    /// `Some`: the Microsoft page the player has to open to log in.
    /// `None`: the login ended, either way.
    LoginUrl(Option<String>),
    Progress { label: String, done: u64, total: u64 },
    /// True while the launcher prepares something (a game or the mods);
    /// only one thing is prepared at a time.
    Busy(bool),
    /// Every open game, sent whole whenever the list changes. A game is in
    /// it before any [`Event::Log`] line of its own is sent.
    Games(Vec<GameInfo>),
    /// One line of output: `game` is the game it came from, `None` the
    /// launcher itself. Game lines come without the account token.
    Log { game: Option<GameId>, line: String },
    Error(String),
    Servers { request: Uuid, entries: Option<Vec<(String, String)>> },
    /// The latest first.
    Recent { request: Uuid, places: Vec<Recent> },
    ServerPing { request: Uuid, index: usize, status: Option<PingResult> },
    Mods(Option<Lock>),
    /// The player's own files in the selected instance. Sent before the
    /// [`Event::Mods`] they go with, and only when they changed.
    Files(Vec<LocalFile>),
    SearchResults { source: Source, kind: Kind, query: String, offset: usize, result: ModrinthSearchResult },
    /// The pack in effect changed: a newer one was published.
    Pack(Pack),
    /// Every instance as it is on disk, sent whole whenever one changes, and
    /// the one the launcher works on.
    Instances { list: Vec<Listed>, selected: Option<String> },
    Exported { instance: String, to: PathBuf },
    /// The instance that came in, by the name of its folder.
    Imported(String),
    /// The Minecraft versions an instance can be made for.
    Versions(Vec<Offered>),
    Worlds { instance: String, worlds: Vec<World>, screenshots: usize },
    /// There is a newer launcher: already in place, or to be downloaded by hand.
    Update(Outcome),
}

#[derive(thiserror::Error, Debug)]
pub enum LaunchError {
    #[error(transparent)]
    Account(#[from] AccountError),
    #[error(transparent)]
    Loader(#[from] LoaderError),
    #[error(transparent)]
    Mods(#[from] ModsError),
    #[error("{NO_INSTANCE}")]
    NoInstance,
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("não consegui iniciar o Java ({java}): {source}")]
    Spawn { java: PathBuf, source: std::io::Error },
}

pub struct Launched {
    pub child: tokio::process::Child,
    /// The instance the game runs in.
    pub instance: Instance,
    pub loader_version: Option<String>,
    pub lock: Lock,
}

/// Gives a new instance's game folder the `options.txt` of the instance
/// `from`, the one played last, so the player does not set everything up
/// again. Never replaces one that is already there.
pub(crate) fn seed_options(dirs: &Dirs, id: &str, from: Option<&str>) -> std::io::Result<bool> {
    let Some(from) = from.filter(|from| *from != id) else {
        return Ok(false);
    };
    let source = dirs.instance(from).join("options.txt");
    let target = dirs.instance(id).join("options.txt");
    if target.exists() || !source.is_file() {
        return Ok(false);
    }
    std::fs::create_dir_all(dirs.instance(id))?;
    std::fs::copy(source, target)?;
    Ok(true)
}

/// Everything the game needs, on disk and checked.
pub struct Prepared {
    pub instance: Instance,
    pub version: schema::version::MinecraftVersion,
    pub files: install::GameFiles,
    /// The version of Forge or NeoForge it got.
    pub loader_version: Option<String>,
    /// The instance's game folder.
    pub folder: PathBuf,
    pub lock: Lock,
}

/// Version files, Java, mods and the server list for `instance`.
/// `options_from` is the instance whose `options.txt` a new one starts
/// with. `frozen`: a game is open in this instance, so its mods and server
/// list are left as they are (see [`prepare_instance`]).
pub async fn prepare(
    client: &reqwest::Client,
    dirs: &Dirs,
    pack: &Pack,
    config: &Config,
    instance: &Instance,
    options_from: Option<&str>,
    frozen: bool,
    progress: &Progress,
) -> Result<Prepared, LaunchError> {
    progress(ProgressUpdate { label: "Conferindo a versão", done: 0, total: 0 });
    let kept = instance.loader_version.as_deref();
    let ready = loader::prepare(client, dirs, &instance.minecraft, instance.loader, kept, config.java_path.as_deref(), progress).await?;

    let lock = prepare_instance(client, dirs, pack, instance, options_from, frozen, progress).await?;
    Ok(Prepared {
        instance: instance.clone(),
        version: ready.version,
        files: ready.files,
        loader_version: ready.loader_version,
        folder: dirs.instance(&instance.id),
        lock,
    })
}

/// The instance's game folder: options, mods and the server list. The pack
/// only goes into a Fabric instance of a version it lists: any other gets what
/// the player put there and its server list is left alone. With `frozen` a
/// game is open in this instance and using the folder: on Windows its mod
/// jars are locked, so nothing is resolved, downloaded, swapped or removed,
/// `servers.dat` is not rewritten, and the lock on disk (the one the open
/// game was checked against) is what this game gets too.
pub(crate) async fn prepare_instance(
    client: &reqwest::Client,
    dirs: &Dirs,
    pack: &Pack,
    instance: &Instance,
    options_from: Option<&str>,
    frozen: bool,
    progress: &Progress,
) -> Result<Lock, LaunchError> {
    let folder = dirs.instance(&instance.id);
    let io_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source| LaunchError::Io { path, source }
    };
    std::fs::create_dir_all(&folder).map_err(io_error(&folder))?;
    seed_options(dirs, &instance.id, options_from).map_err(io_error(&folder))?;

    if frozen {
        return Ok(Lock::load(&folder).unwrap_or_default());
    }

    let lock = mods::sync(client, &folder, pack, instance.extras(), &instance.minecraft, false, progress).await?;

    if instance.gets_pack(pack) && instance.removed_server.as_ref() != Some(&pack.server.address) {
        let servers_dat = folder.join("servers.dat");
        match servers::ensure_server(&servers_dat, &pack.server.name, &pack.server.address) {
            Ok(ServerListChange::SkippedUnreadable) => log::warn!("servers.dat ilegível; a lista de servidores ficou como estava"),
            Ok(_) => {},
            Err(error) => log::warn!("não consegui gravar servers.dat: {error}"),
        }
    }
    Ok(lock)
}

/// How the game of `instance` is started: with its own memory when it has
/// one, and at the main menu: it only goes into a server or a world when the
/// player asks for that one.
pub fn launch_options(config: &Config, instance: &Instance) -> LaunchOptions {
    // Checked when typed: only a file changed by hand gets here wrong.
    let jvm_args = launch::split_flags(&instance.jvm_args).unwrap_or_else(|error| {
        log::warn!("as flags de {} ficaram de fora: {error}", instance.name);
        Vec::new()
    });
    LaunchOptions {
        jvm_args,
        memory_mb: instance.memory_mb.unwrap_or(config.memory_mb),
        quick_play: None,
    }
}

/// Starts the game that [`prepare`] left ready.
pub fn start(
    prepared: Prepared,
    session: &Session,
    options: LaunchOptions,
) -> Result<Launched, LaunchError> {
    let args = launch::build_args(&prepared.version, &prepared.files, &prepared.folder, session, &options);
    let java = prepared.files.java;
    let child = launch::spawn(&java, args, &prepared.folder).map_err(|source| LaunchError::Spawn { java, source })?;
    Ok(Launched { child, instance: prepared.instance, loader_version: prepared.loader_version, lock: prepared.lock })
}

/// The whole road from "the player pressed play" to a running game.
pub async fn prepare_and_launch(
    client: &reqwest::Client,
    dirs: &Dirs,
    pack: &Pack,
    config: &Config,
    instance: &Instance,
    options_from: Option<&str>,
    session: &Session,
    options: LaunchOptions,
    frozen: bool,
    progress: &Progress,
) -> Result<Launched, LaunchError> {
    let prepared = prepare(client, dirs, pack, config, instance, options_from, frozen, progress).await?;
    progress(ProgressUpdate { label: "Abrindo o jogo", done: 0, total: 0 });
    start(prepared, session, options)
}

/// Handle the interface keeps: send commands in, take events out.
pub struct Backend {
    commands: UnboundedSender<Command>,
    events: std::sync::mpsc::Receiver<Event>,
}

impl Backend {
    /// Starts the backend thread with `pack` in effect. `published` is where
    /// a newer pack may show up, if this build reads one. `wake` is called
    /// after every event so the interface knows there is something new to draw.
    /// Some events are sent while the backend holds its `games` lock, so
    /// `wake` must return at once and never block nor call back into the
    /// backend: it only asks the window to repaint.
    pub fn start(
        dirs: Dirs,
        pack: Pack,
        published: Option<Published>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Backend {
        let (commands, mut command_receiver) = tokio::sync::mpsc::unbounded_channel();
        let (event_sender, events) = std::sync::mpsc::channel();

        std::thread::Builder::new()
            .name("launcher-backend".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                    .expect("runtime do backend");
                runtime.block_on(async move {
                    let shared = Arc::new(Shared::new(dirs, pack, published, event_sender, Box::new(wake)));
                    shared.emit(Event::Config(shared.config()));
                    shared.emit_accounts();
                    shared.emit_instances();
                    // Before any command: they ask which games are open.
                    shared.find_games();

                    while let Some(command) = command_receiver.recv().await {
                        Arc::clone(&shared).handle(command);
                    }
                });
            })
            .expect("thread do backend");

        Backend { commands, events }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn poll(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }
}

/// What the command handlers share. Locks are never held across an `.await`.
/// Events are never sent while holding a lock, except `games`: every change to
/// it is announced (`Games`, `Busy`) inside the same critical section, so the
/// window sees the changes in the order they happened; and `config` in
/// [`Shared::emit_mods`], for the same reason. Sending never blocks.
/// When two of `games`, `kills`, `accounts` and `expired` are needed at once
/// they are taken in that order. `instance_changes` is held around the disk
/// work only, and of the others only `config` is taken inside it.
struct Shared {
    client: reqwest::Client,
    dirs: Dirs,
    pack: Mutex<Pack>,
    published: Option<Published>,
    config: Mutex<Config>,
    /// Held by whatever creates, changes or deletes an instance, so two of
    /// them never work from the same list. The instances themselves are not
    /// kept here: the list is what is on disk.
    instance_changes: Mutex<()>,
    /// The preload going on, when there is one. Changed with `games` held.
    preload: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// The files last sent with [`Event::Files`].
    files: Mutex<Vec<LocalFile>>,
    accounts: Mutex<Accounts>,
    /// Accounts whose Microsoft session no longer works; cleared by logging in again.
    expired: Mutex<HashSet<Uuid>>,
    games: Mutex<Games>,
    /// How to close each open game; `notify_one` keeps the request even when
    /// the game's task is not waiting yet.
    kills: Mutex<HashMap<GameId, Arc<Notify>>>,
    login: Mutex<Option<tokio::task::JoinHandle<()>>>,
    events: std::sync::mpsc::Sender<Event>,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Shared {
    /// What is on disk, with the game folders of older launchers turned
    /// into instances. A new install has none until the player makes one.
    fn new(
        dirs: Dirs,
        pack: Pack,
        published: Option<Published>,
        events: std::sync::mpsc::Sender<Event>,
        wake: Box<dyn Fn() + Send + Sync>,
    ) -> Shared {
        let mut config = Config::load(&dirs);
        let selected = config.selected_instance.clone();
        for adopted in instances::adopt(&dirs, &mut config, &pack) {
            log::info!("a pasta {} virou a instância {}", adopted.id, adopted.name);
        }
        if config.selected_instance != selected
            && let Err(error) = config.save(&dirs)
        {
            log::warn!("não consegui salvar as configurações: {error}");
        }
        let accounts = Accounts::load(&dirs);
        Shared {
            client: http::client(),
            dirs,
            pack: Mutex::new(pack),
            published,
            config: Mutex::new(config),
            instance_changes: Mutex::new(()),
            preload: Mutex::new(None),
            files: Mutex::new(Vec::new()),
            accounts: Mutex::new(accounts),
            expired: Mutex::new(HashSet::new()),
            games: Mutex::new(Games::default()),
            kills: Mutex::new(HashMap::new()),
            login: Mutex::new(None),
            events,
            wake,
        }
    }

    fn emit(&self, event: Event) {
        let _ = self.events.send(event);
        (self.wake)();
    }

    fn error(&self, error: impl std::fmt::Display) {
        self.emit(Event::Error(error.to_string()));
    }

    fn config(&self) -> Config {
        self.config.lock().unwrap().clone()
    }

    /// Sends the open games. Called with the `games` lock held, right after
    /// the change, so the window gets the lists in the order they happened.
    fn emit_games(&self, games: &Games) {
        self.emit(Event::Games(games.open().to_vec()));
    }

    fn pack(&self) -> Pack {
        self.pack.lock().unwrap().clone()
    }

    /// The instance the launcher works on: the selected one, and the first
    /// of the list when that one is gone. `None`: there is none yet.
    fn current(&self) -> Option<Instance> {
        let list = instances::list(&self.dirs);
        instances::selected(&list, self.config().selected_instance.as_deref()).cloned()
    }

    /// The instance a preparation works on, read once the pack was: the one
    /// selected when the player asked (`asked`), not one opened since; and
    /// the one the launcher works on now when the one asked for is gone.
    fn target(&self, asked: Option<String>) -> Option<Instance> {
        let list = instances::list(&self.dirs);
        let found = list.iter().find(|instance| Some(&instance.id) == asked.as_ref());
        found.or_else(|| instances::selected(&list, self.config().selected_instance.as_deref())).cloned()
    }

    /// Sends what is installed in `instance`, unless the launcher works on
    /// another one by now: the window keeps one list, the selected one's.
    /// Checked and sent under the `config` lock, so a selection made at the
    /// same time comes entirely before or entirely after.
    fn emit_mods(&self, instance: &str, lock: Lock) {
        let list = instances::list(&self.dirs);
        let config = self.config.lock().unwrap();
        let selected = instances::selected(&list, config.selected_instance.as_deref());
        if selected.is_some_and(|selected| selected.id == instance) {
            self.emit_installed(Some(instance), Some(lock));
        }
    }

    fn emit_installed(&self, instance: Option<&str>, lock: Option<Lock>) {
        let files = instance.map(|instance| local::list(&self.dirs.instance(instance), lock.as_ref())).unwrap_or_default();
        let mut sent = self.files.lock().unwrap();
        if *sent != files {
            sent.clone_from(&files);
            self.emit(Event::Files(files));
        }
        self.emit(Event::Mods(lock));
    }

    /// Reads what is in the selected instance again and sends it.
    fn load_installed(&self) {
        let instance = self.current().map(|instance| instance.id);
        let lock = instance.as_ref().and_then(|instance| Lock::load(&self.dirs.instance(instance)));
        self.emit_installed(instance.as_deref(), lock);
    }

    /// Changes files of an instance (the selected one when `asked` is
    /// `None`), unless a game or a preparation is using them, and tells the
    /// window what is there now, whether it worked or not.
    fn change_files(&self, asked: Option<String>, change: impl FnOnce(&Path) -> Result<(), String>) -> Option<String> {
        let Some(id) = asked.or_else(|| self.current().map(|instance| instance.id)) else {
            self.error(NO_INSTANCE);
            return None;
        };
        let changed = {
            // Held to the end, so nothing opens in the folder meanwhile.
            let games = self.games.lock().unwrap();
            if games.is_preparing() || games.running_in(&id) {
                Err("Aguarde a preparação ou feche o jogo desta instância.".to_string())
            } else if instances::load(&self.dirs, &id).is_none() {
                Err(InstanceError::Missing.to_string())
            } else {
                change(&self.dirs.instance(&id))
            }
        };
        let worked = changed.is_ok();
        self.load_installed();
        self.emit_instances();
        if let Err(message) = changed {
            self.error(message);
        }
        worked.then_some(id)
    }

    /// Sends the instances as they are on disk right now.
    fn emit_instances(&self) {
        let list = instances::listed(&self.dirs);
        let wanted = self.config().selected_instance;
        let selected = list.iter().find(|listed| Some(&listed.instance.id) == wanted.as_ref()).or_else(|| list.first());
        let selected = selected.map(|listed| listed.instance.id.clone());
        self.emit(Event::Instances { list, selected });
    }

    /// The launcher now works on another instance: the window gets the
    /// selection, the list and what is installed in the new one.
    fn select(&self, id: Option<String>) {
        self.save_config(|config| config.selected_instance = id);
        self.emit_instances();
        self.load_installed();
    }

    /// Changes one instance's file and tells the window. False, with the
    /// reason sent, when it could not be done.
    fn change_instance(&self, id: &str, change: impl FnOnce(&mut Instance)) -> bool {
        let changed = {
            let _changes = self.instance_changes.lock().unwrap();
            match instances::load(&self.dirs, id) {
                None => Err(InstanceError::Missing.to_string()),
                Some(mut instance) => {
                    change(&mut instance);
                    instance.save(&self.dirs).map_err(|error| format!("não consegui salvar a instância: {error}"))
                },
            }
        };
        match changed {
            Ok(()) => {
                self.emit_instances();
                true
            },
            Err(message) => {
                self.error(message);
                false
            },
        }
    }

    /// Puts a project in the selected instance's list of that kind, or takes
    /// it out; one of the pack's is written down as not wanted. Answers with the instance it changed; `None`
    /// when there is none to change.
    fn set_extra(&self, kind: Kind, project: &str, wanted: bool) -> Option<String> {
        let Some(instance) = self.current() else {
            self.error(NO_INSTANCE);
            return None;
        };
        let lock = Lock::load(&self.dirs.instance(&instance.id));
        let names = [project.to_string()];
        let entry = lock.as_ref().and_then(|lock| lock.entries.iter().chain(&lock.conflicts).find(|entry| entry.is_in(&names)));
        let of_the_pack = entry.is_some_and(|entry| entry.from_pack && !entry.needed);
        let is_it = |name: &String| name == project || entry.is_some_and(|entry| entry.is_in(std::slice::from_ref(name)));
        let changed = self.change_instance(&instance.id, |instance| {
            let extras = instance.extras_mut(kind);
            let was_extra = extras.iter().any(|extra| extra == project);
            extras.retain(|extra| extra != project);
            if wanted {
                extras.push(project.to_string());
            }
            // Added again, or gone: neither is a mod that is turned off.
            instance.disabled.retain(|name| !is_it(name));
            instance.removed_mods.retain(|name| !is_it(name));
            if !wanted && kind == Kind::Mod && (of_the_pack || !was_extra) {
                instance.removed_mods.push(project.to_string());
            }
        });
        changed.then_some(instance.id)
    }

    /// Reads the published pack and, when it is not the one in effect, puts
    /// it in effect and tells the interface. Without a published pack, or
    /// without reaching it, nothing changes.
    async fn refresh_pack(&self) {
        let Some(published) = &self.published else {
            return;
        };
        match published.fetch(&self.client).await {
            Ok(pack) => {
                let changed = {
                    let mut current = self.pack.lock().unwrap();
                    let changed = *current != pack;
                    if changed {
                        *current = pack.clone();
                    }
                    changed
                };
                if changed {
                    self.emit(Event::Pack(pack));
                }
            },
            Err(error) => log::warn!("sem o pack publicado, sigo com o que tenho: {error}"),
        }
    }

    fn progress(self: &Arc<Self>) -> Progress {
        let shared = Arc::clone(self);
        Arc::new(move |update: ProgressUpdate| {
            shared.emit(Event::Progress { label: update.label.to_string(), done: update.done, total: update.total });
        })
    }

    fn save_config(&self, change: impl FnOnce(&mut Config)) {
        let config = {
            let mut config = self.config.lock().unwrap();
            change(&mut config);
            config.clone()
        };
        if let Err(error) = config.save(&self.dirs) {
            self.error(format!("não consegui salvar as configurações: {error}"));
        }
        self.emit(Event::Config(config));
    }

    fn emit_accounts(&self) {
        let list = self.accounts.lock().unwrap().clone();
        let expired = self.expired.lock().unwrap().iter().copied().collect();
        self.emit(Event::Accounts { list, expired });
    }

    /// Changes the list in memory, writes it down and tells the window.
    fn change_accounts(&self, change: impl FnOnce(&mut Accounts)) {
        let saved = {
            let mut accounts = self.accounts.lock().unwrap();
            change(&mut accounts);
            accounts.save(&self.dirs)
        };
        self.accounts_changed(saved);
    }

    /// Tells the window about a list that changed and was written down. A
    /// disk failure is reported, but the list in memory is what counts.
    fn accounts_changed(&self, saved: std::io::Result<()>) {
        if let Err(error) = saved {
            self.error(format!("não consegui salvar as contas: {error}"));
        }
        self.emit_accounts();
    }

    fn handle(self: Arc<Self>, command: Command) {
        match command {
            Command::Login => {
                // A second click restarts the login; the first one would
                // otherwise keep the local port busy until it times out.
                let previous = self.login.lock().unwrap().take();
                if let Some(previous) = previous {
                    previous.abort();
                }
                let shared = Arc::clone(&self);
                let task = tokio::spawn(async move {
                    let announce = |url: &str| shared.emit(Event::LoginUrl(Some(url.to_string())));
                    match account::login(&shared.client, announce).await {
                        Ok(account) => {
                            shared.expired.lock().unwrap().remove(&account.uuid);
                            shared.change_accounts(|accounts| accounts.upsert(account));
                        },
                        Err(error) => shared.error(error),
                    }
                    shared.emit(Event::LoginUrl(None));
                });
                *self.login.lock().unwrap() = Some(task);
            },
            Command::AddOffline(nick) => {
                // A refused nick leaves the list, and so the file, alone.
                let added = {
                    let mut accounts = self.accounts.lock().unwrap();
                    accounts.add_offline(&nick).map(|_| accounts.save(&self.dirs))
                };
                match added {
                    Ok(saved) => self.accounts_changed(saved),
                    Err(problem) => self.error(problem),
                }
            },
            Command::SelectAccount(uuid) => {
                let selected = {
                    let mut accounts = self.accounts.lock().unwrap();
                    accounts.select(uuid).then(|| accounts.save(&self.dirs))
                };
                if let Some(saved) = selected {
                    self.accounts_changed(saved);
                }
            },
            Command::RemoveAccount(uuid) => {
                // Checked and removed under the `games` lock, so no launch for
                // this account can begin in between (`play` looks the account
                // up under the same lock).
                let removed = {
                    let games = self.games.lock().unwrap();
                    let mut accounts = self.accounts.lock().unwrap();
                    if games.has_account(uuid) {
                        Err(accounts.get(uuid).map(|account| account.name.clone()))
                    } else {
                        Ok(accounts.remove(uuid).map(|account| (account, accounts.save(&self.dirs))))
                    }
                };
                let (account, saved) = match removed {
                    Ok(Some(removed)) => removed,
                    Err(Some(name)) => {
                        self.error(format!("Feche o jogo de {name} antes de remover a conta."));
                        return;
                    },
                    // Not listed: nothing to remove, nothing to say.
                    Ok(None) | Err(None) => return,
                };
                // Before the list goes out, so it never names a removed account as expired.
                self.expired.lock().unwrap().remove(&uuid);
                self.accounts_changed(saved);
                skins::forget(&self.dirs, uuid);
                tokio::spawn(async move {
                    if let Err(error) = account::forget(&account).await {
                        self.error(error);
                    }
                });
            },
            Command::LoadHead(uuid) => {
                let found = self.accounts.lock().unwrap().get(uuid).cloned();
                if let Some(account) = found {
                    tokio::spawn(self.load_head(account));
                }
            },
            Command::LoadWardrobe(account) => {
                self.emit(Event::Skins(wardrobe::collection(&self.dirs)));
                tokio::spawn(self.wardrobe(account, None));
            },
            Command::Wear { account, change } => {
                tokio::spawn(self.wardrobe(account, Some(change)));
            },
            Command::AddSkins(paths) => {
                match wardrobe::add(&self.dirs, &paths) {
                    Ok(refused) if refused.is_empty() => {},
                    Ok(refused) => self.error(format!("Não é uma skin (PNG de 64 × 64 ou 64 × 32): {}", refused.join(", "))),
                    Err(error) => self.error(WardrobeError::Io(error)),
                }
                self.emit(Event::Skins(wardrobe::collection(&self.dirs)));
            },
            Command::RemoveSkin(id) => {
                if let Err(error) = wardrobe::remove(&self.dirs, &id) {
                    self.error(format!("Não consegui excluir a skin: {error}"));
                }
                self.emit(Event::Skins(wardrobe::collection(&self.dirs)));
            },
            Command::LoadIcons(requests) => {
                tokio::spawn(async move {
                    let found = |project: &str, pixels: Vec<u8>| self.emit(Event::Icon { project: project.to_string(), pixels });
                    icons::load(&self.client, &self.dirs, &Modrinth::official(), requests, &found).await;
                });
            },
            Command::Play { account } => {
                let asked = self.current().map(|instance| instance.id);
                tokio::spawn(self.play(account, asked, None));
            },
            Command::Join { account, instance, address } => {
                tokio::spawn(self.play(account, Some(instance), Some(QuickPlay::Server(address))));
            },
            Command::PlayWorld { account, instance, folder } => {
                if instances::has_world(&self.dirs, &instance, &folder) {
                    tokio::spawn(self.play(account, Some(instance), Some(QuickPlay::World(folder))));
                } else {
                    self.error(format!("Não achei o mundo “{folder}” nesta instância."));
                }
            },
            Command::Kill(id) => {
                let kill = self.kills.lock().unwrap().get(&id).cloned();
                if let Some(kill) = kill {
                    kill.notify_one();
                }
            },
            Command::LoadMods => {
                self.load_installed();
            },
            Command::RefreshMods => {
                let asked = self.current().map(|instance| instance.id);
                tokio::spawn(self.sync_mods(true, asked, None));
            },
            Command::Add { kind, project } => {
                if let Some(changed) = self.set_extra(kind, &project, true) {
                    tokio::spawn(self.sync_mods(false, Some(changed), None));
                }
            },
            Command::Remove { kind, project } => {
                if let Some(changed) = self.set_extra(kind, &project, false) {
                    tokio::spawn(self.sync_mods(false, Some(changed), None));
                }
            },
            Command::SetEnabled { project, enabled } => {
                let mut names = vec![project.clone()];
                let changed = self.change_files(None, |folder| {
                    let lock = mods::set_enabled(folder, &project, enabled).map_err(|error| error.to_string())?;
                    let entry = lock.as_ref().and_then(|lock| lock.entries.iter().find(|entry| entry.key() == project));
                    names.extend(entry.and_then(|entry| entry.slug.clone()));
                    Ok(())
                });
                if let Some(id) = changed {
                    self.change_instance(&id, |instance| {
                        instance.disabled.retain(|name| !names.contains(name));
                        if !enabled {
                            instance.disabled.push(project);
                        }
                    });
                }
            },
            Command::RestoreMods => {
                let Some(instance) = self.current() else {
                    self.error(NO_INSTANCE);
                    return;
                };
                if self.change_instance(&instance.id, |instance| instance.removed_mods.clear()) {
                    tokio::spawn(self.sync_mods(false, Some(instance.id), None));
                }
            },
            Command::AddFiles { instance, kind, paths } => {
                let loader = instances::load(&self.dirs, &instance).map(|instance| instance.loader).unwrap_or_default();
                self.change_files(Some(instance), |folder| {
                    // One that does not serve does not keep the others out.
                    let refused: Vec<String> = paths.iter().filter_map(|path| local::add(folder, kind, loader, path).err()).map(|error| error.to_string()).collect();
                    if refused.is_empty() { Ok(()) } else { Err(refused.join("\n")) }
                });
            },
            Command::SetFileEnabled { kind, filename, enabled } => {
                self.change_files(None, |folder| local::set_enabled(folder, kind, &filename, enabled).map_err(|error| error.to_string()));
            },
            Command::DeleteFile { kind, filename, disabled } => {
                self.change_files(None, |folder| local::delete(folder, kind, &filename, disabled).map_err(|error| error.to_string()));
            },
            Command::Search { source, kind, query, offset } => {
                let Some(instance) = self.current() else {
                    self.error(NO_INSTANCE);
                    return;
                };
                tokio::spawn(async move {
                    match mods::search(&self.client, source, kind, &query, &instance.minecraft, instance.loader, offset).await {
                        Ok(result) => self.emit(Event::SearchResults { source, kind, query, offset, result }),
                        Err(error) => self.error(error),
                    }
                });
            },
            Command::EditServers { instance, request, expected, edit } => {
                let address = self.pack().server.address.clone();
                let matches_pack = |ip: &str| address.eq_ignore_ascii_case(ip);
                let preference = match &edit {
                    servers::Edit::Save { address, .. } if matches_pack(address) => Some(None),
                    servers::Edit::Remove(i) | servers::Edit::Save { index: Some(i), .. }
                        if expected.get(*i).is_some_and(|(_, ip)| matches_pack(ip)) => Some(Some(address)),
                    _ => None,
                };
                let result = {
                    let games = self.games.lock().unwrap();
                    if games.is_preparing() || games.running_in(&instance) {
                        Err(std::io::Error::other("Aguarde a preparação ou feche o jogo desta instância."))
                    } else if instances::load(&self.dirs, &instance).is_none() {
                        Err(std::io::Error::other("A instância não existe mais."))
                    } else {
                        servers::edit(&self.dirs.instance(&instance).join("servers.dat"), &expected, edit)
                    }
                };
                if let Err(error) = result {
                    self.error(format!("Não consegui salvar os servidores. {error}"));
                } else if let Some(value) = preference {
                    self.change_instance(&instance, |instance| instance.removed_server = value);
                }
                self.handle(Command::LoadServers { instance, request });
            },
            Command::LoadServers { instance, request } => {
                tokio::spawn(async move {
                    let path = self.dirs.instance(&instance).join("servers.dat");
                    let entries = match path.try_exists() {
                        Ok(false) => Some(Vec::new()),
                        _ => servers::list_servers(&path),
                    };
                    self.emit(Event::Servers { request, entries: entries.clone() });
                    let addresses = entries.unwrap_or_default().into_iter().map(|(_, address)| address);
                    self.ping_all(request, addresses.enumerate()).await;
                });
            },
            // Not in a task: the list asked for next is without it.
            Command::ForgetRecent { instance, place } => {
                if let Err(error) = recent::forget(&self.dirs, &instance, &place) {
                    self.error(format!("Não consegui tirar dos recentes: {error}"));
                }
            },
            Command::LoadRecent { request } => {
                tokio::spawn(async move {
                    let dirs = self.dirs.clone();
                    let places = tokio::task::spawn_blocking(move || recent::list(&dirs, RECENT)).await.unwrap_or_default();
                    self.emit(Event::Recent { request, places: places.clone() });
                    let servers = places.into_iter().enumerate().filter_map(|(index, recent)| match recent.place {
                        Place::Server { address } => Some((index, address)),
                        Place::World { .. } => None,
                    });
                    self.ping_all(request, servers).await;
                });
            },
            Command::SaveConfig(config) => self.save_config(|current| {
                // The window's copy may be older than the last selection.
                let selected = current.selected_instance.take();
                *current = Config { selected_instance: selected, ..config };
            }),
            Command::RefreshPack => {
                tokio::spawn(async move {
                    self.refresh_pack().await;
                });
            },
            Command::LoadInstances => {
                self.emit_instances();
            },
            Command::SelectInstance(id) => match instances::load(&self.dirs, &id) {
                Some(_) => self.select(Some(id)),
                // Gone since the window last heard: it gets the list as it is now.
                None => {
                    self.error(InstanceError::Missing);
                    self.emit_instances();
                },
            },
            Command::CreateInstance { name, minecraft, loader } => {
                let known = versions::kept(&self.dirs, &self.pack());
                if !known.iter().any(|offered| offered.minecraft == minecraft) {
                    self.error(format!("O launcher não conhece a versão {minecraft} do Minecraft."));
                    return;
                }
                let created = {
                    let _changes = self.instance_changes.lock().unwrap();
                    instances::create(&self.dirs, &name, &minecraft, loader)
                };
                match created {
                    Ok(instance) => self.select(Some(instance.id)),
                    Err(error) => self.error(error),
                }
            },
            Command::PreloadGame { minecraft, loader } => self.preload(minecraft, loader),
            Command::RenameInstance { id, name } => {
                let renamed = {
                    let _changes = self.instance_changes.lock().unwrap();
                    instances::rename(&self.dirs, &id, &name)
                };
                match renamed {
                    Ok(_) => self.emit_instances(),
                    Err(error) => self.error(error),
                }
            },
            Command::SetInstanceMemory { id, memory_mb } => {
                let memory_mb = memory_mb.map(|memory| memory.clamp(*instances::MEMORY_MB.start(), *instances::MEMORY_MB.end()));
                self.change_instance(&id, |instance| instance.memory_mb = memory_mb);
            },
            Command::SetInstanceFlags { id, jvm_args } => match launch::split_flags(&jvm_args) {
                Ok(_) => {
                    self.change_instance(&id, |instance| instance.jvm_args = jvm_args.trim().to_string());
                },
                Err(error) => self.error(error),
            },
            Command::SetInstanceLoader { id, loader } => {
                tokio::spawn(self.sync_mods(false, Some(id), Some(loader)));
            },
            Command::DeleteInstance(id) => {
                tokio::spawn(self.delete_instance(id));
            },
            Command::ExportInstance { id, parts, to } => {
                tokio::spawn(self.export_instance(id, parts, to));
            },
            Command::ImportInstance(from) => {
                tokio::spawn(self.import_instance(from));
            },
            Command::LoadVersions => {
                tokio::spawn(async move {
                    let offered = versions::fetch(&self.client, &self.dirs, &Sources::official(), &self.pack()).await;
                    self.emit(Event::Versions(offered));
                });
            },
            Command::LoadWorlds(instance) => {
                // It opens a file or two of each world.
                tokio::task::spawn_blocking(move || {
                    let worlds = instances::worlds(&self.dirs, &instance);
                    let screenshots = instances::screenshots(&self.dirs, &instance);
                    self.emit(Event::Worlds { instance, worlds, screenshots });
                });
            },
            Command::CheckUpdate { exe } => {
                let Some(base) = update::source() else {
                    return;
                };
                tokio::spawn(async move {
                    match update::run(&self.client, &base, update::CURRENT_VERSION, update::platform(), &exe).await {
                        Ok(Outcome::UpToDate) => {},
                        Ok(outcome) => self.emit(Event::Update(outcome)),
                        // Never the player's problem: the launcher they have still works.
                        Err(error) => log::warn!("não consegui conferir atualização: {error}"),
                    }
                });
            },
        }
    }

    /// Pings servers, a few at a time; each answer goes out as it comes.
    async fn ping_all(&self, request: Uuid, servers: impl Iterator<Item = (usize, String)>) {
        use futures_util::{StreamExt, stream};
        stream::iter(servers)
            .for_each_concurrent(6, |(index, address)| async move {
                let status = ping::ping(&address).await.ok();
                self.emit(Event::ServerPing { request, index, status });
            })
            .await;
    }

    /// Shows the head kept from last time, then asks Mojang whether the skin
    /// changed. Without network the kept one stays; nothing here is an error
    /// the player has to see.
    async fn load_head(self: Arc<Self>, account: Account) {
        let kept = skins::cached(&self.dirs, account.uuid);
        if kept.is_some() {
            self.emit(Event::Head { account: account.uuid, pixels: kept.clone() });
        }
        match skins::fetch(&self.client, &Mojang::official(), &account).await {
            Ok(found) if found == kept => {},
            Ok(Some(head)) => {
                if let Err(error) = skins::store(&self.dirs, account.uuid, &head) {
                    log::debug!("não consegui guardar a cabeça de {}: {error}", account.name);
                }
                self.emit(Event::Head { account: account.uuid, pixels: Some(head) });
            },
            Ok(None) => {
                skins::forget(&self.dirs, account.uuid);
                self.emit(Event::Head { account: account.uuid, pixels: None });
            },
            Err(error) => log::debug!("sem a skin de {}: {error}", account.name),
        }
    }

    /// Asks what a Microsoft account wears, changing it first when there is a
    /// `change`.
    async fn wardrobe(self: Arc<Self>, uuid: Uuid, change: Option<Change>) {
        let account = self.accounts.lock().unwrap().get(uuid).filter(|account| account.kind == crate::accounts::AccountKind::Microsoft).cloned();
        let Some(account) = account else {
            self.error("Só uma conta Microsoft tem skin e capa próprias.");
            return self.emit(Event::Wardrobe { account: uuid, found: None });
        };
        let services = Services::official();
        let asked = async {
            let session = account::session(&self.client, &account).await?;
            match change {
                Some(change) => wardrobe::wear(&self.client, &services, &self.dirs, &session, change).await,
                None => wardrobe::load(&self.client, &services, &self.dirs, &session).await,
            }
        };
        let found = match asked.await {
            Ok(found) => {
                // The face beside the account's name is of this skin.
                if let Some(head) = found.worn.as_deref().and_then(skins::head_from_skin) {
                    if let Err(error) = skins::store(&self.dirs, uuid, &head) {
                        log::debug!("não consegui guardar a cabeça de {}: {error}", account.name);
                    }
                    self.emit(Event::Head { account: uuid, pixels: Some(head) });
                }
                Some(found.wardrobe)
            },
            Err(error) => {
                if let WardrobeError::Account(AccountError::SessionExpired) = &error {
                    self.expired.lock().unwrap().insert(uuid);
                    self.emit_accounts();
                }
                self.error(error);
                None
            },
        };
        self.emit(Event::Skins(wardrobe::collection(&self.dirs)));
        self.emit(Event::Wardrobe { account: uuid, found });
    }

    /// Installs, removes or updates mods outside of a launch, in the
    /// instance that was selected when the player `asked`; with `switch`,
    /// after that instance changes to that loader.
    async fn sync_mods(self: Arc<Self>, refresh: bool, asked: Option<String>, switch: Option<Loader>) {
        if !self.begin(Games::begin_mods) {
            return;
        }
        if let Some(id) = &asked {
            if let Some(loader) = switch {
                self.switch_loader(id, loader);
            } else if refresh && instances::load(&self.dirs, id).is_some_and(|instance| instance.loader_version.is_some()) {
                self.change_instance(id, |instance| instance.loader_version = None);
            }
        }
        self.refresh_pack().await;
        let pack = self.pack();
        match self.target(asked) {
            None => self.error(NO_INSTANCE),
            Some(instance) => {
                let folder = self.dirs.instance(&instance.id);
                let synced =
                    mods::sync(&self.client, &folder, &pack, instance.extras(), &instance.minecraft, refresh, &self.progress()).await;
                match synced {
                    Ok(lock) => {
                        self.emit_mods(&instance.id, lock);
                        // How many mods its row in the list says it has.
                        self.emit_instances();
                    },
                    Err(error) => self.error(error),
                }
            },
        }
        self.finish();
    }

    /// Another loader for the instance. Its own version is chosen the next
    /// time it opens, and the player's own mods that are not for it go off.
    fn switch_loader(&self, id: &str, loader: Loader) {
        let changed = self.change_instance(id, |instance| {
            if instance.loader != loader {
                (instance.loader, instance.loader_version) = (loader, None);
            }
        });
        let folder = self.dirs.instance(id);
        if changed && let Err(error) = local::fit(&folder, Lock::load(&folder).as_ref(), loader) {
            self.error(error);
        }
    }

    /// Marks the launcher as busy when `begin` lets it, and says why when not.
    fn begin(&self, begin: impl FnOnce(&mut Games) -> Result<(), crate::games::Refusal>) -> bool {
        let begun = {
            let mut games = self.games.lock().unwrap();
            let begun = begin(&mut games);
            if begun.is_ok() {
                self.emit(Event::Busy(true));
            }
            begun
        };
        if let Err(refusal) = &begun {
            self.error(refusal);
        }
        begun.is_ok()
    }

    fn finish(&self) {
        let mut games = self.games.lock().unwrap();
        games.finish();
        self.emit(Event::Busy(false));
    }

    async fn export_instance(self: Arc<Self>, id: String, parts: Vec<Part>, to: PathBuf) {
        let Some(instance) = instances::load(&self.dirs, &id) else {
            self.error(InstanceError::Missing);
            return;
        };
        if !self.begin(|games| games.begin_alone(&instance)) {
            return;
        }
        let (shared, target) = (Arc::clone(&self), to.clone());
        let progress = self.progress();
        let written = tokio::task::spawn_blocking(move || share::export(&shared.dirs, &shared.pack(), &instance, &parts, &target, &progress)).await;
        match written {
            Ok(Ok(())) => self.emit(Event::Exported { instance: id, to }),
            Ok(Err(error)) => self.error(format!("Não consegui exportar: {error}")),
            Err(error) => self.error(format!("Não consegui exportar: {error}")),
        }
        self.finish();
    }

    async fn import_instance(self: Arc<Self>, from: PathBuf) {
        if !self.begin(Games::begin_apart) {
            return;
        }
        let shared = Arc::clone(&self);
        let progress = self.progress();
        let brought = tokio::task::spawn_blocking(move || {
            let known = versions::kept(&shared.dirs, &shared.pack());
            let known = |minecraft: &str| known.iter().any(|offered| offered.minecraft == minecraft);
            share::import(&shared.dirs, &from, known, &shared.instance_changes, &progress)
        })
        .await;
        let mut arrived = None;
        match brought {
            Ok(Ok(instance)) => {
                self.select(Some(instance.id.clone()));
                self.emit(Event::Imported(instance.id.clone()));
                arrived = Some(instance.id);
            },
            Ok(Err(error)) => self.error(error),
            Err(error) => self.error(format!("Não consegui importar: {error}")),
        }
        self.finish();
        // With a game open the mods wait for the first time it is played.
        if arrived.is_some() && self.games.lock().unwrap().open().is_empty() {
            tokio::spawn(self.sync_mods(false, arrived, None));
        }
    }

    /// Deletes an instance's folder, the last one included. Refused for one
    /// with a game open in it; and like any preparation it waits its turn,
    /// so no game opens in the folder while it goes.
    async fn delete_instance(self: Arc<Self>, id: String) {
        let Some(instance) = instances::load(&self.dirs, &id) else {
            self.error(InstanceError::Missing);
            return;
        };
        if !self.begin(|games| games.begin_alone(&instance)) {
            return;
        }

        let shared = Arc::clone(&self);
        let deleted = tokio::task::spawn_blocking(move || {
            let _changes = shared.instance_changes.lock().unwrap();
            instances::delete(&shared.dirs, &id)
        })
        .await;
        match deleted {
            Ok(Ok(())) => {},
            // What could not be deleted is still there, and so is the
            // instance: the player can ask again.
            Ok(Err(InstanceError::Io { path, source })) => self.error(format!(
                "Não consegui apagar {} inteira: {} ({source}). Feche o que estiver usando a pasta e apague de novo.",
                instance.name,
                path.display()
            )),
            Ok(Err(error)) => self.error(error),
            Err(error) => self.error(format!("Não consegui apagar a instância: {error}")),
        }
        // Whatever is left on disk is what the window gets; a selection
        // that is gone moves to the first of the list, or to none.
        let selected = self.current().map(|instance| instance.id);
        if selected != self.config().selected_instance {
            self.select(selected);
        } else {
            self.emit_instances();
        }
        self.finish();
    }

    /// Gets the files of `minecraft` before anyone asks to play it. Only the
    /// files every instance shares, so mods can be added meanwhile. The last
    /// one asked for takes the place of the one before.
    fn preload(self: Arc<Self>, minecraft: String, loader: Loader) {
        let games = self.games.lock().unwrap();
        // A preparation going on may be writing the same files.
        if games.is_preparing() {
            return;
        }
        let before = self.preload.lock().unwrap().take();
        if let Some(before) = &before {
            before.abort();
        }
        let shared = Arc::clone(&self);
        let task = tokio::spawn(async move {
            if let Some(before) = before {
                let _ = before.await;
            }
            let java = shared.config().java_path;
            match loader::prepare(&shared.client, &shared.dirs, &minecraft, loader, None, java.as_deref(), &install::no_progress()).await {
                Ok(_) => log::info!("arquivos do Minecraft {minecraft} prontos"),
                Err(error) => log::warn!("não consegui adiantar os arquivos do Minecraft {minecraft}: {error}"),
            }
        });
        *self.preload.lock().unwrap() = Some(task);
    }

    /// Stops the preload, if any: what it already got stays, and the game
    /// being opened gets the rest.
    async fn stop_preload(&self) {
        let running = self.preload.lock().unwrap().take();
        if let Some(running) = running {
            running.abort();
            let _ = running.await;
        }
    }

    /// Opens a game for `account` and stays with it until it closes.
    ///
    /// Once `begin_launch` said yes, every way out goes through `finish` (no
    /// game) or `opened` and later `closed` (a game), so the books never
    /// keep a preparation or a game that is not there.
    async fn play(self: Arc<Self>, account: Uuid, asked: Option<String>, into: Option<QuickPlay>) {
        // Looked up under the `games` lock, so the account can't be removed
        // between being found and being marked as in use.
        let begun = {
            let mut games = self.games.lock().unwrap();
            let found = self.accounts.lock().unwrap().get(account).cloned();
            match found {
                None => Err("Não achei essa conta.".to_string()),
                Some(account) => match games.begin_launch(&account) {
                    Ok(()) => {
                        self.emit(Event::Busy(true));
                        Ok(account)
                    },
                    Err(refusal) => Err(refusal.to_string()),
                },
            }
        };
        let account = match begun {
            Ok(account) => account,
            Err(message) => {
                self.error(message);
                return;
            },
        };

        self.stop_preload().await;
        // Every failure of the preparation comes out of this block.
        let launched = async {
            self.refresh_pack().await;
            let pack = self.pack();
            let config = self.config();
            self.emit(Event::Progress { label: "Conferindo a conta".into(), done: 0, total: 0 });
            let session = account::session(&self.client, &account).await?;
            let instance = if into.is_some() {
                asked.as_deref().and_then(|id| instances::load(&self.dirs, id))
            } else {
                self.target(asked)
            }.ok_or(LaunchError::NoInstance)?;
            let list = instances::list(&self.dirs);
            let options_from = instances::played_last(&list, &instance.id).map(|played| played.id.as_str());
            // Nothing else can open a game, nor delete an instance, while
            // this one prepares, so the answer holds until it is open.
            let frozen = self.games.lock().unwrap().running_in(&instance.id);
            let options = LaunchOptions { quick_play: into, ..launch_options(&config, &instance) };
            let launched = prepare_and_launch(
                &self.client,
                &self.dirs,
                &pack,
                &config,
                &instance,
                options_from,
                &session,
                options,
                frozen,
                &self.progress(),
            )
            .await?;
            Ok::<_, LaunchError>((launched, session.secret().to_string(), frozen))
        }
        .await;

        let (mut launched, token, frozen) = match launched {
            Ok(launched) => launched,
            Err(error) => {
                // The account is still in use here, so it is still listed.
                if let LaunchError::Account(AccountError::SessionExpired) = &error {
                    self.expired.lock().unwrap().insert(account.uuid);
                    self.emit_accounts();
                }
                // The error goes out first: a `Busy(true)` after it can only
                // be a later attempt, which rightly clears it.
                self.error(error);
                let mut games = self.games.lock().unwrap();
                games.finish();
                self.emit(Event::Busy(false));
                return;
            },
        };

        // The game is in `Games` before the launcher shows idle, and the kill
        // notifier is in place before the window can ask for it.
        let kill = Arc::new(Notify::new());
        let game = {
            let mut games = self.games.lock().unwrap();
            let game = games.opened(account, &launched.instance);
            self.kills.lock().unwrap().insert(game.id, Arc::clone(&kill));
            self.emit_games(&games);
            self.emit(Event::Busy(false));
            game
        };
        if !frozen {
            self.emit_mods(&game.instance, launched.lock);
        }
        // The source of `options.txt` for an instance made after this.
        self.change_instance(&game.instance, |instance| {
            instance.last_played = Some(chrono::Utc::now());
            instance.loader_version = launched.loader_version;
        });

        let record = launched.child.id().and_then(|pid| match Record::keep(&self.dirs, &game, pid) {
            Ok(record) => Some(record),
            Err(error) => {
                log::warn!("não consegui anotar o jogo aberto: {error}");
                None
            },
        });

        // Only now: the window drops lines of a game it does not know yet.
        let token: Arc<str> = token.into();
        if let Some(stdout) = launched.child.stdout.take() {
            tokio::spawn(forward_output(Arc::clone(&self), game.clone(), stdout, Arc::clone(&token)));
        }
        if let Some(stderr) = launched.child.stderr.take() {
            tokio::spawn(forward_output(Arc::clone(&self), game.clone(), stderr, token));
        }

        let status = tokio::select! {
            status = launched.child.wait() => status,
            _ = kill.notified() => {
                let _ = launched.child.kill().await;
                launched.child.wait().await
            },
        };
        let line = match status {
            Ok(status) if status.success() => "[launcher] O jogo fechou.".to_string(),
            Ok(status) => format!("[launcher] O jogo fechou com erro ({status})."),
            Err(error) => format!("[launcher] Perdi o contato com o jogo: {error}"),
        };
        self.ended(&game, record.as_ref(), line);
    }

    /// The game is over: counts its time and takes it off the list.
    fn ended(&self, game: &GameInfo, record: Option<&Record>, line: String) {
        self.emit(Event::Log { game: Some(game.id), line });
        if record.is_none_or(|record| record.forget(&self.dirs)) {
            let elapsed = game.started.elapsed().as_secs();
            self.change_instance(&game.instance, |instance| {
                instance.playtime_secs = instance.playtime_secs.saturating_add(elapsed);
            });
        }
        let mut games = self.games.lock().unwrap();
        games.closed(game.id);
        self.kills.lock().unwrap().remove(&game.id);
        self.emit_games(&games);
    }

    /// Takes back the games an earlier launcher opened and that are still
    /// open: it was closed, and they go on without it.
    fn find_games(self: &Arc<Self>) {
        let found = running::still_open(&self.dirs);
        if found.is_empty() {
            return;
        }
        let mut games = self.games.lock().unwrap();
        for (record, process) in found {
            let game = games.found(&record);
            let kill = Arc::new(Notify::new());
            self.kills.lock().unwrap().insert(game.id, Arc::clone(&kill));
            tokio::spawn(Arc::clone(self).follow(game, record, process, kill));
        }
        self.emit_games(&games);
    }

    /// Stays with a game that is not a child of this launcher until it closes.
    async fn follow(self: Arc<Self>, game: GameInfo, record: Record, process: Process, kill: Arc<Notify>) {
        let mut tail = Tail::new(&self.dirs.instance(&game.instance));
        for line in tail.lines() {
            self.emit(Event::Log { game: Some(game.id), line });
        }
        loop {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(1)) => {},
                _ = kill.notified() => process.kill(),
            }
            // Asked first, so what it wrote last is read too.
            let open = process.is_open();
            for line in tail.lines() {
                self.game_said(&game, line);
            }
            if !open {
                break;
            }
        }
        self.ended(&game, Some(&record), "[launcher] O jogo fechou.".into());
    }

    /// A line a game just wrote, which may say it went into a server.
    fn game_said(&self, game: &GameInfo, line: String) {
        if let Some(address) = recent::server_in(&line)
            && let Err(error) = recent::joined(&self.dirs, &game.instance, address)
        {
            log::warn!("não consegui guardar o servidor visitado: {error}");
        }
        self.emit(Event::Log { game: Some(game.id), line });
    }
}

/// Sends one game's output to the interface, one line per event.
async fn forward_output(shared: Arc<Shared>, game: GameInfo, output: impl AsyncRead + Unpin, token: Arc<str>) {
    let mut reader = BufReader::new(output);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => return,
            Ok(_) => shared.game_said(&game, launch::redact(String::from_utf8_lossy(&line).trim_end(), &token)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs() -> (tempfile::TempDir, Dirs) {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().to_path_buf());
        (temp, dirs)
    }

    fn write_options(dirs: &Dirs, version: &str, content: &str) {
        std::fs::create_dir_all(dirs.instance(version)).unwrap();
        std::fs::write(dirs.instance(version).join("options.txt"), content).unwrap();
    }

    #[test]
    fn new_version_gets_options_of_the_last_one() {
        let (_temp, dirs) = dirs();
        write_options(&dirs, "1.21.11", "fov:90");

        assert!(seed_options(&dirs, "26.4.1", Some("1.21.11")).unwrap());

        assert_eq!(std::fs::read_to_string(dirs.instance("26.4.1").join("options.txt")).unwrap(), "fov:90");
    }

    #[test]
    fn existing_options_are_never_replaced() {
        let (_temp, dirs) = dirs();
        write_options(&dirs, "1.21.11", "fov:90");
        write_options(&dirs, "26.4.1", "fov:70");

        assert!(!seed_options(&dirs, "26.4.1", Some("1.21.11")).unwrap());

        assert_eq!(std::fs::read_to_string(dirs.instance("26.4.1").join("options.txt")).unwrap(), "fov:70");
    }

    #[test]
    fn nothing_to_copy_is_fine() {
        let (_temp, dirs) = dirs();
        assert!(!seed_options(&dirs, "1.21.11", None).unwrap());
        assert!(!seed_options(&dirs, "1.21.11", Some("1.21.11")).unwrap());
        assert!(!seed_options(&dirs, "1.21.11", Some("1.20.1")).unwrap());
        assert!(!dirs.instance("1.21.11").join("options.txt").exists());
    }

    #[test]
    fn backend_reports_initial_state_and_answers_load_mods() {
        let (_temp, dirs) = dirs();
        let (woke, waker) = std::sync::mpsc::channel();
        let backend = Backend::start(dirs, Pack::embedded(), None, move || {
            let _ = woke.send(());
        });
        let next = || {
            waker.recv_timeout(std::time::Duration::from_secs(10)).expect("backend acordou");
            backend.poll().expect("evento")
        };

        assert!(matches!(next(), Event::Config(config) if config == Config::default()));
        assert!(matches!(next(), Event::Accounts { list, expired } if list == Accounts::default() && expired.is_empty()));
        assert!(matches!(next(), Event::Instances { list, selected } if list.is_empty() && selected.is_none()));

        backend.send(Command::LoadMods);
        assert!(matches!(next(), Event::Mods(None)));

        backend.send(Command::SaveConfig(Config { memory_mb: 2048, ..Config::default() }));
        assert!(matches!(next(), Event::Config(config) if config.memory_mb == 2048));
    }

    /// Starts a backend and returns it with a way to wait for its next event.
    fn started(dirs: Dirs) -> (Backend, impl Fn(&Backend) -> Event) {
        started_with(dirs, None)
    }

    fn started_with(dirs: Dirs, published: Option<Published>) -> (Backend, impl Fn(&Backend) -> Event) {
        let (woke, waker) = std::sync::mpsc::channel();
        let backend = Backend::start(dirs, Pack::embedded(), published, move || {
            let _ = woke.send(());
        });
        let next = move |backend: &Backend| {
            waker.recv_timeout(std::time::Duration::from_secs(10)).expect("backend acordou");
            backend.poll().expect("evento")
        };
        // Config, Accounts and Instances: what every start says.
        for _ in 0..3 {
            next(&backend);
        }
        (backend, next)
    }

    #[tokio::test]
    async fn a_second_game_leaves_the_folder_alone() {
        let (_temp, dirs) = dirs();
        let instance = dirs.instance("1.21.11");
        std::fs::create_dir_all(&instance).unwrap();
        let lock = Lock {
            mc_version: "1.21.11".into(),
            inputs: vec!["sodium".into()],
            entries: vec![mods::LockEntry {
                project_id: "AANobbMI".into(),
                title: "Sodium".into(),
                version_id: "v1".into(),
                version_number: "0.6.0".into(),
                filename: "sodium.jar".into(),
                sha1: "0".repeat(40),
                url: "https://cdn.modrinth.com/sodium.jar".into(),
                from_pack: true,
                kind: Kind::Mod,
                ..mods::LockEntry::default()
            }],
            skipped: Vec::new(),
            conflicts: Vec::new(),
        };
        lock.save(&instance).unwrap();

        let progress: Progress = Arc::new(|_| {});
        let prepared =
            prepare_instance(&http::client(), &dirs, &Pack::embedded(), &instance_of("1.21.11", "1.21.11"), None, true, &progress)
                .await
                .unwrap();

        assert_eq!(prepared, lock);
        assert!(!instance.join("mods").exists());
        assert!(!instance.join("servers.dat").exists());
    }

    #[test]
    fn playing_with_an_unknown_account_is_an_error() {
        let (_temp, dirs) = dirs();
        let (backend, next) = started(dirs);

        backend.send(Command::Play { account: Uuid::from_u128(9) });

        assert!(matches!(next(&backend), Event::Error(message) if message == "Não achei essa conta."));
    }

    #[test]
    fn killing_a_game_that_is_not_open_does_nothing() {
        let (_temp, dirs) = dirs();
        let (backend, next) = started(dirs);

        backend.send(Command::Kill(42));
        backend.send(Command::LoadMods);

        assert!(matches!(next(&backend), Event::Mods(None)));
    }

    #[test]
    fn removing_an_account_that_is_not_listed_does_nothing() {
        let (_temp, dirs) = dirs();
        let (backend, next) = started(dirs.clone());

        backend.send(Command::RemoveAccount(Uuid::from_u128(9)));
        backend.send(Command::LoadMods);

        assert!(matches!(next(&backend), Event::Mods(None)));
        assert!(!dirs.accounts_file().exists());
    }

    fn accounts_event(event: Event) -> (Accounts, Vec<uuid::Uuid>) {
        match event {
            Event::Accounts { list, expired } => (list, expired),
            other => panic!("esperava as contas, veio {other:?}"),
        }
    }

    #[test]
    fn offline_accounts_are_added_selected_and_removed() {
        let (_temp, dirs) = dirs();
        let (backend, next) = started(dirs.clone());

        backend.send(Command::AddOffline("Alt_01".into()));
        let (list, expired) = accounts_event(next(&backend));
        assert_eq!(list.accounts.len(), 1);
        assert_eq!(list.accounts[0].kind, crate::accounts::AccountKind::Offline);
        assert_eq!(list.selected().map(|account| account.name.as_str()), Some("Alt_01"));
        assert!(expired.is_empty());
        assert_eq!(Accounts::load(&dirs), list);
        let first = list.accounts[0].uuid;

        backend.send(Command::AddOffline("Alt_02".into()));
        let (list, _) = accounts_event(next(&backend));
        assert_eq!(list.accounts.len(), 2);
        assert_eq!(list.selected().map(|account| account.name.as_str()), Some("Alt_02"));

        backend.send(Command::SelectAccount(first));
        let (list, _) = accounts_event(next(&backend));
        assert_eq!(list.selected().map(|account| account.uuid), Some(first));

        backend.send(Command::RemoveAccount(first));
        let (list, _) = accounts_event(next(&backend));
        assert_eq!(list.accounts.len(), 1);
        assert_eq!(list.selected().map(|account| account.name.as_str()), Some("Alt_02"));
        assert_eq!(Accounts::load(&dirs), list);
    }

    #[test]
    fn a_bad_nick_is_an_error_and_changes_nothing() {
        let (_temp, dirs) = dirs();
        let (backend, next) = started(dirs.clone());

        backend.send(Command::AddOffline("ab".into()));
        assert!(matches!(next(&backend), Event::Error(message) if message == "O nick precisa ter de 3 a 16 caracteres."));
        assert!(!dirs.accounts_file().exists());
    }

    #[test]
    fn the_list_on_disk_is_announced_at_start() {
        let (_temp, dirs) = dirs();
        let mut list = Accounts::default();
        list.add_offline("Alt_01").unwrap();
        list.save(&dirs).unwrap();

        let (woke, waker) = std::sync::mpsc::channel();
        let backend = Backend::start(dirs, Pack::embedded(), None, move || {
            let _ = woke.send(());
        });
        let next = || {
            waker.recv_timeout(std::time::Duration::from_secs(10)).expect("backend acordou");
            backend.poll().expect("evento")
        };
        assert!(matches!(next(), Event::Config(_)));
        assert_eq!(accounts_event(next()).0, list);
    }


    /// The embedded pack with one more version, to tell the two apart.
    fn newer_pack_json() -> String {
        let mut value: serde_json::Value = serde_json::from_str(&Pack::embedded().to_json()).unwrap();
        value["versions"].as_array_mut().unwrap().push("26.5".into());
        value.to_string()
    }

    /// A server answering every request with `response`, and the published
    /// pack that points at it. The runtime has to outlive the test.
    fn published_at(
        dirs: &Dirs,
        response: Vec<u8>,
    ) -> (tokio::runtime::Runtime, Published, Arc<std::sync::atomic::AtomicUsize>) {
        let server = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let (url, hits) = server.block_on(http::test_server::serve(response));
        (server, Published { url, cache: dirs.pack_file() }, hits)
    }

    /// Waits for the server to have answered `count` requests and for the
    /// backend to have had time to act on the last answer.
    fn answered(hits: &std::sync::atomic::AtomicUsize, count: usize) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while hits.load(std::sync::atomic::Ordering::SeqCst) < count {
            assert!(std::time::Instant::now() < deadline, "o backend não buscou o pack");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }



    #[test]
    fn check_update_without_a_source_emits_nothing() {
        // Tests are development builds: they don't update themselves.
        let (temp, dirs) = dirs();
        let exe = temp.path().join("launcher.exe");
        std::fs::write(&exe, b"old").unwrap();
        let (backend, next) = started(dirs);

        backend.send(Command::CheckUpdate { exe: exe.clone() });
        backend.send(Command::LoadMods);

        assert!(matches!(next(&backend), Event::Mods(None)));
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
    }

    #[test]
    fn a_kept_icon_is_sent_without_asking_anyone() {
        let (_temp, dirs) = dirs();
        let url = "https://cdn.modrinth.com/data/a.png";
        icons::store(&dirs, "AAA", &vec![7; icons::SIDE * icons::SIDE * 4], url).unwrap();
        let (backend, next) = started(dirs);

        backend.send(Command::LoadIcons(vec![IconRequest { project: "AAA".into(), url: Some(url.into()) }]));

        assert!(matches!(next(&backend), Event::Icon { project, pixels } if project == "AAA" && pixels == vec![7; icons::SIDE * icons::SIDE * 4]));
    }

    fn instance_of(id: &str, minecraft: &str) -> Instance {
        Instance::new(id.into(), format!("Instância {id}"), minecraft.into())
    }

    /// Writes an instance straight to disk, as a folder that was already there.
    fn put(dirs: &Dirs, id: &str, name: &str, minecraft: &str) -> Instance {
        let instance = Instance::new(id.into(), name.into(), minecraft.into());
        instance.save(dirs).unwrap();
        instance
    }

    /// Takes events until `wanted` picks one; the others are dropped.
    fn until<T>(backend: &Backend, next: &impl Fn(&Backend) -> Event, wanted: impl Fn(Event) -> Option<T>) -> T {
        loop {
            if let Some(found) = wanted(next(backend)) {
                return found;
            }
        }
    }

    fn listed_in(event: Event) -> Option<(Vec<Listed>, Option<String>)> {
        match event {
            Event::Instances { list, selected } => Some((list, selected)),
            _ => None,
        }
    }

    fn error_in(event: Event) -> Option<String> {
        match event {
            Event::Error(message) => Some(message),
            _ => None,
        }
    }

    fn mods_in(event: Event) -> Option<Option<Lock>> {
        match event {
            Event::Mods(lock) => Some(lock),
            _ => None,
        }
    }

    fn ids(list: &[Listed]) -> Vec<&str> {
        list.iter().map(|listed| listed.instance.id.as_str()).collect()
    }

    /// A backend with one instance, "Rede Screen", there and selected, and
    /// nothing else on its way.
    fn settled(dirs: Dirs) -> (Backend, impl Fn(&Backend) -> Event) {
        put(&dirs, "rede-screen", "Rede Screen", "1.21.11");
        std::fs::write(dirs.config_file(), r#"{"selected_instance":"rede-screen"}"#).unwrap();
        started(dirs)
    }

    /// Nothing more comes out of the backend, given time to say it.
    fn quiet(backend: &Backend) -> bool {
        std::thread::sleep(std::time::Duration::from_millis(300));
        backend.poll().is_none()
    }

    #[test]
    fn a_new_install_has_no_instance_until_the_player_makes_one() {
        // Tests are development builds: no published pack unless asked for.
        let (_temp, dirs) = dirs();
        let (backend, next) = started(dirs.clone());

        backend.send(Command::RefreshPack);
        assert!(quiet(&backend));
        assert!(instances::list(&dirs).is_empty());

        backend.send(Command::CreateInstance { name: "Primeira".into(), minecraft: "1.21.11".into(), loader: Loader::Fabric });
        assert!(matches!(next(&backend), Event::Config(config) if config.selected_instance.as_deref() == Some("primeira")));
        let (list, selected) = listed_in(next(&backend)).expect("the list");
        assert_eq!((ids(&list), selected.as_deref()), (vec!["primeira"], Some("primeira")));
    }

    #[test]
    fn the_old_folders_are_instances_from_the_first_event() {
        let (_temp, dirs) = dirs();
        let old = dirs.instance("26.4");
        std::fs::create_dir_all(old.join("saves").join("mundo")).unwrap();
        Lock { mc_version: "26.4".into(), ..Lock::default() }.save(&old).unwrap();
        std::fs::create_dir_all(dirs.instance("1.21.11")).unwrap();
        std::fs::write(dirs.config_file(), r#"{"version":"26.4","extra_mods":["sodium"],"memory_mb":6144}"#).unwrap();

        let (woke, waker) = std::sync::mpsc::channel();
        let backend = Backend::start(dirs.clone(), Pack::embedded(), None, move || {
            let _ = woke.send(());
        });
        let next = |backend: &Backend| {
            waker.recv_timeout(std::time::Duration::from_secs(10)).expect("backend acordou");
            backend.poll().expect("evento")
        };

        assert!(matches!(next(&backend), Event::Config(config) if config.selected_instance.as_deref() == Some("26.4") && config.memory_mb == 6144));
        assert!(matches!(next(&backend), Event::Accounts { .. }));
        let (list, selected) = listed_in(next(&backend)).expect("the list");
        assert_eq!((ids(&list), selected.as_deref()), (vec!["1.21.11", "26.4"], Some("26.4")));
        assert_eq!(list[1].instance.name, "Minecraft 26.4");
        assert_eq!(list[1].instance.extra_mods, ["sodium"]);
        assert_eq!((list[1].mods, list[1].worlds), (Some(0), 1));
        assert!(old.join("saves").join("mundo").is_dir());

        let written = std::fs::read_to_string(dirs.config_file()).unwrap();
        assert!(written.contains("selected_instance") && !written.contains("extra_mods") && !written.contains("\"version\""), "{written}");
    }

    #[test]
    fn creating_selects_and_renaming_keeps_the_folder() {
        let (_temp, dirs) = dirs();
        let (backend, next) = settled(dirs.clone());

        backend.send(Command::CreateInstance { name: "  Teste ".into(), minecraft: "26.4".into(), loader: Loader::Fabric });
        assert!(matches!(next(&backend), Event::Config(config) if config.selected_instance.as_deref() == Some("teste")));
        let (list, selected) = listed_in(next(&backend)).unwrap();
        assert_eq!((ids(&list), selected.as_deref()), (vec!["rede-screen", "teste"], Some("teste")));
        assert_eq!((list[1].instance.name.as_str(), list[1].instance.minecraft.as_str()), ("Teste", "26.4"));
        assert!(matches!(next(&backend), Event::Mods(None)));

        backend.send(Command::RenameInstance { id: "teste".into(), name: "Outro nome".into() });
        let (list, selected) = listed_in(next(&backend)).unwrap();
        assert_eq!((ids(&list), selected.as_deref()), (vec!["teste", "rede-screen"], Some("teste")), "sorted by the new name");
        assert_eq!(list[0].instance.name, "Outro nome");
        assert!(dirs.instance("teste").is_dir() && !dirs.instance("outro-nome").exists());

        backend.send(Command::RenameInstance { id: "teste".into(), name: "rede screen".into() });
        assert_eq!(error_in(next(&backend)).as_deref(), Some("Já existe uma instância com esse nome."));
        backend.send(Command::CreateInstance { name: "Outro NOME".into(), minecraft: "26.4".into(), loader: Loader::Fabric });
        assert_eq!(error_in(next(&backend)).as_deref(), Some("Já existe uma instância com esse nome."));
        assert_eq!(instances::list(&dirs).len(), 2);
    }

    #[test]
    fn a_version_the_launcher_does_not_know_is_refused() {
        let (_temp, dirs) = dirs();
        let (backend, next) = settled(dirs.clone());

        backend.send(Command::CreateInstance { name: "Teste".into(), minecraft: "9.9.9".into(), loader: Loader::Fabric });

        assert_eq!(error_in(next(&backend)).as_deref(), Some("O launcher não conhece a versão 9.9.9 do Minecraft."));
        assert_eq!(instances::list(&dirs).len(), 1);
        assert!(!dirs.instance("teste").exists());
    }

    #[test]
    fn selecting_shows_the_mods_of_that_instance() {
        let (_temp, dirs) = dirs();
        put(&dirs, "a", "A", "26.4");
        put(&dirs, "b", "B", "26.4");
        let lock = Lock { mc_version: "26.4".into(), inputs: vec!["extra:sodium".into()], ..Lock::default() };
        lock.save(&dirs.instance("b")).unwrap();
        let (backend, next) = started(dirs.clone());

        backend.send(Command::SelectInstance("b".into()));
        assert!(matches!(next(&backend), Event::Config(config) if config.selected_instance.as_deref() == Some("b")));
        assert_eq!(listed_in(next(&backend)).unwrap().1.as_deref(), Some("b"));
        assert_eq!(mods_in(next(&backend)).unwrap(), Some(lock));

        backend.send(Command::SelectInstance("sumiu".into()));
        assert_eq!(error_in(next(&backend)).as_deref(), Some("Não achei essa instância."));
        // The window asked for one that is gone: it gets the list as it is now.
        assert_eq!(listed_in(next(&backend)).unwrap().1.as_deref(), Some("b"));
        assert_eq!(Config::load(&dirs).selected_instance.as_deref(), Some("b"));
    }

    #[test]
    fn an_instance_memory_of_its_own_is_kept_inside_the_limits() {
        let (_temp, dirs) = dirs();
        let (backend, next) = settled(dirs.clone());
        let memory = |backend: &Backend| until(backend, &next, listed_in).0[0].instance.memory_mb;

        backend.send(Command::SetInstanceMemory { id: "rede-screen".into(), memory_mb: Some(6144) });
        assert_eq!(memory(&backend), Some(6144));
        backend.send(Command::SetInstanceMemory { id: "rede-screen".into(), memory_mb: Some(99_999) });
        assert_eq!(memory(&backend), Some(16384));
        backend.send(Command::SetInstanceMemory { id: "rede-screen".into(), memory_mb: Some(1) });
        assert_eq!(memory(&backend), Some(1024));
        backend.send(Command::SetInstanceMemory { id: "rede-screen".into(), memory_mb: None });
        assert_eq!(memory(&backend), None);
        assert_eq!(instances::load(&dirs, "rede-screen").unwrap().memory_mb, None);
    }

    #[test]
    fn every_instance_can_be_deleted_the_last_one_included() {
        let (_temp, dirs) = dirs();
        let (backend, next) = settled(dirs.clone());

        backend.send(Command::CreateInstance { name: "Teste".into(), minecraft: "26.4".into(), loader: Loader::Fabric });
        until(&backend, &next, mods_in);
        std::fs::create_dir_all(dirs.instance("teste").join("saves").join("mundo")).unwrap();

        backend.send(Command::DeleteInstance("teste".into()));
        assert!(matches!(next(&backend), Event::Busy(true)));
        assert!(matches!(next(&backend), Event::Config(config) if config.selected_instance.as_deref() == Some("rede-screen")));
        let (list, selected) = listed_in(next(&backend)).unwrap();
        assert_eq!((ids(&list), selected.as_deref()), (vec!["rede-screen"], Some("rede-screen")));
        assert!(matches!(next(&backend), Event::Mods(None)));
        assert!(matches!(next(&backend), Event::Busy(false)));
        assert!(!dirs.instance("teste").exists());
        assert!(dirs.instance("rede-screen").is_dir());

        for crooked in ["..", "teste", "rede-screen/../.."] {
            backend.send(Command::DeleteInstance(crooked.into()));
            assert_eq!(error_in(next(&backend)).as_deref(), Some("Não achei essa instância."), "{crooked}");
        }
        assert!(dirs.config_file().is_file());

        // The last one goes too, and reading the pack brings none back.
        backend.send(Command::DeleteInstance("rede-screen".into()));
        assert!(matches!(next(&backend), Event::Busy(true)));
        assert!(matches!(next(&backend), Event::Config(config) if config.selected_instance.is_none()));
        let (list, selected) = listed_in(next(&backend)).unwrap();
        assert!(list.is_empty() && selected.is_none());
        assert!(matches!(next(&backend), Event::Mods(None)));
        assert!(matches!(next(&backend), Event::Busy(false)));
        assert!(!dirs.instance("rede-screen").exists());
        backend.send(Command::RefreshPack);
        assert!(quiet(&backend));
        assert!(instances::list(&dirs).is_empty());
    }

    #[test]
    fn two_folders_with_the_same_name_are_told_apart_by_id() {
        let (_temp, dirs) = dirs();
        put(&dirs, "x", "Igual", "26.4");
        put(&dirs, "y", "Igual", "26.4");
        let (backend, next) = started(dirs.clone());

        backend.send(Command::SelectInstance("y".into()));
        assert_eq!(until(&backend, &next, listed_in).1.as_deref(), Some("y"));
        until(&backend, &next, mods_in);

        backend.send(Command::RenameInstance { id: "y".into(), name: "Outra".into() });
        let (list, _) = listed_in(next(&backend)).unwrap();
        let named: Vec<(&str, &str)> = list.iter().map(|listed| (listed.instance.id.as_str(), listed.instance.name.as_str())).collect();
        assert_eq!(named, [("x", "Igual"), ("y", "Outra")]);

        backend.send(Command::DeleteInstance("y".into()));
        let (list, selected) = until(&backend, &next, listed_in);
        assert_eq!((ids(&list), selected.as_deref()), (vec!["x"], Some("x")));
        assert!(dirs.instance("x").join(instances::FILE).is_file());
    }

    #[test]
    fn a_selected_instance_that_vanished_falls_back() {
        let (_temp, dirs) = dirs();
        let (backend, next) = settled(dirs.clone());
        backend.send(Command::CreateInstance { name: "Teste".into(), minecraft: "26.4".into(), loader: Loader::Fabric });
        until(&backend, &next, mods_in);

        // The player deletes the selected folder by hand.
        std::fs::remove_dir_all(dirs.instance("teste")).unwrap();
        backend.send(Command::LoadInstances);
        let (list, selected) = listed_in(next(&backend)).unwrap();
        assert_eq!((ids(&list), selected.as_deref()), (vec!["rede-screen"], Some("rede-screen")));
        backend.send(Command::LoadMods);
        assert!(matches!(next(&backend), Event::Mods(None)), "answered for the one that is there");

        // And then the only one left: none is made in its place.
        std::fs::remove_dir_all(dirs.instance("rede-screen")).unwrap();
        backend.send(Command::LoadMods);
        assert!(matches!(next(&backend), Event::Mods(None)));
        backend.send(Command::LoadInstances);
        let (list, selected) = listed_in(next(&backend)).unwrap();
        assert!(list.is_empty() && selected.is_none());
    }

    #[test]
    fn the_window_cannot_change_the_selection_by_saving_the_config() {
        let (_temp, dirs) = dirs();
        let (backend, next) = settled(dirs.clone());

        let stale = Config { memory_mb: 2048, selected_instance: Some("outra".into()), ..Config::default() };
        backend.send(Command::SaveConfig(stale));

        assert!(matches!(next(&backend), Event::Config(config) if config.memory_mb == 2048 && config.selected_instance.as_deref() == Some("rede-screen")));
        assert_eq!(Config::load(&dirs).selected_instance.as_deref(), Some("rede-screen"));
    }

    #[test]
    fn worlds_and_screenshots_of_an_instance_are_listed() {
        let (_temp, dirs) = dirs();
        let (backend, next) = settled(dirs.clone());
        let folder = dirs.instance("rede-screen");
        for world in ["a", "b"] {
            std::fs::create_dir_all(folder.join("saves").join(world)).unwrap();
        }
        std::fs::create_dir_all(folder.join("screenshots")).unwrap();
        std::fs::write(folder.join("screenshots").join("1.png"), "x").unwrap();

        backend.send(Command::LoadWorlds("rede-screen".into()));

        let Event::Worlds { instance, worlds, screenshots } = next(&backend) else { panic!("esperava os mundos") };
        assert_eq!((instance.as_str(), worlds.len(), screenshots), ("rede-screen", 2, 1));
    }

    #[test]
    fn a_world_that_is_gone_opens_nothing() {
        let (_temp, dirs) = dirs();
        let (backend, next) = settled(dirs);
        backend.send(Command::PlayWorld { account: Uuid::from_u128(9), instance: "rede-screen".into(), folder: "Sumiu".into() });
        assert_eq!(error_in(next(&backend)).as_deref(), Some("Não achei o mundo “Sumiu” nesta instância."));
    }

    #[test]
    fn mods_without_an_instance_are_an_error_the_player_can_read() {
        let (_temp, dirs) = dirs();
        let (backend, next) = started(dirs);
        backend.send(Command::Search { source: Source::Modrinth, kind: Kind::Mod, query: "sodium".into(), offset: 0 });
        assert_eq!(error_in(next(&backend)).as_deref(), Some("Nenhuma instância ainda. Crie uma para continuar."));
    }

    /// What the handlers share, with no thread behind it: its events come
    /// out of the receiver.
    fn shared(dirs: Dirs, published: Option<Published>) -> (Arc<Shared>, std::sync::mpsc::Receiver<Event>) {
        let (events, receiver) = std::sync::mpsc::channel();
        (Arc::new(Shared::new(dirs, Pack::embedded(), published, events, Box::new(|| {}))), receiver)
    }

    fn drain(events: &std::sync::mpsc::Receiver<Event>) -> Vec<Event> {
        events.try_iter().collect()
    }

    #[test]
    fn extras_go_to_the_selected_instance_only() {
        let (_temp, dirs) = dirs();
        put(&dirs, "a", "A", "26.4");
        put(&dirs, "b", "B", "26.4");
        std::fs::write(dirs.config_file(), r#"{"selected_instance":"b"}"#).unwrap();
        let (shared, events) = shared(dirs.clone(), None);

        assert!(shared.set_extra(Kind::Mod, "sodium", true).is_some());
        assert_eq!(shared.set_extra(Kind::Mod, "sodium", true).as_deref(), Some("b"), "asking twice is fine");
        assert!(shared.set_extra(Kind::Shader, "bsl", true).is_some());

        let b = instances::load(&dirs, "b").unwrap();
        assert_eq!((b.extra_mods.as_slice(), b.extra_shaders.as_slice()), (&["sodium".to_string()][..], &["bsl".to_string()][..]));
        assert_eq!(instances::load(&dirs, "a").unwrap(), instance_of_named("a", "A", "26.4"));
        assert!(drain(&events).into_iter().filter_map(listed_in).count() >= 3, "the window is told every time");

        assert!(shared.set_extra(Kind::Mod, "sodium", false).is_some());
        assert!(instances::load(&dirs, "b").unwrap().extra_mods.is_empty());
        assert!(!std::fs::read_to_string(dirs.config_file()).unwrap().contains("sodium"), "nothing of it goes to the config");
    }

    fn instance_of_named(id: &str, name: &str, minecraft: &str) -> Instance {
        Instance::new(id.into(), name.into(), minecraft.into())
    }

    /// Three instances: two outside the pack, with nothing to download, and
    /// one the pack covers.
    fn a_b_and_the_network(dirs: &Dirs, selected: &str) {
        put(dirs, "a", "A", "1.20.1");
        put(dirs, "b", "B", "1.20.1");
        put(dirs, "rede-screen", "Rede Screen", "1.21.11");
        std::fs::write(dirs.config_file(), format!(r#"{{"selected_instance":"{selected}"}}"#)).unwrap();
    }

    #[tokio::test]
    async fn mods_are_synced_in_the_instance_that_was_selected_when_asked() {
        let (_temp, dirs) = dirs();
        a_b_and_the_network(&dirs, "a");
        let (shared, events) = shared(dirs.clone(), None);
        let asked = shared.current().map(|instance| instance.id);
        // The player opens B while the pack is being read.
        shared.select(Some("b".into()));
        drain(&events);

        Arc::clone(&shared).sync_mods(false, asked, None).await;

        assert!(Lock::load(&dirs.instance("a")).is_some(), "A was the one asked for");
        assert!(Lock::load(&dirs.instance("b")).is_none(), "B was only looked at");
        let sent = drain(&events);
        assert!(!sent.iter().any(|event| matches!(event, Event::Mods(_))), "the window is showing B: A's mods are not its");
        assert!(sent.iter().any(|event| matches!(event, Event::Instances { .. })), "A's row still gets its count");

        Arc::clone(&shared).sync_mods(false, Some("b".into()), None).await;
        assert!(drain(&events).iter().any(|event| matches!(event, Event::Mods(Some(_)))), "B's mods are");
    }

    #[test]
    fn a_command_acts_on_the_instance_it_was_given_for() {
        let (_temp, dirs) = dirs();
        a_b_and_the_network(&dirs, "a");
        let (shared, _events) = shared(dirs.clone(), None);
        let target = |asked: &str| shared.target(Some(asked.to_string())).map(|instance| instance.id);

        shared.select(Some("b".into()));
        assert_eq!(target("a").as_deref(), Some("a"), "not the one opened since");
        // Gone since: the one the launcher works on now.
        std::fs::remove_dir_all(dirs.instance("a")).unwrap();
        assert_eq!(target("a").as_deref(), Some("b"));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn a_delete_that_stops_half_way_says_so_and_keeps_the_instance_listed() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_temp, dirs) = dirs();
        a_b_and_the_network(&dirs, "a");
        std::fs::create_dir_all(dirs.instance("a").join("mods")).unwrap();
        let jar = dirs.instance("a").join("mods").join("a.jar");
        std::fs::write(&jar, "x").unwrap();
        let (shared, events) = shared(dirs.clone(), None);
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&jar).unwrap();

        Arc::clone(&shared).delete_instance("a".into()).await;

        let (mut errors, mut lists) = (Vec::new(), Vec::new());
        for event in drain(&events) {
            match event {
                Event::Error(message) => errors.push(message),
                Event::Instances { list, selected } => lists.push((list, selected)),
                _ => {},
            }
        }
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with("Não consegui apagar A inteira"), "{}", errors[0]);
        assert!(errors[0].ends_with("Feche o que estiver usando a pasta e apague de novo."), "{}", errors[0]);
        let (list, selected) = lists.pop().expect("the list");
        assert_eq!((ids(&list), selected.as_deref()), (vec!["a", "b", "rede-screen"], Some("a")));

        drop(held);
        Arc::clone(&shared).delete_instance("a".into()).await;
        assert!(!dirs.instance("a").exists());
        assert!(drain(&events).into_iter().filter_map(error_in).next().is_none());
    }

    #[tokio::test]
    async fn a_preload_gives_way_to_a_game_being_opened() {
        let (_temp, dirs) = dirs();
        let (shared, _events) = shared(dirs, None);
        let going = tokio::spawn(std::future::pending());
        let watch = going.abort_handle();
        *shared.preload.lock().unwrap() = Some(going);

        shared.stop_preload().await;
        assert!(watch.is_finished() && shared.preload.lock().unwrap().is_none());

        // And none starts while something is being prepared.
        shared.games.lock().unwrap().begin_mods().unwrap();
        Arc::clone(&shared).preload("1.21.11".into(), Loader::Fabric);
        assert!(shared.preload.lock().unwrap().is_none());
    }

    #[test]
    fn a_mod_of_the_pack_can_be_turned_off_removed_and_brought_back() {
        let (_temp, dirs) = dirs();
        a_b_and_the_network(&dirs, "rede-screen");
        let folder = dirs.instance("rede-screen");
        let (shared, events) = shared(dirs.clone(), None);
        let kept = || instances::load(&dirs, "rede-screen").unwrap();

        // Before the first download the pack's name for it is all there is.
        Arc::clone(&shared).handle(Command::SetEnabled { project: "simple-voice-chat".into(), enabled: false });
        assert_eq!(kept().disabled, ["simple-voice-chat"]);

        let entry = mods::LockEntry {
            project_id: "9eGKb6K1".into(),
            slug: Some("simple-voice-chat".into()),
            filename: "voz.jar".into(),
            from_pack: true,
            disabled: true,
            ..mods::LockEntry::default()
        };
        Lock { entries: vec![entry], ..Lock::default() }.save(&folder).unwrap();
        std::fs::create_dir_all(folder.join("mods")).unwrap();
        std::fs::write(folder.join("mods/voz.jar.disabled"), "x").unwrap();
        Arc::clone(&shared).handle(Command::SetEnabled { project: "9eGKb6K1".into(), enabled: true });
        assert!(kept().disabled.is_empty(), "under either name");
        assert!(folder.join("mods/voz.jar").is_file());

        shared.set_extra(Kind::Mod, "9eGKb6K1", false).unwrap();
        assert_eq!(kept().removed_mods, ["9eGKb6K1"]);
        shared.set_extra(Kind::Mod, "9eGKb6K1", true).unwrap();
        assert!(kept().removed_mods.is_empty());
        shared.set_extra(Kind::Mod, "9eGKb6K1", false).unwrap();
        assert_eq!(kept().removed_mods, ["9eGKb6K1"], "it leaves for good even when it was added as well");
        assert!(drain(&events).into_iter().filter_map(error_in).next().is_none());
    }

    #[test]
    fn files_of_the_player_are_announced_once_and_left_alone_while_something_is_prepared() {
        let (_temp, dirs) = dirs();
        a_b_and_the_network(&dirs, "a");
        let pack = dirs.root.join("textura.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&pack).unwrap());
        zip.start_file("pack.mcmeta", zip::write::SimpleFileOptions::default()).unwrap();
        zip.finish().unwrap();
        let (shared, events) = shared(dirs.clone(), None);
        let run = |command| Arc::clone(&shared).handle(command);
        let sent = || drain(&events).into_iter().filter_map(|event| if let Event::Files(files) = event { Some(files.len()) } else { None }).collect::<Vec<_>>();

        run(Command::AddFiles { instance: "a".into(), kind: Kind::Resourcepack, paths: vec![pack.clone()] });
        assert_eq!(sent(), [1]);
        run(Command::LoadMods);
        assert!(sent().is_empty(), "nothing changed");

        shared.games.lock().unwrap().begin_mods().unwrap();
        run(Command::DeleteFile { kind: Kind::Resourcepack, filename: "textura.zip".into(), disabled: false });
        assert!(dirs.instance("a").join("resourcepacks/textura.zip").is_file());
        shared.games.lock().unwrap().finish();
        run(Command::DeleteFile { kind: Kind::Resourcepack, filename: "textura.zip".into(), disabled: false });
        assert_eq!(sent(), [0]);
        assert!(pack.is_file(), "the original stays");
    }

    #[test]
    fn an_extra_without_an_instance_is_refused() {
        let (_temp, dirs) = dirs();
        let (shared, events) = shared(dirs, None);
        assert!(shared.set_extra(Kind::Mod, "sodium", true).is_none());
        assert!(drain(&events).into_iter().filter_map(error_in).any(|message| message.starts_with("Nenhuma instância ainda.")));
    }

    /// The embedded pack moved to 26.4 alone.
    fn pack_that_left_1_21_11() -> String {
        let mut value: serde_json::Value = serde_json::from_str(&Pack::embedded().to_json()).unwrap();
        value["versions"] = serde_json::json!(["26.4"]);
        value["default_version"] = "26.4".into();
        value["mods"].as_array_mut().unwrap().retain(|entry| entry.get("minecraft").is_none());
        value.to_string()
    }

    #[tokio::test]
    async fn a_pack_that_leaves_the_version_changes_no_instance() {
        let (_temp, dirs) = dirs();
        let old = put(&dirs, "rede-screen", "Rede Screen", "1.21.11");
        std::fs::write(dirs.config_file(), r#"{"selected_instance":"rede-screen"}"#).unwrap();
        let (url, _hits) = http::test_server::serve(http::test_server::ok(pack_that_left_1_21_11().as_bytes())).await;
        let (shared, events) = shared(dirs.clone(), Some(Published { url, cache: dirs.pack_file() }));
        let account = Account { uuid: Uuid::from_u128(1), name: "Miguel".into(), kind: crate::accounts::AccountKind::Offline };
        let game = shared.games.lock().unwrap().opened(account, &old);

        shared.refresh_pack().await;

        assert!(drain(&events).iter().any(|event| matches!(event, Event::Pack(_))));
        assert_eq!(instances::list(&dirs), [old]);
        assert_eq!(shared.config().selected_instance.as_deref(), Some("rede-screen"));

        // In use it stays; closed, it can go.
        Arc::clone(&shared).delete_instance("rede-screen".into()).await;
        let refused: Vec<String> = drain(&events).into_iter().filter_map(error_in).collect();
        assert_eq!(refused, ["Feche primeiro o jogo aberto em Rede Screen."]);
        assert!(dirs.instance("rede-screen").is_dir());

        shared.games.lock().unwrap().closed(game.id);
        Arc::clone(&shared).delete_instance("rede-screen".into()).await;
        assert!(!dirs.instance("rede-screen").exists());
        assert!(shared.current().is_none());
    }

    #[tokio::test]
    async fn a_game_of_a_closed_launcher_is_taken_back() {
        let (_temp, dirs) = dirs();
        let instance = put(&dirs, "a", "A", "26.4");
        let account = Account { uuid: Uuid::from_u128(1), name: "Alt_01".into(), kind: crate::accounts::AccountKind::Offline };
        let mut child = running::tests::sleeper(&dirs.instance("a"));
        let opened = Games::default().opened(account.clone(), &instance);
        let mut record = Record::keep(&dirs, &opened, child.id()).unwrap();
        record.started -= chrono::Duration::seconds(100);
        std::fs::write(dirs.running().join(format!("{}.json", child.id())), serde_json::to_vec(&record).unwrap()).unwrap();
        std::fs::create_dir_all(dirs.instance("a").join("logs")).unwrap();
        std::fs::write(dirs.instance("a").join("logs/latest.log"), "[10:00:00] [main/INFO]: oi\n").unwrap();

        let (shared, events) = shared(dirs.clone(), None);
        shared.find_games();
        let game = shared.games.lock().unwrap().open()[0].clone();
        assert_eq!((game.account.uuid, game.instance.as_str()), (account.uuid, "a"));
        assert!(game.started.elapsed().as_secs() >= 100);
        assert!(shared.games.lock().unwrap().begin_launch(&account).is_err(), "the account is in use");

        Arc::clone(&shared).handle(Command::Kill(game.id));
        for _ in 0..100 {
            // Someone has to collect it, as the system does for a launcher that is gone.
            let _ = child.try_wait();
            if shared.games.lock().unwrap().open().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(shared.games.lock().unwrap().open().is_empty());
        let lines: Vec<String> = drain(&events).into_iter().filter_map(|event| match event { Event::Log { line, .. } => Some(line), _ => None }).collect();
        assert_eq!(lines, ["[10:00:00] [main/INFO]: oi", "[launcher] O jogo fechou."]);
        assert!(instances::load(&dirs, "a").unwrap().playtime_secs >= 100);
        assert!(running::still_open(&dirs).is_empty());
    }

    #[test]
    fn a_newer_published_pack_takes_effect_once() {
        let (_temp, dirs) = dirs();
        let (_server, published, hits) = published_at(&dirs, http::test_server::ok(newer_pack_json().as_bytes()));
        let (backend, next) = started_with(dirs.clone(), Some(published.clone()));

        backend.send(Command::RefreshPack);
        let Event::Pack(pack) = next(&backend) else { panic!("esperava o pack novo") };
        assert!(pack.versions.iter().any(|version| version == "26.5"));
        assert_eq!(published.cached(), Some(pack), "kept for a start without network");

        // The same pack again is not news.
        backend.send(Command::RefreshPack);
        answered(&hits, 2);
        assert!(quiet(&backend));
    }

    #[test]
    fn a_published_pack_that_cannot_be_had_changes_nothing() {
        for response in [http::test_server::NOT_FOUND.to_vec(), http::test_server::ok(b"<html>oops</html>")] {
            let (_temp, dirs) = dirs();
            let (_server, published, hits) = published_at(&dirs, response);
            let (backend, _next) = started_with(dirs.clone(), Some(published));

            backend.send(Command::RefreshPack);
            answered(&hits, 1);

            // The launcher goes on with the pack it had.
            assert!(quiet(&backend));
            assert!(!dirs.pack_file().exists());
        }
    }

    #[test]
    fn the_game_gets_the_instance_memory_and_opens_at_the_menu() {
        let pack = Pack::embedded();
        let config = Config { memory_mb: 4096, ..Config::default() };
        let network = instance_of("a", "1.21.11");
        let own = Instance { memory_mb: Some(8192), ..instance_of("b", "1.20.1") };

        assert!(pack.covers(&network.minecraft));
        let options = launch_options(&config, &network);
        assert_eq!((options.memory_mb, options.quick_play), (4096, None), "not even where the pack has a server");

        let options = launch_options(&config, &own);
        assert_eq!((options.memory_mb, options.quick_play), (8192, None));
    }

    #[tokio::test]
    async fn an_instance_outside_the_pack_keeps_its_server_list() {
        let (_temp, dirs) = dirs();
        let instance = put(&dirs, "fora", "Fora", "1.20.1");
        let progress: Progress = Arc::new(|_| {});

        // Nothing of the pack and no extras: nothing to ask anyone.
        let lock = prepare_instance(&http::client(), &dirs, &Pack::embedded(), &instance, None, false, &progress).await.unwrap();

        assert!(lock.entries.is_empty());
        assert_eq!(lock.mc_version, "1.20.1");
        assert!(!dirs.instance("fora").join("servers.dat").exists());
    }

    #[tokio::test]
    async fn a_new_instance_gets_the_options_of_the_one_played_last() {
        let (_temp, dirs) = dirs();
        write_options(&dirs, "antiga", "fov:90");
        let instance = put(&dirs, "nova", "Nova", "1.20.1");
        let progress: Progress = Arc::new(|_| {});

        prepare_instance(&http::client(), &dirs, &Pack::embedded(), &instance, Some("antiga"), false, &progress).await.unwrap();

        assert_eq!(std::fs::read_to_string(dirs.instance("nova").join("options.txt")).unwrap(), "fov:90");
    }
}
