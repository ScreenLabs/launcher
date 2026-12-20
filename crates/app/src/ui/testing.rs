//! The window's state for tests, drawn with no window and no GPU.

use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use launcher::{
    accounts::{Account, AccountKind, offline_uuid},
    games::{GameId, GameInfo},
    instances::{Instance, Listed},
};
use uuid::Uuid;

use super::*;

/// An `App` on a fresh data folder, with the real backend. Nothing that
/// leaves the machine is asked for (no ping, no published pack, no update
/// check), and only offline accounts ever reach the backend, so the
/// credential store is never touched.
pub struct TestApp {
    pub app: App,
    /// Deleted when the test ends.
    _folder: tempfile::TempDir,
}

impl TestApp {
    pub fn new(ctx: &egui::Context) -> TestApp {
        let folder = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(folder.path().join("launcher"));
        std::fs::create_dir_all(&dirs.root).unwrap();
        let pack = Pack::embedded();
        let backend = Backend::start(dirs.clone(), pack.clone(), None, || {});
        let mut app = App::with_backend(ctx, backend, dirs, pack, None);
        // `SCREEN_LAUNCHER_TAB` must not decide where a test starts.
        app.tab = Tab::Play;
        app.mods_view = mods::View::Installed;
        // A ping would reach the network: this one is always just done.
        app.last_ping = Instant::now() + Duration::from_secs(60 * 60 * 24 * 365);
        // Without a published pack this reaches no one: it only makes the
        // network's instance, as every start does. Everything the backend
        // says by itself is taken here, so it can't undo what a test sets.
        app.backend.send(Command::RefreshPack);
        app.wait_for(|event| matches!(event, Event::Mods(_)));
        TestApp { app, _folder: folder }
    }
}

impl App {
    /// Takes the backend's events until one matches `wanted`.
    pub fn wait_for(&mut self, wanted: impl Fn(&Event) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match self.backend.poll() {
                Some(event) => {
                    let found = wanted(&event);
                    self.on_event(event);
                    if found {
                        return;
                    }
                },
                None => {
                    assert!(Instant::now() < deadline, "the backend never sent the event");
                    std::thread::sleep(Duration::from_millis(5));
                },
            }
        }
    }

    /// The accounts as `accounts.json` holds them.
    pub fn saved_accounts(&self) -> launcher::accounts::Accounts {
        assert!(self.dirs.accounts_file().is_file(), "accounts.json was written");
        launcher::accounts::Accounts::load(&self.dirs)
    }
}

/// The whole window, as eframe draws it each frame.
pub fn window(app: &mut App, ui: &mut egui::Ui) {
    app.tick(ui.ctx());
    app.draw(ui);
}

/// A harness that draws `draw` at the window's starting size. `setup`
/// changes the app (its model, its screen) before the first frame.
pub fn harness(
    mut draw: impl FnMut(&mut App, &mut egui::Ui) + 'static,
    setup: impl FnOnce(&mut App),
) -> Harness<'static, Option<TestApp>> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1060.0, 690.0))
        .with_context_setup(theme::apply)
        .build_ui_state(
            move |ui, state: &mut Option<TestApp>| {
                if let Some(test) = state {
                    draw(&mut test.app, ui);
                }
            },
            None,
        );
    let mut test = TestApp::new(&harness.ctx);
    setup(&mut test.app);
    *harness.state_mut() = Some(test);
    harness
}

pub fn app<'h>(harness: &'h mut Harness<'_, Option<TestApp>>) -> &'h mut App {
    &mut harness.state_mut().as_mut().expect("the app is set up").app
}

pub fn offline(name: &str) -> Account {
    Account { uuid: offline_uuid(name), name: name.into(), kind: AccountKind::Offline }
}

/// Written straight into the model: it never reaches the backend.
pub fn microsoft(n: u128, name: &str) -> Account {
    Account { uuid: Uuid::from_u128(n), name: name.into(), kind: AccountKind::Microsoft }
}

