//! The launcher without a window: takes [`Command`]s, answers with [`Event`]s.
//!
//! It runs on its own thread with its own async runtime, so nothing here ever
//! blocks whoever is drawing the interface.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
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
    http,
    icons::{self, IconRequest, Modrinth},
    instances::Instance,
    install::{self, InstallError, Progress, ProgressUpdate},
    launch::{self, LaunchOptions, Session},
    meta::{self, MetaError},
    mods::{self, Kind, Lock, ModsError},
    pack::{Pack, Published},
    ping::{self, PingResult},
    servers::{self, ServerListChange},
    skins::{self, Mojang},
    update::{self, Outcome},
};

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
    /// Find the icons of those Modrinth projects; answers with one
    /// [`Event::Icon`] per icon found, first the one kept from last time,
    /// then a newer one if any.
    LoadIcons(Vec<IconRequest>),
    /// Prepare everything and start a game for `account`; `connect` joins
    /// the server right away.
    Play { account: Uuid, connect: bool },
    /// Close that game. A game that is not open is nothing to do.
    Kill(GameId),
    /// Show what is installed for the chosen version, without touching the network.
    LoadMods,
    /// Look for newer builds of every mod and install them.
    RefreshMods,
    Search { kind: Kind, query: String, offset: usize },
    /// Put a Modrinth project of that kind on top of the pack, and install it.
    Add { kind: Kind, project: String },
    Remove { kind: Kind, project: String },
    Ping,
    SaveConfig(Config),
    /// Read the published pack again; answers with [`Event::Pack`] if it changed.
    RefreshPack,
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
    Server(Option<PingResult>),
    Mods(Option<Lock>),
    SearchResults { kind: Kind, query: String, offset: usize, result: ModrinthSearchResult },
    /// The pack in effect changed: a newer one was published.
    Pack(Pack),
    /// There is a newer launcher: already in place, or to be downloaded by hand.
    Update(Outcome),
}

#[derive(thiserror::Error, Debug)]
pub enum LaunchError {
    #[error(transparent)]
    Account(#[from] AccountError),
    #[error(transparent)]
    Meta(#[from] MetaError),
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error(transparent)]
    Mods(#[from] ModsError),
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("não consegui iniciar o Java ({java}): {source}")]
    Spawn { java: PathBuf, source: std::io::Error },
}

pub struct Launched {
    pub child: tokio::process::Child,
    pub mc_version: String,
    pub lock: Lock,
}

/// Gives a new version's game folder the `options.txt` of the version played
/// last, so the player does not set everything up again. Never replaces one
/// that is already there.
pub(crate) fn seed_options(dirs: &Dirs, mc_version: &str, last_version: Option<&str>) -> std::io::Result<bool> {
    let Some(last_version) = last_version.filter(|last| *last != mc_version) else {
        return Ok(false);
    };
    let source = dirs.instance(last_version).join("options.txt");
    let target = dirs.instance(mc_version).join("options.txt");
    if target.exists() || !source.is_file() {
        return Ok(false);
    }
    std::fs::create_dir_all(dirs.instance(mc_version))?;
    std::fs::copy(source, target)?;
    Ok(true)
}

/// Everything the game needs, on disk and checked.
pub struct Prepared {
    pub mc_version: String,
    pub version: schema::version::MinecraftVersion,
    pub files: install::GameFiles,
    pub instance: PathBuf,
    pub lock: Lock,
}

/// Version files, Java, mods and the server list for the chosen version.
/// `frozen`: a game of this version is open, so its mods and server list are
/// left as they are (see [`prepare_instance`]).
pub async fn prepare(
    client: &reqwest::Client,
    dirs: &Dirs,
    pack: &Pack,
    config: &Config,
    frozen: bool,
    progress: &Progress,
) -> Result<Prepared, LaunchError> {
    let mc_version = pack.version_or_default(config.version.as_deref()).to_string();

    progress(ProgressUpdate { label: "Conferindo a versão", done: 0, total: 0 });
    let version = meta::resolve_version(client, dirs, &mc_version).await?;
    let files = install::install_game(client, dirs, &version, config.java_path.as_deref(), progress).await?;

    let lock = prepare_instance(client, dirs, pack, config, &mc_version, frozen, progress).await?;
    let instance = dirs.instance(&mc_version);
    Ok(Prepared { mc_version, version, files, instance, lock })
}

/// The version's game folder: options, mods and the server list. With
/// `frozen` a game of this version is open and using the folder: on Windows
/// its mod jars are locked, so nothing is resolved, downloaded, swapped or
/// removed, `servers.dat` is not rewritten, and the lock on disk (the one the
/// open game was checked against) is what this game gets too.
pub(crate) async fn prepare_instance(
    client: &reqwest::Client,
    dirs: &Dirs,
    pack: &Pack,
    config: &Config,
    mc_version: &str,
    frozen: bool,
    progress: &Progress,
) -> Result<Lock, LaunchError> {
    let instance = dirs.instance(mc_version);
    let io_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source| LaunchError::Io { path, source }
    };
    std::fs::create_dir_all(&instance).map_err(io_error(&instance))?;
    seed_options(dirs, mc_version, config.last_version.as_deref()).map_err(io_error(&instance))?;

