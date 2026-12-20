//! What the window knows, built only from the backend's events.

use std::collections::{HashSet, VecDeque};

use launcher::{
    backend::{Event, RunState},
    accounts::{Account, Accounts},
    config::Config,
    mods::Lock,
    ping::PingResult,
    update::Outcome,
};
use schema::modrinth::ModrinthHit;
use uuid::Uuid;

/// Game output kept for the Logs screen; older lines fall off the top.
pub const MAX_LOG_LINES: usize = 4000;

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

#[derive(Default)]
pub struct Search {
    /// The query whose results are on screen or on their way.
    pub submitted: Option<String>,
    pub waiting: bool,
    pub hits: Vec<ModrinthHit>,
    pub total: usize,
}

pub struct Model {
    pub config: Config,
    pub accounts: Accounts,
    /// Accounts whose Microsoft session ended; they have to log in again.
    pub expired: HashSet<Uuid>,
    pub state: RunState,
    pub progress: Option<Progress>,
    pub server: ServerStatus,
    pub lock: Option<Lock>,
    pub logs: VecDeque<String>,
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
            accounts: Accounts::default(),
            expired: HashSet::new(),
            state: RunState::Idle,
            progress: None,
            server: ServerStatus::Checking,
            lock: None,
            logs: VecDeque::new(),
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
                self.expired = expired.into_iter().collect();
            },
            Event::LoginUrl(url) => self.login_url = url,
            Event::Progress { label, done, total } => self.progress = Some(Progress { label, done, total }),
            Event::State(state) => {
                self.state = state;
                if state == RunState::Preparing {
                    self.error = None;
                } else {
                    self.progress = None;
                }
            },
            Event::Log(line) => self.log(line),
            Event::Error(message) => {
                self.log(format!("[launcher/ERROR] {message}"));
                self.error = Some(message);
                self.search.waiting = false;
            },
            Event::Server(Some(ping)) => self.server = ServerStatus::Online(ping),
            Event::Server(None) => self.server = ServerStatus::Offline,
            Event::Mods(lock) => self.lock = lock,
            // The window keeps the pack itself; nothing here depends on it.
            Event::Pack(_) => {},
            Event::Update(outcome) => self.update = Some(outcome),
            Event::SearchResults { query, offset, result } => {
                if self.search.submitted.as_deref() != Some(&query) {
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

    pub fn selected_account(&self) -> Option<&Account> {
        self.accounts.selected()
    }

    pub fn needs_login(&self, uuid: Uuid) -> bool {
        self.expired.contains(&uuid)
    }

    fn log(&mut self, line: String) {
        if self.logs.len() == MAX_LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(line);
    }

    /// Starts a new search; results of any earlier query are no longer wanted.
    pub fn begin_search(&mut self, query: &str) {
        self.search = Search { submitted: Some(query.to_string()), waiting: true, hits: Vec::new(), total: 0 };
    }

    /// Asks for the page after the hits already on screen.
    pub fn next_page(&mut self) -> Option<(String, usize)> {
        let query = self.search.submitted.clone()?;
        self.search.waiting = true;
        Some((query, self.search.hits.len()))
    }
}

#[cfg(test)]
mod tests {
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
            query: query.into(),
            offset,
            result: ModrinthSearchResult { hits: ids.iter().map(|id| hit(id)).collect(), offset, limit: 20, total_hits: total },
        }
    }

    fn ids(model: &Model) -> Vec<&str> {
        model.search.hits.iter().map(|hit| &*hit.project_id).collect()
    }

    #[test]
    fn log_keeps_only_the_newest_lines() {
        let mut model = Model::default();
        for number in 0..MAX_LOG_LINES + 10 {
            model.apply(Event::Log(format!("linha {number}")));
        }
        assert_eq!(model.logs.len(), MAX_LOG_LINES);
        assert_eq!(model.logs.front().map(String::as_str), Some("linha 10"));
        assert_eq!(model.logs.back().map(String::as_str), Some(&*format!("linha {}", MAX_LOG_LINES + 9)));
    }

    #[test]
    fn results_of_an_older_search_are_dropped() {
        let mut model = Model::default();
        model.begin_search("sod");
        model.begin_search("sodium");
        model.apply(results("sod", 0, &["errado"], 1));
        assert!(model.search.waiting);
        assert!(model.search.hits.is_empty());

        model.apply(results("sodium", 0, &["sodium"], 1));
        assert!(!model.search.waiting);
        assert_eq!(ids(&model), ["sodium"]);
        assert_eq!(model.search.total, 1);
    }

    #[test]
    fn a_new_search_clears_the_old_hits_and_a_next_page_adds_to_them() {
        let mut model = Model::default();
        model.begin_search("mapa");
        model.apply(results("mapa", 0, &["a", "b"], 3));
        model.apply(results("mapa", 2, &["c"], 3));
        assert_eq!(ids(&model), ["a", "b", "c"]);

        model.begin_search("luz");
        assert!(model.search.hits.is_empty());
        assert!(model.search.waiting);
    }

    #[test]
    fn progress_goes_away_when_the_work_ends() {
        let mut model = Model::default();
        model.apply(Event::State(RunState::Preparing));
        model.apply(Event::Progress { label: "Baixando o jogo".into(), done: 3, total: 84 });
        assert_eq!(model.progress, Some(Progress { label: "Baixando o jogo".into(), done: 3, total: 84 }));

        model.apply(Event::State(RunState::Running));
        assert_eq!(model.state, RunState::Running);
        assert_eq!(model.progress, None);
    }

    #[test]
    fn an_error_stays_until_the_next_attempt() {
        let mut model = Model::default();
        model.begin_search("mapa");
        model.apply(Event::Error("sem internet".into()));
        assert_eq!(model.error.as_deref(), Some("sem internet"));
        assert!(!model.search.waiting, "a search that failed is not still loading");

        model.apply(Event::State(RunState::Idle));
        assert_eq!(model.error.as_deref(), Some("sem internet"));

        model.apply(Event::State(RunState::Preparing));
        assert_eq!(model.error, None);
    }

    #[test]
    fn an_error_is_also_kept_in_the_logs() {
        let mut model = Model::default();
        model.apply(Event::Log("linha do jogo".into()));
        model.apply(Event::Error("não consegui baixar o Java".into()));
        assert_eq!(model.logs.back().map(String::as_str), Some("[launcher/ERROR] não consegui baixar o Java"));
        assert_eq!(model.logs.len(), 2);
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
    fn an_installed_update_is_remembered() {
        use launcher::update::Outcome;
        let mut model = Model::default();
        assert_eq!(model.update, None);

        model.apply(Event::Update(Outcome::Installed { version: "0.2.0".into() }));
        assert_eq!(model.update, Some(Outcome::Installed { version: "0.2.0".into() }));

        // Other news from the backend doesn't make the notice go away.
        model.apply(Event::State(RunState::Preparing));
        model.apply(Event::State(RunState::Idle));
        assert!(model.update.is_some());
    }

    #[test]
    fn server_answer_becomes_online_or_offline() {
        let mut model = Model::default();
        assert!(matches!(model.server, ServerStatus::Checking));
        model.apply(Event::Server(None));
        assert!(matches!(model.server, ServerStatus::Offline));
        let ping = PingResult { online: 195, max: 2026, latency_ms: 4, motd: String::new(), version: String::new() };
        model.apply(Event::Server(Some(ping)));
        assert!(matches!(model.server, ServerStatus::Online(PingResult { online: 195, .. })));
    }
}
