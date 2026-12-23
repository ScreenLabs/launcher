//! The first screen: the game to go on with, the places the player was in
//! last, and every instance one click away.

use std::time::Duration;

use eframe::egui::{self, Align, Layout};
use launcher::{
    accounts::Account,
    backend::{Command, Event},
    games::{GameId, GameInfo},
    instances::{Instance, Listed},
    recent::{Place, Recent},
};
use uuid::Uuid;

use super::{
    App, accounts, heading, instances,
    model::{Model, Progress, ago, instance_label},
    picture, quickplay, servers,
};
use crate::theme;

/// How often the open games' "há 3 min" is brought up to date. Nothing else
/// changes while a game just runs, so without it the text would stand still.
const CLOCK_EVERY: Duration = Duration::from_secs(5);

/// The narrowest an instance's tile gets, and its height.
const TILE: egui::Vec2 = egui::vec2(168.0, 126.0);

/// A place the player was in, as it is shown.
struct Spot {
    instance: String,
    at: std::time::SystemTime,
    place: Place,
    /// Its name and picture and, for a server, what the ping says.
    row: servers::Row,
}

/// What this screen keeps between frames.
#[derive(Default)]
pub(super) struct Home {
    /// What was asked for last. `None`: it is time to ask.
    request: Option<Uuid>,
    spots: Vec<Spot>,
}

impl Home {
    /// Asks again the next time the screen is drawn. What is there stays
    /// until the answer comes.
    pub fn refresh(&mut self) {
        self.request = None;
    }

    pub fn apply(&mut self, ctx: &egui::Context, event: &Event) {
        match event {
            Event::Recent { request, places } if self.request == Some(*request) => {
                let spot = |(index, recent): (usize, &Recent)| {
                    let mut row = servers::Row::new(recent.name.clone(), String::new());
                    if let Place::World { icon: Some(pixels), .. } = &recent.place {
                        let image = egui::ColorImage::from_rgba_unmultiplied([launcher::icons::SIDE; 2], pixels);
                        row.icon = Some(ctx.load_texture(format!("recent-{index}"), image, egui::TextureOptions::LINEAR));
                    }
                    Spot { instance: recent.instance.clone(), at: recent.at, place: recent.place.clone(), row }
                };
                self.spots = places.iter().enumerate().map(spot).collect();
            },
            Event::ServerPing { request, index, status } if self.request == Some(*request) => {
                if let Some(spot) = self.spots.get_mut(*index) {
                    spot.row.answer(ctx, format!("recent-{index}"), status);
                }
            },
            _ => {},
        }
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    if app.home.request.is_none() {
        let request = Uuid::new_v4();
        app.home.request = Some(request);
        app.backend.send(Command::LoadRecent { request });
    }
    for command in screen(app, ui) {
        app.backend.send(command);
    }
}

/// Draws the screen. What the player asked for comes back instead of going
/// to the backend, so tests can see it without a game being downloaded or closed.
fn screen(app: &mut App, ui: &mut egui::Ui) -> Vec<Command> {
    let mut asked = Vec::new();
    heading(ui, "Início", "Continue de onde parou.", |_| {});
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let state = situation(&app.model, app.microsoft_login);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            action(app, ui, &state, &mut asked);
        });
        if !app.model.games.is_empty() {
            ui.add_space(6.0);
            if let Some(id) = open_games(&app.model.games, ui) {
                asked.push(Command::Kill(id));
            }
        }
        let account = match state {
            Situation::Ready(account) => Some(account.uuid),
            _ => None,
        };
        recent(app, ui, account, &mut asked);
        instance_tiles(app, ui, account, &mut asked);
        ui.add_space(14.0);
    });
    asked
}

/// Goes into the instance `id` to play: it becomes the selected one and its
/// log is what shows. `play` is asked for right after that.
fn enter(app: &mut App, id: String, play: Command, asked: &mut Vec<Command>) {
    asked.extend(instances::open(app, id));
    asked.push(play);
    instances::show_log(app);
}

fn title(ui: &mut egui::Ui, title: &str) {
    ui.add_space(12.0);
    ui.label(theme::bold(title, 18.0));
    ui.add_space(4.0);
}

