//! The window's state for tests, drawn with no window and no GPU.

use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use launcher::{
    accounts::{Account, Accounts},
    games::{GameId, GameInfo},
    instances::{Instance, Listed},
};
use uuid::Uuid;

use super::*;

/// An `App` on a fresh data folder, with the real backend. Nothing that
/// leaves the machine is asked for (no list of versions, no update
/// check), and no account is ever logged in, removed or played with, so the
/// credential store is never touched.
pub struct TestApp {
    pub app: App,
    /// Deleted when the test ends.
    _folder: tempfile::TempDir,
}

impl TestApp {
    pub fn new(ctx: &egui::Context) -> TestApp {
        TestApp::with(ctx, &[])
    }

    /// With `accounts` on disk from an earlier run, the first one selected.
    pub fn with(ctx: &egui::Context, accounts: &[Account]) -> TestApp {
        let folder = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(folder.path().join("launcher"));
        std::fs::create_dir_all(&dirs.root).unwrap();
        if let Some(first) = accounts.first() {
            Accounts { selected: Some(first.uuid), accounts: accounts.to_vec() }.save(&dirs).unwrap();
        }
        // Most screens are about an instance: this one is there from the start.
        instance("sobrevivencia", "Sobrevivência", "1.21.11").save(&dirs).unwrap();
        keep_versions(&dirs, &["26.4.1", "26.4", "1.21.11"]);
        let backend = Backend::start(dirs.clone(), || {});
        let mut app = App::with_backend(ctx, backend, dirs, None);
        // `SCREEN_LAUNCHER_TAB` must not decide where a test starts.
        app.tab = Tab::Play;
        // Test builds have no application id; the screens are those of a build that has.
        app.microsoft_login = true;
        app.mods_view = mods::View::Installed;
        app.instances_view = instances::View::List;
        // Everything the backend says by itself is taken here, so it can't
        // undo what a test sets.
        app.backend.send(Command::LoadMods);
        app.wait_for(|event| matches!(event, Event::Mods(_)));
        TestApp { app, _folder: folder }
    }
}

/// Leaves in `dirs` what a launcher that already asked for the versions has:
/// these releases, newest first.
fn keep_versions(dirs: &Dirs, releases: &[&str]) {
    let listed = releases.iter().copied().chain([launcher::versions::FLOOR]).enumerate();
    let (manifest, fabric): (Vec<String>, Vec<String>) = listed
        .map(|(index, id)| {
            let day = format!("2026-06-{:02}T12:00:00+00:00", 28 - index);
            let sha1 = "0".repeat(40);
            let version = format!(r#"{{"id":"{id}","type":"release","url":"http://127.0.0.1:9/{id}.json","time":"{day}","releaseTime":"{day}","sha1":"{sha1}","complianceLevel":1}}"#);
            (version, format!(r#"{{"version":"{id}","stable":true}}"#))
        })
        .unzip();
    std::fs::create_dir_all(dirs.meta()).unwrap();
    let manifest = format!(r#"{{"latest":{{"release":"{0}","snapshot":"{0}"}},"versions":[{1}]}}"#, releases[0], manifest.join(","));
    std::fs::write(dirs.meta().join("version_manifest_v2.json"), manifest).unwrap();
    std::fs::write(dirs.meta().join("fabric-game.json"), format!("[{}]", fabric.join(","))).unwrap();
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
    pub fn saved_accounts(&self) -> Accounts {
        assert!(self.dirs.accounts_file().is_file(), "accounts.json was written");
        Accounts::load(&self.dirs)
    }
}

/// The whole window, as eframe draws it each frame.
pub fn window(app: &mut App, ui: &mut egui::Ui) {
    app.tick(ui.ctx());
    app.draw(ui);
}

/// A harness that draws `draw` at the window's starting size. `setup`
/// changes the app (its model, its screen) before the first frame.
pub fn harness(draw: impl FnMut(&mut App, &mut egui::Ui) + 'static, setup: impl FnOnce(&mut App)) -> Harness<'static, Option<TestApp>> {
    harness_with(&[], draw, setup)
}

/// [`harness`], with `accounts` known to the backend too.
pub fn harness_with(
    accounts: &[Account],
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
    let mut test = TestApp::with(&harness.ctx, accounts);
    setup(&mut test.app);
    *harness.state_mut() = Some(test);
    harness
}

pub fn app<'h>(harness: &'h mut Harness<'_, Option<TestApp>>) -> &'h mut App {
    &mut harness.state_mut().as_mut().expect("the app is set up").app
}

/// An account told apart by its name.
pub fn player(name: &str) -> Account {
    let uuid = name.bytes().fold(0, |sum: u128, byte| sum.wrapping_mul(257).wrapping_add(byte.into()));
    Account { uuid: Uuid::from_u128(uuid), name: name.into() }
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
    app.model.current_mut().expect("an instance is selected and listed")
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