    if frozen {
        return Ok(Lock::load(&instance).unwrap_or_default());
    }

    let lock = mods::sync(client, &instance, pack, config.extras(), mc_version, false, progress).await?;

    let servers_dat = instance.join("servers.dat");
    match servers::ensure_server(&servers_dat, &pack.server.name, &pack.server.address) {
        Ok(ServerListChange::SkippedUnreadable) => log::warn!("servers.dat ilegível; a lista de servidores ficou como estava"),
        Ok(_) => {},
        Err(error) => log::warn!("não consegui gravar servers.dat: {error}"),
    }
    Ok(lock)
}

/// Starts the game that [`prepare`] left ready.
pub fn start(
    prepared: Prepared,
    pack: &Pack,
    config: &Config,
    session: &Session,
    connect: bool,
) -> Result<Launched, LaunchError> {
    let options = LaunchOptions { memory_mb: config.memory_mb, quick_play: connect.then(|| pack.server.address.clone()) };
    let args = launch::build_args(&prepared.version, &prepared.files, &prepared.instance, session, &options);
    let java = prepared.files.java;
    let child = launch::spawn(&java, args, &prepared.instance).map_err(|source| LaunchError::Spawn { java, source })?;
    Ok(Launched { child, mc_version: prepared.mc_version, lock: prepared.lock })
}