/// The last worlds and servers, whatever their instances, in two columns.
fn recent(app: &mut App, ui: &mut egui::Ui, account: Option<Uuid>, asked: &mut Vec<Command>) {
    let named = |spot: &Spot| app.model.instances.iter().find(|listed| listed.instance.id == spot.instance);
    let spots: Vec<(&Spot, &Listed)> = app.home.spots.iter().filter_map(|spot| Some((spot, named(spot)?))).collect();
    if spots.is_empty() {
        return;
    }
    title(ui, "Recentes");
    let mut chosen = None;
    ui.columns(2, |columns| {
        for (index, (spot, listed)) in spots.into_iter().enumerate() {
            let ui = &mut columns[index % 2];
            // The id scope adds its own spacing to the card's: 4 + 2 + 4 matches the gap between columns.
            ui.spacing_mut().item_spacing.y = 4.0;
            let server = matches!(spot.place, Place::Server { .. });
            let kind = if server { "Servidor" } else { "Mundo" };
            let detail = format!("{kind} · {} · {}", listed.instance.name, ago(spot.at.elapsed().unwrap_or_default()));
            let room = if server { quickplay::STATS } else { 0.0 };
            ui.push_id(index, |ui| {
                quickplay::card(ui, |ui| {
                    let right = |ui: &mut egui::Ui| quickplay::stats(ui, &spot.row);
                    if quickplay::row(ui, account.is_some(), spot.row.icon.as_ref(), &spot.row.name, &detail, room, right) {
                        chosen = Some((spot.instance.clone(), spot.place.clone()));
                    }
                });
            });
        }
    });
    if let (Some((instance, place)), Some(account)) = (chosen, account) {
        let play = match place {
            Place::World { folder, .. } => Command::PlayWorld { account, instance: instance.clone(), folder },
            Place::Server { address } => Command::Join { account, instance: instance.clone(), address },
        };
        enter(app, instance, play, asked);
    }
}

/// Every instance, the one played last first, and the way to make another.
fn instance_tiles(app: &mut App, ui: &mut egui::Ui, account: Option<Uuid>, asked: &mut Vec<Command>) {
    if app.model.instances.is_empty() {
        return;
    }
    title(ui, "Suas instâncias");
    let mut list: Vec<Instance> = app.model.instances.iter().map(|listed| listed.instance.clone()).collect();
    list.sort_by(|a, b| b.last_played.cmp(&a.last_played));
    let gap = ui.spacing().item_spacing.x;
    let across = (((ui.available_width() + gap) / (TILE.x + gap)) as usize).max(1);
    let size = egui::vec2((ui.available_width() + gap) / across as f32 - gap, TILE.y);
    let (mut play, mut open, mut new) = (None, None, false);
    for line in list.iter().map(Some).chain([None]).collect::<Vec<_>>().chunks(across) {
        ui.horizontal(|ui| {
            for instance in line {
                match instance {
                    Some(instance) => match instance_tile(app, ui, size, instance, account.is_some()) {
                        Some(true) => play = Some(instance.id.clone()),
                        Some(false) => open = Some(instance.id.clone()),
                        None => {},
                    },
                    None => new = new_tile(ui, size),
                }
            }
        });
    }
    if let (Some(id), Some(account)) = (play, account) {
        enter(app, id, Command::Play { account }, asked);
    } else if let Some(id) = open {
        asked.extend(instances::open(app, id));
    } else if new {
        asked.extend(instances::open_new(app));
    }
}

fn tile(ui: &mut egui::Ui, size: egui::Vec2, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let fill = if response.hovered() { theme::SURFACE_2 } else { theme::SURFACE };
    ui.painter().rect(rect, 16.0, fill, egui::Stroke::new(1.0, theme::HAIRLINE), egui::StrokeKind::Inside);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// `Some(true)`: play it. `Some(false)`: go inside.
fn instance_tile(app: &App, ui: &mut egui::Ui, size: egui::Vec2, instance: &Instance, ready: bool) -> Option<bool> {
    let response = tile(ui, size, &format!("Abrir {}", instance.name));
    let inner = response.rect.shrink(14.0);
    let mut inside = ui.new_child(egui::UiBuilder::new().id_salt(&instance.id).max_rect(inner).layout(Layout::top_down(Align::Min)));
    // The words are part of the tile: a click on them is a click on it.
    inside.style_mut().interaction.selectable_labels = false;
    inside.spacing_mut().item_spacing.y = 1.0;
    let mut play = false;
    inside.horizontal(|ui| {
        picture(ui, 46.0, Some(instances::icon(app, &instance.id)), &instance.name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            play = ui.add_enabled(ready, |ui: &mut egui::Ui| quickplay::play_button(ui, &instance.name)).clicked();
        });
    });
    inside.add_space(9.0);
    inside.add(egui::Label::new(theme::bold(&instance.name, 15.0)).truncate());
    let under = match app.model.is_open(&instance.id) {
        true => theme::bold("Jogando agora", 12.5).color(theme::GOOD),
        false => theme::muted(played(instance), 12.5),
    };
    inside.add(egui::Label::new(under).truncate());
    if play { Some(true) } else { response.clicked().then_some(false) }
}

