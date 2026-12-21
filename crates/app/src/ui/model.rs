//! What the window knows, built only from the backend's events.

use std::{
    collections::{HashSet, VecDeque},
    time::Duration,
};

use launcher::{
    accounts::{Account, Accounts},
    backend::Event,
    config::Config,
    games::{GameId, GameInfo},
    instances::{Instance, Listed, World},
    mods::{Extras, Kind, Lock},
    ping::PingResult,
    update::Outcome,
    versions::Offered,
};
use schema::modrinth::ModrinthHit;
use uuid::Uuid;

/// Lines kept per log (each game's and the launcher's); older lines fall off the top.
pub const MAX_LOG_LINES: usize = 4000;

/// What one game printed. It outlives the game: a closed game's log stays
/// until the same account opens another one.
pub struct GameLog {
    pub id: GameId,
    pub account: Uuid,
    /// "<account name> · <instance name and Minecraft version>".
    pub title: String,
    pub open: bool,
    pub lines: VecDeque<String>,
}

/// Which log the Logs screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogView {
    Launcher,
    Game(GameId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub label: String,
    pub done: u64,
    pub total: u64,
}

#[derive(Clone, Debug)]
pub enum ServerStatus {
    Checking,
    Online(PingResult),
    Offline,
}

/// The worlds and screenshots of one instance, as the backend last listed them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worlds {
    pub instance: String,
    pub worlds: Vec<World>,
    pub screenshots: usize,
}

#[derive(Default)]
pub struct Search {
    /// What is being searched for: mods, resource packs or shaders.
    pub kind: Kind,
    /// The query whose results are on screen or on their way.
    pub submitted: Option<String>,
    pub waiting: bool,
    pub hits: Vec<ModrinthHit>,
    pub total: usize,
}

pub struct Model {
    pub config: Config,
    /// Every instance, as it is on disk.
    pub instances: Vec<Listed>,
    /// The instance everything works on: what Jogar opens and what the
    /// content screens show. The name of its folder.
    pub selected: Option<String>,
    /// The Minecraft versions an instance can be made for.
    pub versions: Vec<Offered>,
    pub worlds: Option<Worlds>,
    pub accounts: Accounts,
    /// Accounts whose Microsoft session ended; they have to log in again.
    pub expired: HashSet<Uuid>,
    /// The launcher is preparing a game or the mods.
    pub preparing: bool,
    pub games: Vec<GameInfo>,
    pub progress: Option<Progress>,
    pub server: ServerStatus,
    pub lock: Option<Lock>,
    /// What the launcher itself logged, errors included.
    pub launcher_log: VecDeque<String>,
    pub game_logs: Vec<GameLog>,
    pub error: Option<String>,
    /// Set while the Microsoft page is open and the launcher waits for it.
    pub login_url: Option<String>,
    pub search: Search,
    /// A newer launcher: in place and waiting for a restart, or to download.
    pub update: Option<Outcome>,
}

impl Default for Model {
    fn default() -> Self {
        Model {
            config: Config::default(),
            instances: Vec::new(),
            selected: None,
            versions: Vec::new(),
            worlds: None,
            accounts: Accounts::default(),
            expired: HashSet::new(),
            preparing: false,
            games: Vec::new(),
            progress: None,
            server: ServerStatus::Checking,
            lock: None,
            launcher_log: VecDeque::new(),
            game_logs: Vec::new(),
            error: None,
            login_url: None,
            search: Search::default(),
            update: None,
        }
    }
}

