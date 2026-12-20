//! The launcher without a window: takes [`Command`]s, answers with [`Event`]s.
//!
//! It runs on its own thread with its own async runtime, so nothing here ever
//! blocks whoever is drawing the interface.

use std::{
    collections::HashSet,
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
    accounts::Accounts,
    config::Config,
    dirs::Dirs,
    http,
    install::{self, InstallError, Progress, ProgressUpdate},
    launch::{self, LaunchOptions, Session},
    meta::{self, MetaError},
    mods::{self, Lock, ModsError},
    pack::{Pack, Published},
    ping::{self, PingResult},
    servers::{self, ServerListChange},
    update::{self, Outcome},
};

#[derive(Clone, Debug)]
pub enum Command {
    /// Adds a Microsoft account, or logs an existing one in again.
    Login,
    AddOffline(String),
    SelectAccount(Uuid),
    RemoveAccount(Uuid),
    /// Prepare everything and start the game; `connect` joins the server right away.
    Play { connect: bool },
    Kill,
    /// Show what is installed for the chosen version, without touching the network.
    LoadMods,
    /// Look for newer builds of every mod and install them.
    RefreshMods,
    Search { query: String, offset: usize },
    AddMod(String),
    RemoveMod(String),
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
    /// `Some`: the Microsoft page the player has to open to log in.
    /// `None`: the login ended, either way.
    LoginUrl(Option<String>),
    Progress { label: String, done: u64, total: u64 },
    State(RunState),
    /// One line of game output, already without the account token.
    Log(String),
    Error(String),
    Server(Option<PingResult>),
    Mods(Option<Lock>),
    SearchResults { query: String, offset: usize, result: ModrinthSearchResult },
    /// The pack in effect changed: a newer one was published.
    Pack(Pack),
    /// There is a newer launcher: already in place, or to be downloaded by hand.
    Update(Outcome),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    Idle,
    Preparing,
    Running,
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
pub async fn prepare(
    client: &reqwest::Client,
    dirs: &Dirs,
    pack: &Pack,
    config: &Config,
    progress: &Progress,
) -> Result<Prepared, LaunchError> {
    let mc_version = pack.version_or_default(config.version.as_deref()).to_string();

    progress(ProgressUpdate { label: "Conferindo a versão", done: 0, total: 0 });
    let version = meta::resolve_version(client, dirs, &mc_version).await?;
    let files = install::install_game(client, dirs, &version, config.java_path.as_deref(), progress).await?;

    let instance = dirs.instance(&mc_version);
    let io_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source| LaunchError::Io { path, source }
    };
    std::fs::create_dir_all(&instance).map_err(io_error(&instance))?;
    seed_options(dirs, &mc_version, config.last_version.as_deref()).map_err(io_error(&instance))?;

    let lock = mods::sync(client, &instance, pack, &config.extra_mods, &mc_version, false, progress).await?;

    let servers_dat = instance.join("servers.dat");
    match servers::ensure_server(&servers_dat, &pack.server.name, &pack.server.address) {
        Ok(ServerListChange::SkippedUnreadable) => log::warn!("servers.dat ilegível; a lista de servidores ficou como estava"),
        Ok(_) => {},
        Err(error) => log::warn!("não consegui gravar servers.dat: {error}"),
    }

    Ok(Prepared { mc_version, version, files, instance, lock })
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
    progress: &Progress,
) -> Result<Launched, LaunchError> {
    let prepared = prepare(client, dirs, pack, config, progress).await?;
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
                        state: Mutex::new(RunState::Idle),
                        kill: Notify::new(),
                        login: Mutex::new(None),
                        events: event_sender,
                        wake: Box::new(wake),
                    });
                    shared.emit(Event::Config(config));
                    shared.emit_accounts();
                    shared.emit(Event::State(RunState::Idle));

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

struct Shared {
    client: reqwest::Client,
    dirs: Dirs,
    pack: Mutex<Pack>,
    published: Option<Published>,
    config: Mutex<Config>,
    accounts: Mutex<Accounts>,
    /// Accounts whose Microsoft session no longer works; cleared by logging in again.
    expired: Mutex<HashSet<Uuid>>,
    state: Mutex<RunState>,
    kill: Notify,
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

    fn set_state(&self, state: RunState) {
        *self.state.lock().unwrap() = state;
        self.emit(Event::State(state));
    }