fn new_tile(ui: &mut egui::Ui, size: egui::Vec2) -> bool {
    let response = tile(ui, size, "Nova instância");
    let center = response.rect.center() - egui::vec2(0.0, 12.0);
    for arm in [egui::vec2(9.0, 0.0), egui::vec2(0.0, 9.0)] {
        ui.painter().line_segment([center - arm, center + arm], egui::Stroke::new(2.0, theme::PRIMARY));
    }
    let below = center + egui::vec2(0.0, 28.0);
    ui.painter().text(below, egui::Align2::CENTER_CENTER, "Nova instância", egui::FontId::proportional(13.5), theme::MUTED);
    response.clicked()
}

/// The version of an instance and how long it was played.
fn played(instance: &Instance) -> String {
    match instance.playtime_secs {
        0 => instance.minecraft.clone(),
        seconds => format!("{} · {}", instance.minecraft, instances::duration(seconds)),
    }
}

/// The instance to go on with: the one played last, or the selected one
/// while none was.
fn last_played(model: &Model) -> Option<&Instance> {
    let played = model.instances.iter().map(|listed| &listed.instance).filter(|instance| instance.last_played.is_some());
    played.max_by_key(|instance| instance.last_played).or_else(|| model.current())
}

const NO_LOGIN: &str = "Este build não tem o login com a Microsoft, e sem ele o jogo não abre. Use a versão publicada do launcher.";
const OWN_THE_GAME: &str = "Para jogar, entre com a conta Microsoft que tem o Minecraft: Java Edition.";

/// What the button's card shows, in the order the conditions are tested.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Situation {
    /// A game or the mods are being prepared: the progress bar.
    Preparing,
    /// This build can't log in, so it opens no game.
    NoLogin,
    /// No account to play with yet.
    SignIn,
    /// The selected account's session ended.
    LoginAgain(Account),
    /// The selected account already has its game open.
    Playing(Account),
    /// There is no instance: one has to be made before there is a game to open.
    NoInstance,
    /// The selected account can open a game.
    Ready(Account),
}

fn situation(model: &Model, microsoft_login: bool) -> Situation {
    if model.preparing {
        return Situation::Preparing;
    }
    if !microsoft_login {
        return Situation::NoLogin;
    }
    let Some(account) = model.selected_account() else {
        return Situation::SignIn;
    };
    if model.needs_login(account.uuid) {
        return Situation::LoginAgain(account.clone());
    }
    match model.game_of(account.uuid) {
        Some(_) => Situation::Playing(account.clone()),
        None if model.current().is_none() => Situation::NoInstance,
        None => Situation::Ready(account.clone()),
    }
}

/// What is said when the big button is not there to be clicked.
fn line(situation: &Situation) -> Option<String> {
    match situation {
        Situation::LoginAgain(account) => Some(format!("A sessão de {} expirou.", account.name)),
        Situation::Playing(account) => {
            Some(format!("{} já está com o jogo aberto. Escolha outra conta no canto para abrir mais um.", account.name))
        },
        Situation::Ready(_) | Situation::Preparing | Situation::NoInstance | Situation::NoLogin | Situation::SignIn => None,
    }
}

/// What a button that plays the selected instance would ask for right now,
/// when it can: the game of the selected account.
pub fn play_command(app: &App) -> Option<Command> {
    match situation(&app.model, app.microsoft_login) {
        Situation::Ready(account) => Some(Command::Play { account: account.uuid }),
        _ => None,
    }
}

/// The card at the top: the game to go on with, or what is missing for it.
fn action(app: &mut App, ui: &mut egui::Ui, situation: &Situation, asked: &mut Vec<Command>) {
    match situation {
        Situation::Preparing => preparing(ui, app.model.progress.as_ref()),
        Situation::NoInstance => {
            ui.horizontal(|ui| {
                let new = ui.add(theme::hero_button("Criar instância", 200.0)).clicked();
                hint(ui, "Você ainda não tem nenhuma instância. Crie uma para jogar.");
                if new {
                    asked.extend(instances::open_new(app));
                }
            });
        },
        Situation::NoLogin => hint(ui, NO_LOGIN),
        Situation::SignIn => {
            ui.horizontal(|ui| {
                if ui.add(theme::hero_button("Entrar com Microsoft", 240.0)).clicked() {
                    asked.push(Command::Login);
                }
                match &app.model.login_url {
                    Some(url) => accounts::login_link(ui, url),
                    None => hint(ui, OWN_THE_GAME),
                }
            });
        },
        Situation::LoginAgain(_) => {
            ui.horizontal(|ui| {
                if ui.add(theme::hero_button("Entrar de novo", 200.0)).clicked() {
                    asked.push(Command::Login);
                }
                match &app.model.login_url {
                    Some(url) => accounts::login_link(ui, url),
                    None => hint(ui, &line(situation).unwrap_or_default()),
                }
            });
        },
        Situation::Playing(account) | Situation::Ready(account) => {
            let Some(instance) = last_played(&app.model).cloned() else { return };
            let ready = matches!(situation, Situation::Ready(_));
            let mut play = false;
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 64.0), Layout::right_to_left(Align::Center), |ui| {
                play = ui.add_enabled(ready, theme::hero_button("Jogar", 130.0)).clicked();
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    picture(ui, 64.0, Some(instances::icon(app, &instance.id)), &instance.name);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add_space(5.0);
                        ui.add(egui::Label::new(theme::bold(&instance.name, 24.0)).truncate());
                        ui.add(egui::Label::new(theme::muted(going_on(&instance), 14.0)).truncate());
                    });
                });
            });
            if let Some(line) = line(situation) {
                hint(ui, &line);
            }
            if play {
                enter(app, instance.id, Command::Play { account: account.uuid }, asked);
            }
        },
    }
}