impl Model {
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Config(config) => self.config = config,
            Event::Accounts { list, expired } => {
                self.accounts = list;
                let expired: HashSet<Uuid> = expired.into_iter().collect();
                // A session that no longer needs a login: the "expirou" message is old news.
                if !self.expired.is_subset(&expired) {
                    self.error = None;
                }
                self.expired = expired;
            },
            Event::LoginUrl(url) => self.login_url = url,
            // The window keeps the heads itself, as pictures.
            Event::Head { .. } => {},
            // And the icons, the same way.
            Event::Icon { .. } | Event::Servers { .. } | Event::ServerPing { .. } => {},
            Event::Progress { label, done, total } => self.progress = Some(Progress { label, done, total }),
            Event::Busy(busy) => {
                self.preparing = busy;
                if busy {
                    self.error = None;
                } else {
                    self.progress = None;
                }
            },
            Event::Games(list) => self.set_games(list),
            Event::Log { game: None, line } => push_line(&mut self.launcher_log, line),
            Event::Log { game: Some(id), line } => {
                // A line of a game this window does not know is dropped.
                if let Some(log) = self.game_logs.iter_mut().find(|log| log.id == id) {
                    push_line(&mut log.lines, line);
                }
            },
            Event::Error(message) => {
                push_line(&mut self.launcher_log, format!("[launcher/ERROR] {message}"));
                self.error = Some(message);
                self.search.waiting = false;
            },
            Event::Server(Some(ping)) => self.server = ServerStatus::Online(ping),
            Event::Server(None) => self.server = ServerStatus::Offline,
            Event::Mods(lock) => self.lock = lock,
            // The window keeps the pack itself; nothing here depends on it.
            Event::Pack(_) => {},
            Event::Instances { list, selected } => {
                self.instances = list;
                self.selected = selected;
            },
            Event::Versions(versions) => self.versions = versions,
            Event::Worlds { instance, worlds, screenshots } => self.worlds = Some(Worlds { instance, worlds, screenshots }),
            Event::Update(outcome) => self.update = Some(outcome),
            Event::SearchResults { kind, query, offset, result } => {
                if self.search.kind != kind || self.search.submitted.as_deref() != Some(&query) {
                    return;
                }
                self.search.waiting = false;
                if offset == 0 {
                    self.search.hits.clear();
                }
                self.search.hits.extend(result.hits.iter().cloned());
                self.search.total = result.total_hits;
            },
        }
    }

    /// The lines of `view`; a game this window no longer keeps shows the launcher's.
    pub fn log(&self, view: LogView) -> &VecDeque<String> {
        match view {
            LogView::Game(id) => self.game_logs.iter().find(|log| log.id == id).map_or(&self.launcher_log, |log| &log.lines),
            LogView::Launcher => &self.launcher_log,
        }
    }

    pub fn log_mut(&mut self, view: LogView) -> &mut VecDeque<String> {
        match view {
            LogView::Game(id) => match self.game_logs.iter().position(|log| log.id == id) {
                Some(index) => &mut self.game_logs[index].lines,
                None => &mut self.launcher_log,
            },
            LogView::Launcher => &mut self.launcher_log,
        }
    }

    /// What the Logs selector offers: the launcher, then every game kept.
    pub fn log_views(&self) -> Vec<(LogView, String)> {
        let games = self.game_logs.iter().map(|log| {
            let label = if log.open { log.title.clone() } else { format!("{} · fechado", log.title) };
            (LogView::Game(log.id), label)
        });
        std::iter::once((LogView::Launcher, "Launcher".to_string())).chain(games).collect()
    }

    /// The selected instance. `None` for the moment a new install takes to
    /// get its first one.
    pub fn current(&self) -> Option<&Instance> {
        let selected = self.selected.as_ref()?;
        self.instances.iter().map(|listed| &listed.instance).find(|instance| &instance.id == selected)
    }

    /// The selected instance as the window holds it, for what is changed
    /// here before the backend is told (a slider being dragged).
    pub fn current_mut(&mut self) -> Option<&mut Instance> {
        let selected = self.selected.as_ref()?;
        self.instances.iter_mut().map(|listed| &mut listed.instance).find(|instance| &instance.id == selected)
    }

    /// What the player put in the selected instance.
    pub fn extras(&self) -> Extras<'_> {
        self.current().map(Instance::extras).unwrap_or_default()
    }

    pub fn selected_account(&self) -> Option<&Account> {
        self.accounts.selected()
    }

    pub fn needs_login(&self, uuid: Uuid) -> bool {
        self.expired.contains(&uuid)
    }

    /// Nothing being prepared and no game open.
    pub fn idle(&self) -> bool {
        !self.preparing && self.games.is_empty()
    }

    pub fn game_of(&self, account: Uuid) -> Option<&GameInfo> {
        self.games.iter().find(|game| game.account.uuid == account)
    }

    /// A game that is new gets a fresh log, replacing the closed one of the
    /// same account; a game that left the list keeps its log, as closed.
    /// Whether a log is open depends only on this list (ids are never
    /// reused), so one list arriving out of turn is undone by the next.
    fn set_games(&mut self, list: Vec<GameInfo>) {
        for game in &list {
            if self.game_logs.iter().any(|log| log.id == game.id) {
                continue;
            }
            self.game_logs.retain(|log| log.open || log.account != game.account.uuid);
            self.game_logs.push(GameLog {
                id: game.id,
                account: game.account.uuid,
                title: format!("{} · {}", game.account.name, instance_label(&game.instance_name, &game.mc_version)),
                open: true,
                lines: VecDeque::new(),
            });
        }
        for log in &mut self.game_logs {
            log.open = list.iter().any(|game| game.id == log.id);
        }
        self.games = list;
    }

    /// Starts a new search; results of any earlier query are no longer wanted.
    pub fn begin_search(&mut self, kind: Kind, query: &str) {
        self.search = Search { kind, submitted: Some(query.to_string()), waiting: true, hits: Vec::new(), total: 0 };
    }

    /// Asks for the page after the hits already on screen.
    pub fn next_page(&mut self) -> Option<(String, usize)> {
        let query = self.search.submitted.clone()?;
        self.search.waiting = true;
        Some((query, self.search.hits.len()))
    }
}