pub fn game(id: GameId, account: &Account) -> GameInfo {
    GameInfo {
        id,
        account: account.clone(),
        instance: "1.21.11".into(),
        instance_name: "Minecraft 1.21.11".into(),
        mc_version: "1.21.11".into(),
        started: Instant::now(),
    }
}

/// Puts `accounts` in the model as if the backend had sent them, the first one selected.
pub fn with_accounts(app: &mut App, accounts: &[Account]) {
    app.model.accounts.accounts = accounts.to_vec();
    app.model.accounts.selected = accounts.first().map(|account| account.uuid);
}

/// Puts `list` in the model as if the backend had sent it, the first one
/// selected. Nothing of it is on disk: the backend does not know these.
pub fn with_instances(app: &mut App, list: &[Instance]) {
    app.model.instances = list.iter().map(|instance| Listed { instance: instance.clone(), mods: None, worlds: 0 }).collect();
    app.model.selected = list.first().map(|instance| instance.id.clone());
    app.model.lock = None;
}

pub fn instance(id: &str, name: &str, minecraft: &str) -> Instance {
    Instance::new(id.into(), name.into(), minecraft.into())
}

/// The selected instance as the model holds it, to change what a test needs in it.
pub fn current(app: &mut App) -> &mut Instance {
    let selected = app.model.selected.clone().expect("an instance is selected");
    let listed = app.model.instances.iter_mut().find(|listed| listed.instance.id == selected).expect("the selected instance is listed");
    &mut listed.instance
}

/// Draws frames until `done` holds, giving the backend time to answer in between.
pub fn step_until(harness: &mut Harness<'_, Option<TestApp>>, done: impl Fn(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done(app(harness)) {
        assert!(Instant::now() < deadline, "the window never got there");
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The empty nick field, told apart from the Java one by its hint (egui
/// stops announcing the hint once something is typed).
pub fn nick_field<'h>(harness: &'h Harness<'_, Option<TestApp>>) -> egui_kittest::Node<'h> {
    harness.get_by(|node| node.placeholder() == Some(super::accounts::NICK_HINT))
}

/// How many nodes carry exactly this label.
pub fn count(harness: &Harness<'_, Option<TestApp>>, label: &str) -> usize {
    harness.query_all_by_label(label).count()
}

/// The button with this label, which must be the only one.
pub fn button<'h>(harness: &'h Harness<'_, Option<TestApp>>, label: &'h str) -> egui_kittest::Node<'h> {
    harness.get_by_role_and_label(Role::Button, label)
}

pub fn is_enabled(node: &egui_kittest::Node<'_>) -> bool {
    !node.accesskit_node().is_disabled()
}

/// The text with this label, which must be the only one. Its node is the
/// text itself, so clicking it clicks where a player aims, not the middle
/// of whatever row or button it sits on.
pub fn text<'h>(harness: &'h Harness<'_, Option<TestApp>>, label: &'h str) -> egui_kittest::Node<'h> {
    harness.get_by_role_and_label(Role::Label, label)
}

/// Moves the pointer to `pos` and presses the main button there, without letting go.
pub fn press_at(harness: &Harness<'_, Option<TestApp>>, pos: egui::Pos2) {
    harness.hover_at(pos);
    harness.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
}

/// Lets go of the main button at `pos`.
pub fn release_at(harness: &Harness<'_, Option<TestApp>>, pos: egui::Pos2) {
    harness.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
}

/// A click at `pos`, the way a player's mouse does it.
pub fn click_at(harness: &Harness<'_, Option<TestApp>>, pos: egui::Pos2) {
    press_at(harness, pos);
    release_at(harness, pos);
}

/// The cursor the last frame asked for.
pub fn cursor(harness: &Harness<'_, Option<TestApp>>) -> egui::CursorIcon {
    harness.output().platform_output.cursor_icon
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_test_app_never_pings() {
        let ctx = egui::Context::default();
        let test = TestApp::new(&ctx);
        let far = Instant::now() + Duration::from_secs(60 * 60 * 24);
        assert!(test.app.last_ping > far, "a ping would reach the network");
        assert_eq!(test.app.last_ping.elapsed(), Duration::ZERO);
    }
}