/// "Fabric 26.4 · jogado há 3 h · 12 h 05 min no total", as far as it goes.
fn going_on(instance: &Instance) -> String {
    let mut text = instance.runs();
    if let Some(at) = instance.last_played {
        text += &format!(" · jogado {}", ago((chrono::Utc::now() - at).to_std().unwrap_or_default()));
    }
    if instance.playtime_secs > 0 {
        text += &format!(" · {} no total", instances::duration(instance.playtime_secs));
    }
    text
}

fn preparing(ui: &mut egui::Ui, progress: Option<&Progress>) {
    ui.vertical(|ui| {
        let Some(progress) = progress else {
            ui.label(theme::bold("Preparando…", 17.0));
            return;
        };
        ui.horizontal(|ui| {
            ui.label(theme::bold(format!("{}…", progress.label), 17.0));
            if progress.total > 0 {
                ui.label(theme::text(format!("{} de {}", progress.done, progress.total), 13.5));
            }
        });
        let fraction = if progress.total > 0 { progress.done as f32 / progress.total as f32 } else { 0.0 };
        theme::progress_bar(ui, fraction, ui.available_width(), theme::white(0x40), egui::Color32::WHITE);
        ui.add_space(8.0);
    });
}

/// The line next to the big button; it wraps instead of pushing the card wider.
fn hint(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(theme::text(text, 14.0)).wrap());
}

/// The "Abertos agora" card: one line per open game, each with its own
/// "Fechar jogo". The game whose button was clicked is returned.
fn open_games(games: &[GameInfo], ui: &mut egui::Ui) -> Option<GameId> {
    let mut close = None;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::bold("Abertos agora", 14.5));
        for game in games {
            ui.horizontal(|ui| {
                theme::dot(ui, theme::GOOD);
                ui.label(theme::bold(&game.account.name, 14.5));
                ui.label(theme::muted(detail(&game.instance_name, &game.mc_version, game.started.elapsed()), 13.5));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Fechar jogo").clicked() {
                        close = Some(game.id);
                    }
                });
            });
        }
        if shares_folder(games) {
            ui.label(theme::muted("Os jogos da mesma instância dividem opções e mundos: vale o que o último gravar.", 13.0));
        }
    });
    ui.ctx().request_repaint_after(CLOCK_EVERY);
    close
}

/// A game's instance and how long it has been open.
fn detail(instance_name: &str, mc_version: &str, elapsed: Duration) -> String {
    format!("{} · {}", instance_label(instance_name, mc_version), ago(elapsed))
}

/// Two or more games of the same instance: they use the same game folder.
fn shares_folder(games: &[GameInfo]) -> bool {
    games.iter().enumerate().any(|(index, game)| games[..index].iter().any(|before| before.instance == game.instance))
}