    /// Moves from idle to preparing, or says no when a game is already on its way.
    fn try_begin(&self) -> bool {
        let mut state = self.state.lock().unwrap();
        if *state != RunState::Idle {
            return false;
        }
        *state = RunState::Preparing;
        drop(state);
        self.emit(Event::State(RunState::Preparing));
        true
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

    /// Changes the list in memory, writes it down and tells the window. A
    /// disk failure is reported, but the list in memory is what counts.
    fn change_accounts(&self, change: impl FnOnce(&mut Accounts)) {
        let saved = {
            let mut accounts = self.accounts.lock().unwrap();
            change(&mut accounts);
            accounts.save(&self.dirs)
        };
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
                // Checked first so a refused nick leaves the file alone.
                let problem = self.accounts.lock().unwrap().nick_problem(&nick);
                match problem {
                    Some(problem) => self.error(problem),
                    None => self.change_accounts(|accounts| {
                        let _ = accounts.add_offline(&nick);
                    }),
                }
            },
            Command::SelectAccount(uuid) => {
                let listed = self.accounts.lock().unwrap().get(uuid).is_some();
                if listed {
                    self.change_accounts(|accounts| {
                        accounts.select(uuid);
                    });
                }
            },
            Command::RemoveAccount(uuid) => {
                if *self.state.lock().unwrap() != RunState::Idle {
                    self.error("Feche o jogo antes de remover a conta.");
                    return;
                }
                let mut removed = None;
                self.change_accounts(|accounts| removed = accounts.remove(uuid));
                self.expired.lock().unwrap().remove(&uuid);
                if let Some(account) = removed {
                    tokio::spawn(async move {
                        if let Err(error) = account::forget(&account).await {
                            self.error(error);
                        }
                    });
                }
            },
            Command::Play { connect } => {
                tokio::spawn(self.play(connect));
            },
            Command::Kill => self.kill.notify_waiters(),
            Command::LoadMods => {
                let lock = Lock::load(&self.dirs.instance(&self.mc_version()));
                self.emit(Event::Mods(lock));
            },
            Command::RefreshMods => {
                tokio::spawn(self.sync_mods(true));
            },
            Command::AddMod(project) => {
                self.save_config(|config| {
                    if !config.extra_mods.contains(&project) {
                        config.extra_mods.push(project);
                    }
                });
                tokio::spawn(self.sync_mods(false));
            },
            Command::RemoveMod(project) => {
                self.save_config(|config| config.extra_mods.retain(|extra| *extra != project));
                tokio::spawn(self.sync_mods(false));
            },
            Command::Search { query, offset } => {
                tokio::spawn(async move {
                    match mods::search(&self.client, &query, &self.mc_version(), offset).await {
                        Ok(result) => self.emit(Event::SearchResults { query, offset, result }),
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

    /// Installs, removes or updates mods outside of a launch.
    async fn sync_mods(self: Arc<Self>, refresh: bool) {
        if !self.try_begin() {
            self.error("Feche o jogo antes de mexer nos mods.");
            return;
        }
        self.refresh_pack().await;
        let pack = self.pack();
        let mc_version = self.mc_version();
        let instance = self.dirs.instance(&mc_version);
        let extras = self.config().extra_mods;
        match mods::sync(&self.client, &instance, &pack, &extras, &mc_version, refresh, &self.progress()).await {
            Ok(lock) => self.emit(Event::Mods(Some(lock))),
            Err(error) => self.error(error),
        }
        self.set_state(RunState::Idle);
    }

    async fn play(self: Arc<Self>, connect: bool) {
        if !self.try_begin() {
            return;
        }

        self.refresh_pack().await;
        let pack = self.pack();
        let config = self.config();
        let account = self.accounts.lock().unwrap().selected().cloned();
        let launched = async {
            self.emit(Event::Progress { label: "Conferindo a conta".into(), done: 0, total: 0 });
            let account = account.as_ref().ok_or(AccountError::NotLoggedIn)?;
            let session = account::session(&self.client, account).await?;
            let launched =
                prepare_and_launch(&self.client, &self.dirs, &pack, &config, &session, connect, &self.progress()).await?;
            Ok::<_, LaunchError>((launched, session.secret().to_string()))
        }
        .await;

        let (mut launched, token) = match launched {
            Ok(launched) => launched,
            Err(error) => {
                if let (LaunchError::Account(AccountError::SessionExpired), Some(account)) = (&error, &account) {
                    self.expired.lock().unwrap().insert(account.uuid);
                    self.emit_accounts();
                }
                self.error(error);
                self.set_state(RunState::Idle);
                return;
            },
        };

        self.emit(Event::Mods(Some(launched.lock)));
        let mc_version = launched.mc_version;
        self.save_config(|config| config.last_version = Some(mc_version));
        self.set_state(RunState::Running);

        let token: Arc<str> = token.into();
        if let Some(stdout) = launched.child.stdout.take() {
            tokio::spawn(forward_output(Arc::clone(&self), stdout, Arc::clone(&token)));
        }
        if let Some(stderr) = launched.child.stderr.take() {
            tokio::spawn(forward_output(Arc::clone(&self), stderr, token));
        }

        let status = tokio::select! {
            status = launched.child.wait() => status,
            _ = self.kill.notified() => {
                let _ = launched.child.kill().await;
                launched.child.wait().await
            },
        };
        match status {
            Ok(status) if status.success() => self.emit(Event::Log("[launcher] O jogo fechou.".into())),
            Ok(status) => self.emit(Event::Log(format!("[launcher] O jogo fechou com erro ({status})."))),
            Err(error) => self.emit(Event::Log(format!("[launcher] Perdi o contato com o jogo: {error}"))),
        }
        self.set_state(RunState::Idle);
    }
}

/// Sends the game's output to the interface, one line per event.
async fn forward_output(shared: Arc<Shared>, output: impl AsyncRead + Unpin, token: Arc<str>) {
    let mut reader = BufReader::new(output);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let text = String::from_utf8_lossy(&line);
                shared.emit(Event::Log(launch::redact(text.trim_end(), &token)));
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
        assert!(matches!(next(), Event::State(RunState::Idle)));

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
        for _ in 0..3 {
            next(&backend);
        }
        (backend, next)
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
}