/// An instance in one line: its name and its Minecraft version, which is
/// not said twice when the name already has it.
pub fn instance_label(name: &str, minecraft: &str) -> String {
    if name.contains(minecraft) { name.to_string() } else { format!("{name} · {minecraft}") }
}

/// How long ago something happened, the way a person would say it.
pub fn ago(elapsed: Duration) -> String {
    let minutes = elapsed.as_secs() / 60;
    match minutes {
        0 => "agora".to_string(),
        1..60 => format!("há {minutes} min"),
        60..2880 => format!("há {} h", minutes / 60),
        _ => format!("há {} d", minutes / 1440),
    }
}

fn push_line(lines: &mut VecDeque<String>, line: String) {
    if lines.len() == MAX_LOG_LINES {
        lines.pop_front();
    }
    lines.push_back(line);
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use launcher::{accounts::AccountKind, backend::Event};
    use schema::modrinth::{ModrinthProjectType, ModrinthSearchResult};

    use super::*;

    fn hit(id: &str) -> ModrinthHit {
        ModrinthHit {
            title: Some(id.into()),
            description: None,
            client_side: None,
            server_side: None,
            project_type: ModrinthProjectType::Mod,
            downloads: 0,
            icon_url: None,
            project_id: id.into(),
            author: "alguém".into(),
            display_categories: None,
        }
    }

    fn results(query: &str, offset: usize, ids: &[&str], total: usize) -> Event {
        Event::SearchResults {
            kind: Kind::Mod,
            query: query.into(),
            offset,
            result: ModrinthSearchResult { hits: ids.iter().map(|id| hit(id)).collect(), offset, limit: 20, total_hits: total },
        }
    }

    fn ids(model: &Model) -> Vec<&str> {
        model.search.hits.iter().map(|hit| &*hit.project_id).collect()
    }

    fn account(n: u128, name: &str) -> Account {
        Account { uuid: Uuid::from_u128(n), name: name.into(), kind: AccountKind::Offline }
    }

    fn miguel() -> Account {
        account(1, "Miguel")
    }

    fn alt() -> Account {
        account(2, "Alt_01")
    }

    fn game(id: GameId, account: Account) -> GameInfo {
        GameInfo {
            id,
            account,
            instance: "1.21.11".into(),
            instance_name: "Minecraft 1.21.11".into(),
            mc_version: "1.21.11".into(),
            started: Instant::now(),
        }
    }

    fn log(game: Option<GameId>, line: &str) -> Event {
        Event::Log { game, line: line.into() }
    }

    fn lines(lines: &VecDeque<String>) -> Vec<&str> {
        lines.iter().map(String::as_str).collect()
    }

    fn log_ids(model: &Model) -> Vec<GameId> {
        model.game_logs.iter().map(|log| log.id).collect()
    }

    #[test]
    fn each_game_keeps_its_own_log() {
        let mut model = Model::default();
        model.apply(Event::Games(vec![game(1, miguel()), game(2, alt())]));
        model.apply(log(Some(1), "a"));
        model.apply(log(Some(2), "b"));
        model.apply(log(None, "c"));

        assert_eq!(lines(&model.game_logs[0].lines), ["a"]);
        assert_eq!(lines(&model.game_logs[1].lines), ["b"]);
        assert_eq!(lines(&model.launcher_log), ["c"]);
        assert_eq!(model.game_logs[0].title, "Miguel · Minecraft 1.21.11");
        assert_eq!(model.game_logs[1].account, alt().uuid);
        assert!(model.game_logs.iter().all(|log| log.open));
    }

    #[test]
    fn the_log_screen_lists_the_launcher_and_every_game() {
        let mut model = Model::default();
        model.apply(Event::Games(vec![game(1, miguel())]));
        model.apply(Event::Games(vec![]));
        model.apply(Event::Games(vec![game(2, alt())]));
        model.apply(log(Some(2), "b"));
        model.apply(log(None, "c"));

        assert_eq!(
            model.log_views(),
            [
                (LogView::Launcher, "Launcher".to_string()),
                (LogView::Game(1), "Miguel · Minecraft 1.21.11 · fechado".to_string()),
                (LogView::Game(2), "Alt_01 · Minecraft 1.21.11".to_string()),
            ]
        );
        assert_eq!(lines(model.log(LogView::Game(2))), ["b"]);
        assert_eq!(lines(model.log(LogView::Game(99))), ["c"]);
        model.log_mut(LogView::Game(2)).clear();
        assert!(model.log(LogView::Game(2)).is_empty());
        assert_eq!(lines(&model.launcher_log), ["c"]);
        model.log_mut(LogView::Game(99)).clear();
        assert!(model.launcher_log.is_empty());
    }

    #[test]
    fn a_closed_game_keeps_its_log_until_the_account_opens_again() {
        let mut model = Model::default();
        model.apply(Event::Games(vec![game(1, miguel())]));
        model.apply(log(Some(1), "a"));
        model.apply(Event::Games(vec![]));
        assert_eq!(model.game_logs.len(), 1);
        assert!(!model.game_logs[0].open);
        assert_eq!(lines(&model.game_logs[0].lines), ["a"]);

        model.apply(Event::Games(vec![game(2, alt())]));
        assert_eq!(log_ids(&model), [1, 2]);
        assert!(!model.game_logs[0].open);

        model.apply(Event::Games(vec![game(2, alt()), game(3, miguel())]));
        assert_eq!(log_ids(&model), [2, 3]);
        assert!(model.game_logs.iter().all(|log| log.open));
    }

    #[test]
    fn a_game_back_in_the_list_is_open_again() {
        let mut model = Model::default();
        model.apply(Event::Games(vec![game(1, miguel())]));
        model.apply(Event::Games(vec![]));
        model.apply(Event::Games(vec![game(1, miguel())]));
        assert_eq!(log_ids(&model), [1]);
        assert!(model.game_logs[0].open);
    }

    #[test]
    fn a_game_that_closes_at_once_leaves_the_account_free() {
        let mut model = Model::default();
        model.apply(Event::Games(vec![game(1, miguel())]));
        assert_eq!(model.game_of(miguel().uuid).map(|game| game.id), Some(1));
        assert!(!model.idle());

        model.apply(Event::Games(vec![]));
        assert_eq!(model.game_of(miguel().uuid), None);
        assert!(model.idle());
        assert_eq!(model.game_logs.len(), 1);
    }

    #[test]
    fn a_line_for_an_unknown_game_is_dropped() {
        let mut model = Model::default();
        model.apply(log(Some(7), "x"));
        assert!(model.game_logs.is_empty());
        assert!(model.launcher_log.is_empty());
    }

    #[test]
    fn game_logs_keep_only_the_newest_lines() {
        let mut model = Model::default();
        model.apply(Event::Games(vec![game(1, miguel())]));
        for number in 0..MAX_LOG_LINES + 10 {
            model.apply(log(Some(1), &format!("linha {number}")));
        }
        let kept = &model.game_logs[0].lines;
        assert_eq!(kept.len(), MAX_LOG_LINES);
        assert_eq!(kept.front().map(String::as_str), Some("linha 10"));
        assert_eq!(kept.back().map(String::as_str), Some(&*format!("linha {}", MAX_LOG_LINES + 9)));
    }

    #[test]
    fn busy_clears_the_error_and_idle_clears_the_progress() {
        let mut model = Model::default();
        model.apply(Event::Error("sem internet".into()));
        model.apply(Event::Busy(true));
        assert!(model.preparing);
        assert_eq!(model.error, None);
        assert!(!model.idle());

        model.apply(Event::Progress { label: "Baixando o jogo".into(), done: 3, total: 84 });
        assert_eq!(model.progress, Some(Progress { label: "Baixando o jogo".into(), done: 3, total: 84 }));

        model.apply(Event::Busy(false));
        assert!(!model.preparing);
        assert_eq!(model.progress, None);
        assert!(model.idle());
    }

    #[test]
    fn ago_reads_like_a_person() {
        let minutes = |n: u64| Duration::from_secs(n * 60);
        assert_eq!(ago(Duration::from_secs(5)), "agora");
        assert_eq!(ago(Duration::from_secs(59)), "agora");
        assert_eq!(ago(Duration::from_secs(60)), "há 1 min");
        assert_eq!(ago(minutes(59)), "há 59 min");
        assert_eq!(ago(minutes(60)), "há 1 h");
        assert_eq!(ago(minutes(150)), "há 2 h");
    }

    #[test]
    fn results_of_an_older_search_are_dropped() {
        let mut model = Model::default();
        model.begin_search(Kind::Mod, "sod");
        model.begin_search(Kind::Mod, "sodium");
        model.apply(results("sod", 0, &["errado"], 1));
        assert!(model.search.waiting);
        assert!(model.search.hits.is_empty());

        model.apply(results("sodium", 0, &["sodium"], 1));
        assert!(!model.search.waiting);
        assert_eq!(ids(&model), ["sodium"]);
        assert_eq!(model.search.total, 1);
    }

    #[test]
    fn results_of_another_kind_are_dropped() {
        let mut model = Model::default();
        model.begin_search(Kind::Shader, "bsl");
        model.apply(results("bsl", 0, &["um mod"], 1));
        assert!(model.search.waiting);
        assert!(model.search.hits.is_empty());
    }

    #[test]
    fn a_new_search_clears_the_old_hits_and_a_next_page_adds_to_them() {
        let mut model = Model::default();
        model.begin_search(Kind::Mod, "mapa");
        model.apply(results("mapa", 0, &["a", "b"], 3));
        model.apply(results("mapa", 2, &["c"], 3));
        assert_eq!(ids(&model), ["a", "b", "c"]);

        model.begin_search(Kind::Mod, "luz");
        assert!(model.search.hits.is_empty());
        assert!(model.search.waiting);
    }

    #[test]
    fn an_error_stays_until_the_next_attempt() {
        let mut model = Model::default();
        model.begin_search(Kind::Mod, "mapa");
        model.apply(Event::Error("sem internet".into()));
        assert_eq!(model.error.as_deref(), Some("sem internet"));
        assert!(!model.search.waiting, "a search that failed is not still loading");

        model.apply(Event::Busy(false));
        assert_eq!(model.error.as_deref(), Some("sem internet"));

        model.apply(Event::Busy(true));
        assert_eq!(model.error, None);
    }

    #[test]
    fn an_error_is_also_kept_in_the_launcher_log() {
        let mut model = Model::default();
        model.apply(Event::Games(vec![game(1, miguel())]));
        model.apply(log(None, "linha do launcher"));
        model.apply(Event::Error("não consegui baixar o Java".into()));
        assert_eq!(lines(&model.launcher_log), ["linha do launcher", "[launcher/ERROR] não consegui baixar o Java"]);
        assert!(model.game_logs[0].lines.is_empty());
    }

    #[test]
    fn the_login_page_is_remembered_until_the_login_ends() {
        let mut model = Model::default();
        let url = "https://login.example/abc".to_string();
        model.apply(Event::LoginUrl(Some(url.clone())));
        assert_eq!(model.login_url, Some(url.clone()));

        model.apply(Event::Error("x".into()));
        assert_eq!(model.login_url, Some(url));

        model.apply(Event::LoginUrl(None));
        assert_eq!(model.login_url, None);
    }

    #[test]
    fn accounts_and_expired_sessions_come_from_the_backend() {
        let a = Account { uuid: uuid::Uuid::from_u128(1), name: "A".into(), kind: AccountKind::Microsoft };
        let b = Account { uuid: uuid::Uuid::from_u128(2), name: "B".into(), kind: AccountKind::Microsoft };
        let list = Accounts { selected: Some(a.uuid), accounts: vec![a.clone(), b.clone()] };

        let mut model = Model::default();
        assert_eq!(model.selected_account(), None);
        model.apply(Event::Accounts { list, expired: vec![b.uuid] });

        assert_eq!(model.selected_account(), Some(&a));
        assert!(model.needs_login(b.uuid));
        assert!(!model.needs_login(a.uuid));
    }

    #[test]
    fn logging_in_again_clears_the_expired_session_error() {
        let a = Account { uuid: uuid::Uuid::from_u128(1), name: "A".into(), kind: AccountKind::Microsoft };
        let b = Account { uuid: uuid::Uuid::from_u128(2), name: "B".into(), kind: AccountKind::Microsoft };
        let list = Accounts { selected: Some(a.uuid), accounts: vec![a.clone(), b.clone()] };
        let expired = "a sessão expirou; entre de novo com a conta Microsoft";

        let mut model = Model::default();
        model.apply(Event::Accounts { list: list.clone(), expired: vec![a.uuid, b.uuid] });
        model.apply(Event::Error(expired.into()));
        model.apply(Event::Accounts { list: list.clone(), expired: vec![a.uuid, b.uuid] });
        assert_eq!(model.error.as_deref(), Some(expired), "nothing changed: the message stays");

        model.apply(Event::Accounts { list: list.clone(), expired: vec![b.uuid] });
        assert_eq!(model.error, None, "A logged in again");

        model.apply(Event::Error("sem internet".into()));
        model.apply(Event::Accounts { list, expired: vec![a.uuid, b.uuid] });
        assert_eq!(model.error.as_deref(), Some("sem internet"), "a session that ends clears nothing");
    }

    #[test]
    fn an_installed_update_is_remembered() {
        use launcher::update::Outcome;
        let mut model = Model::default();
        assert_eq!(model.update, None);

        model.apply(Event::Update(Outcome::Installed { version: "0.2.0".into() }));
        assert_eq!(model.update, Some(Outcome::Installed { version: "0.2.0".into() }));

        // Other news from the backend doesn't make the notice go away.
        model.apply(Event::Busy(true));
        model.apply(Event::Busy(false));
        assert!(model.update.is_some());
    }

    #[test]
    fn server_answer_becomes_online_or_offline() {
        let mut model = Model::default();
        assert!(matches!(model.server, ServerStatus::Checking));
        model.apply(Event::Server(None));
        assert!(matches!(model.server, ServerStatus::Offline));
        let ping = PingResult { online: 195, max: 2026, latency_ms: 4, motd: String::new(), description: Default::default(), icon: None, version: String::new() };
        model.apply(Event::Server(Some(ping)));
        assert!(matches!(model.server, ServerStatus::Online(PingResult { online: 195, .. })));
    }

    fn listed(id: &str, name: &str, minecraft: &str) -> Listed {
        Listed { instance: Instance::new(id.into(), name.into(), minecraft.into()), mods: None, worlds: 0 }
    }

    #[test]
    fn the_current_instance_follows_the_selection() {
        let mut model = Model::default();
        assert!(model.current().is_none());
        assert!(Kind::ALL.iter().all(|kind| model.extras().of(*kind).is_empty()), "no instance, nothing added");

        let mut list = vec![listed("a", "A", "1.21.11"), listed("b", "B", "1.20.1")];
        list[1].instance.extra_mods = vec!["sodium".into()];
        model.apply(Event::Instances { list: list.clone(), selected: Some("b".into()) });
        assert_eq!(model.current().map(|instance| instance.id.as_str()), Some("b"));
        assert_eq!(model.extras().mods, ["sodium"]);

        model.apply(Event::Instances { list, selected: Some("a".into()) });
        assert_eq!(model.current().map(|instance| instance.minecraft.as_str()), Some("1.21.11"));
        assert!(model.extras().mods.is_empty());

        model.apply(Event::Instances { list: Vec::new(), selected: None });
        assert!(model.current().is_none());
    }

    #[test]
    fn an_instance_is_called_by_its_name_and_its_version_once() {
        assert_eq!(instance_label("Rede Screen", "1.21.11"), "Rede Screen · 1.21.11");
        assert_eq!(instance_label("Minecraft 26.4", "26.4"), "Minecraft 26.4");
    }

    #[test]
    fn versions_and_worlds_are_kept_as_they_come() {
        let mut model = Model::default();
        model.apply(Event::Versions(vec![Offered { minecraft: "26.4".into(), in_pack: true }]));
        assert_eq!(model.versions.len(), 1);

        let world = World { name: "Mundo".into(), modified: None };
        model.apply(Event::Worlds { instance: "a".into(), worlds: vec![world.clone()], screenshots: 3 });
        assert_eq!(model.worlds, Some(Worlds { instance: "a".into(), worlds: vec![world], screenshots: 3 }));
    }

    #[test]
    fn long_ago_is_said_in_days() {
        assert_eq!(ago(Duration::from_secs(47 * 3600)), "há 47 h");
        assert_eq!(ago(Duration::from_secs(48 * 3600)), "há 2 d");
        assert_eq!(ago(Duration::from_secs(30 * 24 * 3600)), "há 30 d");
    }
}