/// An on/off switch.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(42.0, 24.0), egui::Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, label));
    let slide = ui.ctx().animate_bool(response.id, *on);
    let fill = if *on { theme::PRIMARY } else { theme::HAIRLINE_2 };
    let fill = if ui.is_enabled() { fill } else { theme::faded(fill, 90) };
    ui.painter().rect_filled(rect, 12.0, fill);
    let knob = egui::pos2(egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), slide), rect.center().y);
    ui.painter().circle_filled(knob, 9.0, egui::Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc, time::Instant};

    use eframe::egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::Queryable};
    use super::*;
    use crate::ui::testing::{
        TestApp, app, button, count, game, harness, instance, is_enabled, player, text, window, with_accounts, with_instances,
    };

    const PAGE_OPEN: &str = "Abri a página da Microsoft no navegador. É só terminar por lá!";
    const SHARED: &str = "Os jogos da mesma instância dividem opções e mundos: vale o que o último gravar.";
    const URL: &str = "https://login.example/abc";

    /// The Play screen alone, with what its buttons ask for kept in a list
    /// instead of sent: a `Play` that reached the real backend would download
    /// the game, a `Login` would open the Microsoft page.
    fn recording(setup: impl FnOnce(&mut App)) -> (Harness<'static, Option<TestApp>>, Rc<RefCell<Vec<Command>>>) {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let list = Rc::clone(&sent);
        let draw = move |app: &mut App, ui: &mut egui::Ui| list.borrow_mut().extend(screen(app, ui));
        (harness(draw, setup), sent)
    }

    /// A game of the instance in the folder `instance`, called "Sobrevivência".
    fn started(instance: &str, account: &Account, id: GameId, minutes_ago: u64) -> GameInfo {
        let started = Instant::now().checked_sub(Duration::from_secs(minutes_ago * 60)).unwrap();
        GameInfo { instance: instance.into(), instance_name: "Sobrevivência".into(), started, ..game(id, account) }
    }

    #[test]
    fn which_situation_applies() {
        let alt = player("Alt_01");
        let player = player("Jogador");
        let situation_of = |setup: &dyn Fn(&mut Model), microsoft_login| {
            let mut model = Model::default();
            setup(&mut model);
            situation(&model, microsoft_login)
        };
        let alone = |model: &mut Model, account: &Account| {
            model.accounts.accounts = vec![account.clone()];
            model.accounts.selected = Some(account.uuid);
        };
        let select = |model: &mut Model, account: &Account| {
            alone(model, account);
            model.instances = vec![Listed { instance: instance("sobrevivencia", "Sobrevivência", "1.21.11"), mods: None, worlds: 0 }];
            model.selected = Some("sobrevivencia".into());
        };

        assert_eq!(situation_of(&|_| {}, true), Situation::SignIn);
        assert_eq!(situation_of(&|_| {}, false), Situation::NoLogin);
        assert_eq!(situation_of(&|model| select(model, &alt), false), Situation::NoLogin, "an account of before opens nothing either");

        assert_eq!(situation_of(&|model| select(model, &alt), true), Situation::Ready(alt.clone()));
        let playing = |model: &mut Model| {
            select(model, &alt);
            model.games = vec![game(1, &alt)];
        };
        assert_eq!(situation_of(&playing, true), Situation::Playing(alt.clone()));
        let other_playing = |model: &mut Model| {
            select(model, &alt);
            model.games = vec![game(1, &player)];
        };
        assert_eq!(situation_of(&other_playing, true), Situation::Ready(alt.clone()), "another account's game does not count");

        // Without an instance there is nothing to open: one has to be made.
        assert_eq!(situation_of(&|model| alone(model, &alt), true), Situation::NoInstance);
        assert_eq!(situation_of(&|_| {}, true), Situation::SignIn, "an account can be made meanwhile");

        let expired = |model: &mut Model| {
            select(model, &player);
            model.expired.insert(player.uuid);
        };
        assert_eq!(situation_of(&expired, true), Situation::LoginAgain(player.clone()));
        let expired_and_playing = |model: &mut Model| {
            expired(model);
            model.games = vec![game(1, &player)];
        };
        assert_eq!(situation_of(&expired_and_playing, true), Situation::LoginAgain(player.clone()), "the session is looked at first");

        // Preparing comes before everything else.
        for setup in [&|_: &mut Model| {}, &playing as &dyn Fn(&mut Model), &expired] {
            let preparing = |model: &mut Model| {
                setup(model);
                model.preparing = true;
            };
            assert_eq!(situation_of(&preparing, true), Situation::Preparing);
        }
    }

    #[test]
    fn without_an_instance_the_button_makes_one() {
        let (mut harness, sent) = recording(|app| {
            with_accounts(app, &[player("Alt_01")]);
            with_instances(app, &[]);
        });
        harness.run_steps(2);
        assert!(play_command(app(&mut harness)).is_none());
        button(&harness, "Criar instância").click();
        harness.run_steps(2);
        assert!(app(&mut harness).new_instance.is_some());
        assert!(!sent.borrow().iter().any(|command| matches!(command, Command::Play { .. })));
    }

    #[test]
    fn the_line_beside_the_button() {
        let alt = player("Alt_01");
        let line = |situation: Situation| line(&situation);
        assert_eq!(line(Situation::Ready(alt.clone())), None);
        let playing = Some("Alt_01 já está com o jogo aberto. Escolha outra conta no canto para abrir mais um.");
        assert_eq!(line(Situation::Playing(alt.clone())).as_deref(), playing);
        assert_eq!(line(Situation::LoginAgain(alt.clone())).as_deref(), Some("A sessão de Alt_01 expirou."));
        assert_eq!(line(Situation::Preparing), None);
        assert_eq!(line(Situation::NoInstance), None);
        assert_eq!(line(Situation::SignIn), None);
    }

    #[test]
    fn the_shared_folder_line_needs_two_games_of_one_instance() {
        let (a, b, c) = (player("Alt_01"), player("Alt_02"), player("Alt_03"));
        assert!(!shares_folder(&[]));
        assert!(!shares_folder(&[started("sobrevivencia", &a, 1, 0)]));
        // Two instances of one Minecraft version are two folders.
        assert!(!shares_folder(&[started("sobrevivencia", &a, 1, 0), started("criativo", &b, 2, 0)]));
        assert!(shares_folder(&[started("sobrevivencia", &a, 1, 0), started("sobrevivencia", &b, 2, 0)]));
        assert!(shares_folder(&[started("criativo", &a, 1, 0), started("sobrevivencia", &b, 2, 0), started("criativo", &c, 3, 0)]));
    }

    #[test]
    fn open_games_name_their_instance() {
        assert_eq!(detail("Sobrevivência", "1.21.11", Duration::from_secs(20)), "Sobrevivência · 1.21.11 · agora");
        assert_eq!(detail("Minecraft 1.21.10", "1.21.10", Duration::from_secs(3 * 60)), "Minecraft 1.21.10 · há 3 min");
    }

    fn played(id: &str, name: &str, hours_ago: i64) -> Instance {
        let last_played = Some(chrono::Utc::now() - chrono::Duration::hours(hours_ago));
        Instance { last_played, playtime_secs: 42960, ..instance(id, name, "1.21.11") }
    }

    #[test]
    fn the_first_card_goes_on_with_the_instance_played_last() {
        let (mut harness, sent) = recording(|app| {
            with_accounts(app, &[player("Alt_01")]);
            with_instances(app, &[instance("nova", "Nova", "26.4"), played("velha", "Velha", 90), played("ultima", "Última", 3)]);
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Fabric 1.21.11 · jogado há 3 h · 11 h 56 min no total"), 1);
        button(&harness, "Jogar").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::SelectInstance(id), Command::Play { .. }] if id == "ultima"), "{:?}", sent.borrow());
        assert_eq!(app(&mut harness).instances_view, instances::View::Inside(instances::Part::Log));
    }

    #[test]
    fn each_instance_has_a_tile_that_plays_it_or_opens_it() {
        let set = |app: &mut App| {
            with_accounts(app, &[player("Alt_01")]);
            with_instances(app, &[instance("a", "Uma", "26.4"), instance("b", "Outra", "1.21.11")]);
        };
        let (mut harness, sent) = recording(set);
        harness.run_steps(2);
        button(&harness, "Jogar em Outra").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::SelectInstance(id), Command::Play { .. }] if id == "b"), "{:?}", sent.borrow());

        let (mut harness, sent) = recording(set);
        harness.run_steps(2);
        button(&harness, "Abrir Outra").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::SelectInstance(id)] if id == "b"), "{:?}", sent.borrow());
        assert_eq!(app(&mut harness).instances_view, instances::View::Inside(instances::Part::Quickplay));

        let (mut harness, _) = recording(set);
        harness.run_steps(2);
        button(&harness, "Nova instância").click();
        harness.run_steps(2);
        assert!(app(&mut harness).new_instance.is_some());
    }

    #[test]
    fn recent_places_of_any_instance_open_with_one_click() {
        let open = || {
            let (mut harness, sent) = recording(|app| {
                with_accounts(app, &[player("Alt_01")]);
                with_instances(app, &[instance("a", "Uma", "26.4"), instance("b", "Outra", "1.21.11")]);
            });
            let request = Uuid::from_u128(7);
            let at = std::time::SystemTime::now() - Duration::from_secs(2 * 3600);
            let place = |instance: &str, name: &str, place| Recent { instance: instance.into(), name: name.into(), at, place };
            let places = vec![
                place("b", "Vila", Place::World { folder: "New World".into(), icon: None }),
                place("a", "Amigos", Place::Server { address: "exemplo.com".into() }),
                place("apagada", "Sumiu", Place::Server { address: "sumiu.com".into() }),
            ];
            let app = app(&mut harness);
            app.home.request = Some(request);
            app.on_event(Event::Recent { request, places });
            app.on_event(Event::ServerPing { request, index: 1, status: None });
            harness.run_steps(2);
            (harness, sent)
        };
        let (mut harness, sent) = open();
        for (label, times) in [("Mundo · Outra · há 2 h", 1), ("Servidor · Uma · há 2 h", 1), ("Offline", 1), ("Sumiu", 0)] {
            assert_eq!(count(&harness, label), times, "{label}");
        }
        button(&harness, "Jogar em Vila").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::SelectInstance(id), Command::PlayWorld { instance, folder, .. }]
            if id == "b" && instance == "b" && folder == "New World"), "{:?}", sent.borrow());

        // The one already selected is not selected again.
        let (mut harness, sent) = open();
        button(&harness, "Jogar em Amigos").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::Join { instance, address, .. }] if instance == "a" && address == "exemplo.com"), "{:?}", sent.borrow());
    }

    #[test]
    fn without_an_instance_there_is_no_play_button() {
        let mut harness = harness(window, |app| {
            with_accounts(app, &[player("Alt_01")]);
            with_instances(app, &[]);
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Criar instância"), 1);
        for gone in ["Preparando…", "Jogar", "Entrar com Microsoft"] {
            assert_eq!(count(&harness, gone), 0, "{gone}");
        }
    }

    #[test]
    fn play_screen_while_preparing() {
        let mut harness = harness(window, |app| {
            with_accounts(app, &[player("Alt_01")]);
            app.model.preparing = true;
            app.model.progress = Some(Progress { label: "Baixando o jogo".into(), done: 3, total: 84 });
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Baixando o jogo…"), 1);
        assert_eq!(count(&harness, "3 de 84"), 1);
        assert_eq!(count(&harness, "Jogar"), 0);
    }

    #[test]
    fn an_expired_session_asks_to_log_in_again() {
        let mut harness = harness(window, |app| {
            let account = player("Jogador");
            app.model.expired.insert(account.uuid);
            with_accounts(app, &[account]);
        });
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Entrar de novo")));
        assert_eq!(count(&harness, "A sessão de Jogador expirou."), 1);
        for gone in ["Copiar o link", PAGE_OPEN, "Entrar com Microsoft", "Jogar"] {
            assert_eq!(count(&harness, gone), 0, "{gone}");
        }
    }

    #[test]
    fn an_expired_session_with_the_login_page_open() {
        let mut harness = harness(window, |app| {
            let account = player("Jogador");
            app.model.expired.insert(account.uuid);
            app.model.login_url = Some(URL.into());
            with_accounts(app, &[account]);
        });
        harness.run_steps(2);
        button(&harness, "Entrar de novo");
        assert!(is_enabled(&button(&harness, "Copiar o link")));
        assert_eq!(count(&harness, PAGE_OPEN), 1);
        assert_eq!(count(&harness, "A sessão de Jogador expirou."), 0, "the link takes the line's place");
    }

    #[test]
    fn the_selected_account_with_its_game_open() {
        let mut harness = harness(window, |app| {
            let accounts = [player("Alt_01"), player("Alt_02")];
            with_accounts(app, &accounts);
            app.model.apply(Event::Games(vec![game(1, &accounts[0])]));
        });
        harness.run_steps(2);
        assert!(!is_enabled(&button(&harness, "Jogar")));
        assert_eq!(count(&harness, "Alt_01 já está com o jogo aberto. Escolha outra conta no canto para abrir mais um."), 1);
        assert_eq!(count(&harness, "Fechar jogo"), 1, "only the game's row in Abertos agora");
        assert_eq!(count(&harness, "Jogando…"), 0);
    }

    #[test]
    fn a_free_account_can_play() {
        let mut harness = harness(window, |app| {
            let accounts = [player("Alt_01"), player("Alt_02")];
            with_accounts(app, &accounts);
            app.model.apply(Event::Games(vec![game(1, &accounts[1])]));
        });
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Jogar")));
    }

    #[test]
    fn no_open_games_card_without_a_game() {
        let mut harness = harness(window, |app| with_accounts(app, &[player("Alt_01")]));
        harness.run_steps(2);
        assert_eq!(count(&harness, "Abertos agora"), 0);
        assert_eq!(count(&harness, "Fechar jogo"), 0);
    }

    #[test]
    fn the_open_games_card_lists_each_game() {
        let mut harness = harness(window, |app| {
            let accounts = [player("Alt_01"), player("Jogador"), player("Alt_02")];
            with_accounts(app, &accounts);
            let other = GameInfo { instance_name: "Minecraft 1.21.10".into(), mc_version: "1.21.10".into(), ..started("minecraft-1-21-10", &accounts[2], 2, 0) };
            app.model.apply(Event::Games(vec![started("sobrevivencia", &accounts[1], 1, 3), other]));
            app.model.error = Some("sem internet".into());
        });
        harness.run_steps(2);
        // The banner's button dismisses the message; only the rows' close a game.
        button(&harness, "Fechar");
        assert_eq!(count(&harness, "Abertos agora"), 1);
        assert_eq!(count(&harness, "Jogador"), 1);
        assert_eq!(count(&harness, "Alt_02"), 1);
        assert_eq!(count(&harness, "Sobrevivência · 1.21.11 · há 3 min"), 1);
        assert_eq!(count(&harness, "Minecraft 1.21.10 · agora"), 1);
        assert_eq!(harness.query_all_by_role_and_label(Role::Button, "Fechar jogo").count(), 2);
        assert_eq!(count(&harness, SHARED), 0, "games of different instances share nothing");
    }

    #[test]
    fn games_of_one_instance_are_told_they_share_the_folder() {
        let mut harness = harness(window, |app| {
            let accounts = [player("Alt_01"), player("Alt_02")];
            with_accounts(app, &accounts);
            app.model.apply(Event::Games(vec![game(1, &accounts[0]), game(2, &accounts[1])]));
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, SHARED), 1);
    }

    #[test]
    fn fechar_jogo_closes_only_its_own_game() {
        let (mut harness, sent) = recording(|app| {
            let accounts = [player("Alt_01"), player("Alt_02")];
            with_accounts(app, &accounts);
            app.model.apply(Event::Games(vec![game(7, &accounts[0]), game(9, &accounts[1])]));
        });
        harness.run_steps(2);
        harness.query_all_by_role_and_label(Role::Button, "Fechar jogo").nth(1).expect("a second row").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::Kill(9)]), "{:?}", sent.borrow());

        harness.query_all_by_role_and_label(Role::Button, "Fechar jogo").next().expect("a first row").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::Kill(9), Command::Kill(7)]), "{:?}", sent.borrow());
    }

    #[test]
    fn play_sends_the_selected_account() {
        let accounts = [player("Alt_01"), player("Alt_02")];
        let wanted = accounts[1].uuid;
        let (mut harness, sent) = recording(move |app| {
            with_accounts(app, &accounts);
            app.model.accounts.selected = Some(accounts[1].uuid);
        });
        harness.run_steps(2);
        assert!(sent.borrow().is_empty(), "nothing is sent before a click");
        button(&harness, "Jogar").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::Play { account, .. }] if *account == wanted), "{:?}", sent.borrow());
    }

    #[test]
    fn entrar_de_novo_asks_for_the_login() {
        let (mut harness, sent) = recording(|app| {
            let account = player("Jogador");
            app.model.expired.insert(account.uuid);
            with_accounts(app, &[account]);
        });
        harness.run_steps(2);
        button(&harness, "Entrar de novo").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::Login]), "{:?}", sent.borrow());
    }

    #[test]
    fn a_disabled_play_button_sends_nothing() {
        let (mut harness, sent) = recording(|app| {
            let account = player("Alt_01");
            with_accounts(app, std::slice::from_ref(&account));
            app.model.apply(Event::Games(vec![game(1, &account)]));
        });
        harness.run_steps(2);
        button(&harness, "Jogar").click();
        harness.run_steps(2);
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());
    }

    #[test]
    fn play_screen_without_an_account() {
        let mut harness = harness(window, |_| {});
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Entrar com Microsoft")));
        assert_eq!(count(&harness, OWN_THE_GAME), 1);
        button(&harness, "Sem conta");
    }

    #[test]
    fn a_build_without_login_opens_no_game() {
        let mut harness = harness(window, |app| {
            app.microsoft_login = false;
            with_accounts(app, &[player("Alt_01")]);
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, NO_LOGIN), 1);
        assert_eq!(count(&harness, "Jogar"), 0);
        assert!(play_command(app(&mut harness)).is_none());
    }

    #[test]
    fn a_microsoft_account_is_the_only_way_in() {
        for login in [true, false] {
            let mut harness = harness(window, |app| app.microsoft_login = login);
            harness.run_steps(2);
            assert_eq!(count(&harness, "Entrar com Microsoft"), usize::from(login));
            for gone in ["Jogar", "Jogar offline", "Criar conta"] {
                assert_eq!(count(&harness, gone), 0, "{gone}");
            }
            assert_eq!(harness.query_all_by_role(Role::TextInput).count(), 0, "there is no nick to type");
        }
    }

    #[test]
    fn the_window_says_it_is_not_an_official_product() {
        let mut harness = harness(window, |_| {});
        harness.run_steps(2);
        let notice = text(&harness, "Não é um produto oficial do Minecraft. Não é aprovado nem associado à Mojang ou à Microsoft.").rect();
        assert!(notice.right() <= 204.0 && notice.bottom() <= 690.0, "it fits the sidebar: {notice:?}");
    }

    #[test]
    fn the_login_link_without_an_account() {
        let mut harness = harness(window, |app| app.model.login_url = Some(URL.into()));
        harness.run_steps(2);
        button(&harness, "Copiar o link");
        assert_eq!(count(&harness, PAGE_OPEN), 1);
        assert_eq!(count(&harness, OWN_THE_GAME), 0);
    }

    #[test]
    fn play_screen_with_an_account() {
        let mut harness = harness(window, |app| with_accounts(app, &[player("Alt_01")]));
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Jogar")));
        button(&harness, "Alt_01");
        assert_eq!(count(&harness, "Entrar com Microsoft"), 0);
    }
}