/// The whole road from "the player pressed play" to a running game.
pub async fn prepare_and_launch(
    client: &reqwest::Client,
    dirs: &Dirs,
    pack: &Pack,
    config: &Config,
    session: &Session,
    connect: bool,
    frozen: bool,
    progress: &Progress,
) -> Result<Launched, LaunchError> {
    let prepared = prepare(client, dirs, pack, config, frozen, progress).await?;
    progress(ProgressUpdate { label: "Abrindo o jogo", done: 0, total: 0 });
    start(prepared, pack, config, session, connect)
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
                    let config = Config::load(&dirs);
                    let accounts = Accounts::load(&dirs);
                    let shared = Arc::new(Shared {
                        client: http::client(),
                        dirs,
                        pack: Mutex::new(pack),
                        published,
                        config: Mutex::new(config.clone()),
                        accounts: Mutex::new(accounts),
                        expired: Mutex::new(HashSet::new()),
                        games: Mutex::new(Games::default()),
                        kills: Mutex::new(HashMap::new()),
                        login: Mutex::new(None),
                        events: event_sender,
                        wake: Box::new(wake),
                    });
                    shared.emit(Event::Config(config));
                    shared.emit_accounts();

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
/// window sees the changes in the order they happened. Sending never blocks.
/// When two of `games`, `kills`, `accounts` and `expired` are needed at once
/// they are taken in that order.
struct Shared {
    client: reqwest::Client,
    dirs: Dirs,
    pack: Mutex<Pack>,
    published: Option<Published>,
    config: Mutex<Config>,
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

    /// Reads the published pack and, when it is not the one in effect, puts
    /// it in effect and tells the interface. Without it nothing changes.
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

    fn mc_version(&self) -> String {
        self.pack().version_or_default(self.config().version.as_deref()).to_string()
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
            Command::LoadIcons(requests) => {
                tokio::spawn(async move {
                    let found = |project: &str, pixels: Vec<u8>| self.emit(Event::Icon { project: project.to_string(), pixels });
                    icons::load(&self.client, &self.dirs, &Modrinth::official(), requests, &found).await;
                });
            },
            Command::Play { account, connect } => {
                tokio::spawn(self.play(account, connect));
            },
            Command::Kill(id) => {
                let kill = self.kills.lock().unwrap().get(&id).cloned();
                if let Some(kill) = kill {
                    kill.notify_one();
                }
            },
            Command::LoadMods => {
                let lock = Lock::load(&self.dirs.instance(&self.mc_version()));
                self.emit(Event::Mods(lock));
            },
            Command::RefreshMods => {
                tokio::spawn(self.sync_mods(true));
            },
            Command::Add { kind, project } => {
                self.save_config(|config| {
                    let extras = config.extras_mut(kind);
                    if !extras.contains(&project) {
                        extras.push(project);
                    }
                });
                tokio::spawn(self.sync_mods(false));
            },
            Command::Remove { kind, project } => {
                self.save_config(|config| config.extras_mut(kind).retain(|extra| *extra != project));
                tokio::spawn(self.sync_mods(false));
            },
            Command::Search { kind, query, offset } => {
                tokio::spawn(async move {
                    match mods::search(&self.client, kind, &query, &self.mc_version(), offset).await {
                        Ok(result) => self.emit(Event::SearchResults { kind, query, offset, result }),
                        Err(error) => self.error(error),
                    }
                });
            },
            Command::Ping => {
                tokio::spawn(async move {
                    let result = ping::ping(&self.pack().server.address).await;
                    self.emit(Event::Server(result.ok()));
                });
            },
            Command::SaveConfig(config) => self.save_config(|current| *current = config),
            Command::RefreshPack => {
                tokio::spawn(async move { self.refresh_pack().await });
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

    /// Installs, removes or updates mods outside of a launch.
    async fn sync_mods(self: Arc<Self>, refresh: bool) {
        let begun = {
            let mut games = self.games.lock().unwrap();
            let begun = games.begin_mods();
            if begun.is_ok() {
                self.emit(Event::Busy(true));
            }
            begun
        };
        if let Err(refusal) = begun {
            self.error(refusal);
            return;
        }
        self.refresh_pack().await;
        let pack = self.pack();
        let mc_version = self.mc_version();
        let instance = self.dirs.instance(&mc_version);
        let config = self.config();
        match mods::sync(&self.client, &instance, &pack, config.extras(), &mc_version, refresh, &self.progress()).await {
            Ok(lock) => self.emit(Event::Mods(Some(lock))),
            Err(error) => self.error(error),
        }
        let mut games = self.games.lock().unwrap();
        games.finish();
        self.emit(Event::Busy(false));
    }

    /// Opens a game for `account` and stays with it until it closes.
    ///
    /// Once `begin_launch` said yes, every way out goes through `finish` (no
    /// game) or `opened` and later `closed` (a game), so the books never
    /// keep a preparation or a game that is not there.
    async fn play(self: Arc<Self>, account: Uuid, connect: bool) {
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

        // Every failure of the preparation comes out of this block.
        let launched = async {
            self.refresh_pack().await;
            let pack = self.pack();
            let config = self.config();
            self.emit(Event::Progress { label: "Conferindo a conta".into(), done: 0, total: 0 });
            let session = account::session(&self.client, &account).await?;
            // Nothing else can open a game while this one prepares, so the
            // answer holds until it is open.
            let mc_version = pack.version_or_default(config.version.as_deref());
            let frozen = self.games.lock().unwrap().running_in(mc_version);
            let launched =
                prepare_and_launch(&self.client, &self.dirs, &pack, &config, &session, connect, frozen, &self.progress())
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
            // Until the backend knows instances, the folder is the version.
            let version = launched.mc_version.clone();
            let game = games.opened(account, &Instance::new(version.clone(), version.clone(), version));
            self.kills.lock().unwrap().insert(game.id, Arc::clone(&kill));
            self.emit_games(&games);
            self.emit(Event::Busy(false));
            game
        };
        if !frozen {
            self.emit(Event::Mods(Some(launched.lock)));
        }
        let mc_version = launched.mc_version;
        self.save_config(|config| config.last_version = Some(mc_version));

        // Only now: the window drops lines of a game it does not know yet.
        let token: Arc<str> = token.into();
        if let Some(stdout) = launched.child.stdout.take() {
            tokio::spawn(forward_output(Arc::clone(&self), game.id, stdout, Arc::clone(&token)));
        }
        if let Some(stderr) = launched.child.stderr.take() {
            tokio::spawn(forward_output(Arc::clone(&self), game.id, stderr, token));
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
        self.emit(Event::Log { game: Some(game.id), line });
        let mut games = self.games.lock().unwrap();
        games.closed(game.id);
        self.kills.lock().unwrap().remove(&game.id);
        self.emit_games(&games);
    }
}

/// Sends one game's output to the interface, one line per event.
async fn forward_output(shared: Arc<Shared>, game: GameId, output: impl AsyncRead + Unpin, token: Arc<str>) {
    let mut reader = BufReader::new(output);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let text = String::from_utf8_lossy(&line);
                shared.emit(Event::Log { game: Some(game), line: launch::redact(text.trim_end(), &token) });
            },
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
        for _ in 0..2 {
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
            }],
            skipped: Vec::new(),
            conflicts: Vec::new(),
        };
        lock.save(&instance).unwrap();

        let progress: Progress = Arc::new(|_| {});
        let prepared =
            prepare_instance(&http::client(), &dirs, &Pack::embedded(), &Config::default(), "1.21.11", true, &progress)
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

        backend.send(Command::Play { account: Uuid::from_u128(9), connect: false });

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

    #[test]
    fn refresh_pack_without_a_source_emits_nothing() {
        // Tests are development builds: no published pack unless asked for.
        let (_temp, dirs) = dirs();
        let (backend, next) = started(dirs);

        backend.send(Command::RefreshPack);
        backend.send(Command::LoadMods);

        assert!(matches!(next(&backend), Event::Mods(None)));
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
        assert!(backend.poll().is_none());
    }

    #[test]
    fn a_published_pack_that_cannot_be_had_changes_nothing() {
        for response in [http::test_server::NOT_FOUND.to_vec(), http::test_server::ok(b"<html>oops</html>")] {
            let (_temp, dirs) = dirs();
            let (_server, published, hits) = published_at(&dirs, response);
            let (backend, next) = started_with(dirs.clone(), Some(published));

            backend.send(Command::RefreshPack);
            answered(&hits, 1);
            assert!(backend.poll().is_none());

            // The launcher goes on with the pack it had.
            backend.send(Command::LoadMods);
            assert!(matches!(next(&backend), Event::Mods(None)));
            assert!(!dirs.pack_file().exists());
        }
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
}
