//! The first screen: the big button, the games that are open and the two
//! choices that matter.

use std::time::Duration;

use eframe::egui::{self, Align, Layout};
use launcher::{
    accounts::{Account, AccountKind},
    backend::Command,
    games::{GameId, GameInfo},
};

use super::{
    App, accounts,
    model::{Model, Progress, ago, instance_label},
    tag,
};
use crate::theme;

/// How often the open games' "há 3 min" is brought up to date. Nothing else
/// changes while a game just runs, so without it the text would stand still.
const CLOCK_EVERY: Duration = Duration::from_secs(5);

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    if let Some(command) = screen(app, ui) {
        app.backend.send(command);
    }
}

/// Draws the screen. What the player asked for with the big button, a
/// game's "Fechar jogo" or the instance chooser comes back instead of going
/// to the backend, so tests can see it without a game being downloaded or closed.
fn screen(app: &mut App, ui: &mut egui::Ui) -> Option<Command> {
    let mut asked = None;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        hero(app, ui);
        ui.add_space(6.0);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let state = situation(&app.model, app.microsoft_login, app.offline_form);
            let has_play_button = matches!(state, Situation::Playing(_) | Situation::Ready(_));
            asked = ui.horizontal(|ui| action(app, ui, &state)).inner;
            if has_play_button {
                if let Some(line) = line(&state, connects(app), &app.pack.server.address) {
                    hint(ui, &line);
                }
            } else if app.model.current().is_some() && let Some(select) = chooser(app, ui) {
                asked = Some(select);
            }
        });
        if !app.model.games.is_empty() {
            ui.add_space(6.0);
            if let Some(id) = open_games(&app.model.games, ui) {
                asked = Some(Command::Kill(id));
            }
        }
        ui.add_space(6.0);
        options(app, ui);
        ui.add_space(14.0);
    });
    asked
}

fn hero(app: &App, ui: &mut egui::Ui) {
    let version = app.mc_version();
    // Before the first play nothing is installed: what the pack will put there.
    let mods = app.model.lock.as_ref().map_or_else(|| app.pack.mods_for(&version).count(), |lock| lock.of(launcher::mods::Kind::Mod).count());
    let name = app.model.current().map_or(app.pack.server.name.as_str(), |instance| instance.name.as_str());
    theme::hero(ui, &app.art.hero, |ui| {
        ui.set_width(ui.available_width());
        ui.add_space(82.0);
        ui.label(theme::bold("MINECRAFT  /  JAVA EDITION", 12.5).color(theme::PRIMARY));
        ui.add(egui::Label::new(theme::bold(name, 40.0)).truncate());
        let unit = if mods == 1 { "mod" } else { "mods" };
        ui.label(theme::bold(format!("Fabric  {version}    ·    {mods} {unit}"), 15.0));
    });
}

/// What the button's card shows, in the order the conditions are tested.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Situation {
    /// A game or the mods are being prepared: the progress bar.
    Preparing,
    /// No account to play with yet.
    SignIn(SignIn),
    /// The selected Microsoft account's session ended.
    LoginAgain(Account),
    /// The selected account already has its game open.
    Playing(Account),
    /// A new install, before its first instance is made: nothing to open yet.
    Loading,
    /// The selected account can open a game.
    Ready(Account),
}

/// The ways in when there is no account to play with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SignIn {
    /// Microsoft or offline.
    Choose,
    /// Microsoft or offline, and the nick field is open.
    ChooseOffline,
    /// This build has no Microsoft login: a nick is the only way in.
    NickOnly,
}

fn situation(model: &Model, microsoft_login: bool, offline_form: bool) -> Situation {
    if model.preparing {
        return Situation::Preparing;
    }
    let sign_in = match (microsoft_login, offline_form) {
        (false, _) => SignIn::NickOnly,
        (true, false) => SignIn::Choose,
        (true, true) => SignIn::ChooseOffline,
    };
    let Some(account) = model.selected_account() else {
        return Situation::SignIn(sign_in);
    };
    if model.needs_login(account.uuid) {
        // Without a Microsoft login there is no logging in again.
        return if microsoft_login { Situation::LoginAgain(account.clone()) } else { Situation::SignIn(SignIn::NickOnly) };
    }
    match model.game_of(account.uuid) {
        Some(_) => Situation::Playing(account.clone()),
        None if model.current().is_none() => Situation::Loading,
        None => Situation::Ready(account.clone()),
    }
}

/// The line beside the big button, for the situations that have one.
fn line(situation: &Situation, connect: bool, address: &str) -> Option<String> {
    match situation {
        Situation::LoginAgain(account) => Some(format!("A sessão de {} expirou.", account.name)),
        Situation::Playing(account) => {
            Some(format!("{} já está com o jogo aberto. Escolha outra conta no canto para abrir mais um.", account.name))
        },
        Situation::Ready(account) if connect => Some(format!("Abre como {}. Conexão direta com {address}", account.name)),
        Situation::Ready(account) => Some(format!("Abre como {}. Iniciar pelo menu principal", account.name)),
        Situation::Preparing | Situation::Loading | Situation::SignIn(_) => None,
    }
}

/// Whether a game of the selected instance goes straight into the server:
/// what the player chose, and only the network's instances have its server.
fn connects(app: &App) -> bool {
    app.model.config.connect_on_launch && app.covered()
}

/// What the big button would ask for right now, when it is there to be
/// clicked: the game of the selected account in the selected instance.
pub fn play_command(app: &App) -> Option<Command> {
    match situation(&app.model, app.microsoft_login, app.offline_form) {
        Situation::Ready(account) => Some(Command::Play { account: account.uuid, connect: connects(app) }),
        _ => None,
    }
}

/// The button's card. What its buttons ask the backend for is returned.
fn action(app: &mut App, ui: &mut egui::Ui, situation: &Situation) -> Option<Command> {
    let connect = connects(app);
    match situation {
        Situation::Preparing => {
            preparing(ui, app.model.progress.as_ref());
            None
        },
        Situation::Loading => {
            preparing(ui, None);
            None
        },
        Situation::SignIn(kind) => sign_in(app, ui, *kind),
        Situation::LoginAgain(_) => {
            let asked = ui.add(theme::hero_button("Entrar de novo", 200.0)).clicked().then_some(Command::Login);
            match &app.model.login_url {
                Some(url) => accounts::login_link(ui, url),
                None => hint(ui, &line(situation, connect, &app.pack.server.address).unwrap_or_default()),
            }
            asked
        },
        Situation::Playing(account) | Situation::Ready(account) => {
            let ready = matches!(situation, Situation::Ready(_));
            let play = ui.add_enabled(ready, play_button(connect)).clicked().then_some(Command::Play { account: account.uuid, connect });
            chooser(app, ui).or(play)
        },
    }
}

fn play_button(connect: bool) -> egui::Button<'static> {
    theme::hero_button(if connect { "Jogar no Screen" } else { "Abrir Minecraft" }, 200.0)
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

fn sign_in(app: &mut App, ui: &mut egui::Ui, kind: SignIn) -> Option<Command> {
    if kind == SignIn::NickOnly {
        ui.vertical(|ui| {
            hint(ui, "Escolha um nick para jogar. O login com a Microsoft chega numa próxima versão.");
            accounts::nick_form(app, ui, "Criar conta", false);
        });
        return None;
    }

    // The nick field goes under the buttons: on one line with them it would
    // not fit a narrow window.
    let mut asked = None;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            if ui.add(theme::hero_button("Entrar com Microsoft", 240.0)).clicked() {
                asked = Some(Command::Login);
            }
            if kind == SignIn::Choose && ui.add(theme::hero_quiet_button("Jogar offline")).clicked() {
                app.offline_form = true;
            }
            // The link stays with the form open: the page may not have shown up.
            match &app.model.login_url {
                Some(url) => accounts::login_link(ui, url),
                None if kind == SignIn::Choose => hint(ui, "Use a conta vinculada ao Minecraft Java."),
                None => {},
            }
        });
        if kind == SignIn::ChooseOffline {
            ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                if accounts::nick_form(app, ui, "Criar conta", false) {
                    app.offline_form = false;
                }
                if ui.add(egui::Button::new(theme::muted("Cancelar", 14.0)).frame(false)).clicked() {
                    app.offline_form = false;
                    app.nick_text.clear();
                }
            });
        }
    });
    asked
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
                if game.account.kind == AccountKind::Offline {
                    tag(ui, "offline", theme::MUTED);
                }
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

/// One line of the options card: what it is on the left, the control on the right.
fn option(ui: &mut egui::Ui, title: &str, detail: &str, control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(theme::bold(title, 14.5));
            ui.label(theme::muted(detail, 13.0));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}

fn chooser(app: &App, ui: &mut egui::Ui) -> Option<Command> {
    let current = app.model.current().map(|instance| instance.id.clone());
    let label = app.model.current().map(|instance| instance_label(&instance.name, &instance.minecraft)).unwrap_or_default();
    let mut chosen = current.clone();
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(theme::muted("Instância", 13.0));
        ui.add_enabled_ui(!app.model.preparing && current.is_some(), |ui| {
            egui::ComboBox::from_id_salt("instancia").width(250.0).truncate().selected_text(label).show_ui(ui, |ui| {
                for listed in &app.model.instances {
                    let instance = &listed.instance;
                    ui.selectable_value(&mut chosen, Some(instance.id.clone()), instance_label(&instance.name, &instance.minecraft));
                }
            });
        });
    });
    chosen.filter(|chosen| Some(chosen) != current.as_ref()).map(Command::SelectInstance)
}

fn options(app: &mut App, ui: &mut egui::Ui) {
    let unlocked = !app.model.preparing;
    let covered = app.covered();
    let mut connect = connects(app);
    let straight_in = match covered {
        true => format!("O jogo abre e já conecta em {}.", app.pack.server.address),
        false => "Esta instância não é de uma versão da Rede Screen: o jogo abre no menu.".to_string(),
    };

    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        option(ui, "Entrar direto no servidor", &straight_in, |ui| {
            ui.add_enabled_ui(unlocked && covered, |ui| toggle(ui, &mut connect, "Entrar direto no servidor"));
        });
    });

    // Outside the pack the switch only shows "off": what was chosen is kept.
    if covered && connect != app.model.config.connect_on_launch {
        app.model.config.connect_on_launch = connect;
        app.save_config();
    }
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
    use launcher::{backend::Event, instances::Listed};

    use super::*;
    use crate::ui::testing::{
        TestApp, app, button, count, game, harness, instance, is_enabled, microsoft, nick_field, offline, step_until, window, with_accounts,
        with_instances,
    };

    const LENGTH: &str = "O nick precisa ter de 3 a 16 caracteres.";
    const CHARACTERS: &str = "Use só letras sem acento, números e _.";
    const NO_MICROSOFT: &str = "Escolha um nick para jogar. O login com a Microsoft chega numa próxima versão.";
    const LINKED: &str = "Use a conta vinculada ao Minecraft Java.";
    const PAGE_OPEN: &str = "Abri a página da Microsoft no navegador. É só terminar por lá!";
    const SHARED: &str = "Os jogos da mesma instância dividem opções e mundos: vale o que o último gravar.";
    const OUTSIDE: &str = "Esta instância não é de uma versão da Rede Screen: o jogo abre no menu.";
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

    /// A game of the instance in the folder `instance`, called "Rede Screen".
    fn started(instance: &str, account: &Account, id: GameId, minutes_ago: u64) -> GameInfo {
        let started = Instant::now().checked_sub(Duration::from_secs(minutes_ago * 60)).unwrap();
        GameInfo { instance: instance.into(), instance_name: "Rede Screen".into(), started, ..game(id, account) }
    }

    #[test]
    fn which_situation_applies() {
        let alt = offline("Alt_01");
        let player = microsoft(1, "Jogador");
        let situation_of = |setup: &dyn Fn(&mut Model), microsoft_login, offline_form| {
            let mut model = Model::default();
            setup(&mut model);
            situation(&model, microsoft_login, offline_form)
        };
        let alone = |model: &mut Model, account: &Account| {
            model.accounts.accounts = vec![account.clone()];
            model.accounts.selected = Some(account.uuid);
        };
        let select = |model: &mut Model, account: &Account| {
            alone(model, account);
            model.instances = vec![Listed { instance: instance("rede-screen", "Rede Screen", "1.21.11"), mods: None, worlds: 0 }];
            model.selected = Some("rede-screen".into());
        };

        assert_eq!(situation_of(&|_| {}, true, false), Situation::SignIn(SignIn::Choose));
        assert_eq!(situation_of(&|_| {}, true, true), Situation::SignIn(SignIn::ChooseOffline));
        assert_eq!(situation_of(&|_| {}, false, false), Situation::SignIn(SignIn::NickOnly));
        assert_eq!(situation_of(&|_| {}, false, true), Situation::SignIn(SignIn::NickOnly));

        assert_eq!(situation_of(&|model| select(model, &alt), true, false), Situation::Ready(alt.clone()));
        assert_eq!(situation_of(&|model| select(model, &alt), true, true), Situation::Ready(alt.clone()));
        let playing = |model: &mut Model| {
            select(model, &alt);
            model.games = vec![game(1, &alt)];
        };
        assert_eq!(situation_of(&playing, true, false), Situation::Playing(alt.clone()));
        let other_playing = |model: &mut Model| {
            select(model, &alt);
            model.games = vec![game(1, &player)];
        };
        assert_eq!(situation_of(&other_playing, true, false), Situation::Ready(alt.clone()), "another account's game does not count");

        // A new install has no instance for a moment: nothing to open yet.
        assert_eq!(situation_of(&|model| alone(model, &alt), true, false), Situation::Loading);
        assert_eq!(situation_of(&|_| {}, true, false), Situation::SignIn(SignIn::Choose), "an account can be made meanwhile");

        let expired = |model: &mut Model| {
            select(model, &player);
            model.expired.insert(player.uuid);
        };
        assert_eq!(situation_of(&expired, true, false), Situation::LoginAgain(player.clone()));
        assert_eq!(situation_of(&expired, false, false), Situation::SignIn(SignIn::NickOnly), "a build without login offers a nick");
        let expired_and_playing = |model: &mut Model| {
            expired(model);
            model.games = vec![game(1, &player)];
        };
        assert_eq!(situation_of(&expired_and_playing, true, false), Situation::LoginAgain(player.clone()), "the session is looked at first");

        // Preparing comes before everything else.
        for setup in [&|_: &mut Model| {}, &playing as &dyn Fn(&mut Model), &expired] {
            let preparing = |model: &mut Model| {
                setup(model);
                model.preparing = true;
            };
            assert_eq!(situation_of(&preparing, true, false), Situation::Preparing);
        }
    }

    #[test]
    fn the_line_beside_the_button() {
        let alt = offline("Alt_01");
        let line = |situation: Situation, connect| line(&situation, connect, "redescreen.com");
        assert_eq!(line(Situation::Ready(alt.clone()), true).as_deref(), Some("Abre como Alt_01. Conexão direta com redescreen.com"));
        assert_eq!(line(Situation::Ready(alt.clone()), false).as_deref(), Some("Abre como Alt_01. Iniciar pelo menu principal"));
        let playing = Some("Alt_01 já está com o jogo aberto. Escolha outra conta no canto para abrir mais um.");
        assert_eq!(line(Situation::Playing(alt.clone()), true).as_deref(), playing);
        assert_eq!(line(Situation::Playing(alt.clone()), false).as_deref(), playing);
        assert_eq!(line(Situation::LoginAgain(alt.clone()), true).as_deref(), Some("A sessão de Alt_01 expirou."));
        assert_eq!(line(Situation::Preparing, true), None);
        assert_eq!(line(Situation::Loading, true), None);
        assert_eq!(line(Situation::SignIn(SignIn::Choose), true), None);
    }

    #[test]
    fn the_shared_folder_line_needs_two_games_of_one_instance() {
        let (a, b, c) = (offline("Alt_01"), offline("Alt_02"), offline("Alt_03"));
        assert!(!shares_folder(&[]));
        assert!(!shares_folder(&[started("rede-screen", &a, 1, 0)]));
        // Two instances of one Minecraft version are two folders.
        assert!(!shares_folder(&[started("rede-screen", &a, 1, 0), started("criativo", &b, 2, 0)]));
        assert!(shares_folder(&[started("rede-screen", &a, 1, 0), started("rede-screen", &b, 2, 0)]));
        assert!(shares_folder(&[started("criativo", &a, 1, 0), started("rede-screen", &b, 2, 0), started("criativo", &c, 3, 0)]));
    }

    #[test]
    fn open_games_name_their_instance() {
        assert_eq!(detail("Rede Screen", "1.21.11", Duration::from_secs(20)), "Rede Screen · 1.21.11 · agora");
        assert_eq!(detail("Minecraft 1.21.10", "1.21.10", Duration::from_secs(3 * 60)), "Minecraft 1.21.10 · há 3 min");
    }

    #[test]
    fn the_play_screen_picks_an_instance_instead_of_a_version() {
        let (mut harness, sent) = recording(|app| {
            with_accounts(app, &[offline("Alt_01")]);
            with_instances(app, &[instance("rede-screen", "Rede Screen", "1.21.11"), instance("criativo", "Criativo", "1.20.1")]);
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Versão do Minecraft"), 0);
        assert_eq!(count(&harness, "Instância"), 1);
        let play = button(&harness, "Jogar no Screen").rect();
        let chooser = harness.get_by_role(Role::ComboBox).rect();
        assert!(chooser.left() > play.right() && chooser.top() < play.bottom());
        assert_eq!(harness.get_by_role(Role::ComboBox).value().as_deref(), Some("Rede Screen · 1.21.11"));

        harness.get_by_role(Role::ComboBox).click();
        harness.run_steps(3);
        harness.get_by_label("Criativo · 1.20.1").click();
        harness.run_steps(3);
        assert!(matches!(sent.borrow().as_slice(), [Command::SelectInstance(id)] if id == "criativo"), "{:?}", sent.borrow());
    }

    #[test]
    fn the_hero_names_the_instance_and_counts_its_mods() {
        let mut harness = harness(window, |app| with_instances(app, &[instance("criativo", "Criativo", "1.20.1")]));
        harness.run_steps(2);
        assert_eq!(count(&harness, "Criativo"), 2, "sidebar and hero");
        assert_eq!(count(&harness, "Fabric  1.20.1    ·    0 mods"), 1, "the pack has nothing for this version");

        let mut harness = self::harness(window, |_| {});
        harness.run_steps(2);
        assert_eq!(count(&harness, "Rede Screen"), 2, "sidebar and hero");
        assert!(harness.query_by_label_contains("Fabric  1.21.11    ·    ").is_some());
        assert_eq!(count(&harness, "Fabric  1.21.11    ·    0 mods"), 0, "what the pack will install counts before the first play");
    }

    #[test]
    fn an_instance_outside_the_pack_opens_at_the_menu() {
        let account = offline("Alt_01");
        let wanted = account.uuid;
        let (mut harness, sent) = recording(move |app| {
            with_accounts(app, &[account]);
            with_instances(app, &[instance("antiga", "Antiga", "1.20.1")]);
            app.model.config.connect_on_launch = true;
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Jogar no Screen"), 0);
        assert_eq!(count(&harness, OUTSIDE), 1);
        assert_eq!(count(&harness, "Abre como Alt_01. Iniciar pelo menu principal"), 1);
        assert!(!is_enabled(&harness.get_by_role(Role::Switch)));

        harness.get_by_role(Role::Switch).click();
        harness.run_steps(2);
        assert!(app(&mut harness).model.config.connect_on_launch, "what was chosen for the network's instances stays");

        button(&harness, "Abrir Minecraft").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::Play { account, connect: false }] if *account == wanted), "{:?}", sent.borrow());
    }

    #[test]
    fn without_an_instance_yet_there_is_no_play_button() {
        let mut harness = harness(window, |app| {
            with_accounts(app, &[offline("Alt_01")]);
            with_instances(app, &[]);
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Preparando…"), 1);
        for gone in ["Jogar no Screen", "Abrir Minecraft", "Entrar com Microsoft"] {
            assert_eq!(count(&harness, gone), 0, "{gone}");
        }
    }

    #[test]
    fn play_screen_while_preparing() {
        let mut harness = harness(window, |app| {
            with_accounts(app, &[offline("Alt_01")]);
            app.model.preparing = true;
            app.model.progress = Some(Progress { label: "Baixando o jogo".into(), done: 3, total: 84 });
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Baixando o jogo…"), 1);
        assert_eq!(count(&harness, "3 de 84"), 1);
        assert_eq!(count(&harness, "Jogar no Screen"), 0);
        assert_eq!(count(&harness, "Abre como Alt_01. Conexão direta com redescreen.com"), 0);
    }

    #[test]
    fn an_expired_session_asks_to_log_in_again() {
        let mut harness = harness(window, |app| {
            let account = microsoft(1, "Jogador");
            app.model.expired.insert(account.uuid);
            with_accounts(app, &[account]);
        });
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Entrar de novo")));
        assert_eq!(count(&harness, "A sessão de Jogador expirou."), 1);
        for gone in ["Copiar o link", PAGE_OPEN, "Entrar com Microsoft", "Jogar offline", "Jogar no Screen"] {
            assert_eq!(count(&harness, gone), 0, "{gone}");
        }
    }

    #[test]
    fn an_expired_session_with_the_login_page_open() {
        let mut harness = harness(window, |app| {
            let account = microsoft(1, "Jogador");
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
            let accounts = [offline("Alt_01"), offline("Alt_02")];
            with_accounts(app, &accounts);
            app.model.apply(Event::Games(vec![game(1, &accounts[0])]));
        });
        harness.run_steps(2);
        assert!(!is_enabled(&button(&harness, "Jogar no Screen")));
        assert_eq!(count(&harness, "Alt_01 já está com o jogo aberto. Escolha outra conta no canto para abrir mais um."), 1);
        assert_eq!(count(&harness, "Fechar jogo"), 1, "only the game's row in Abertos agora");
        assert_eq!(count(&harness, "Jogando…"), 0);
    }

    #[test]
    fn a_free_account_with_direct_connection() {
        let mut harness = harness(window, |app| {
            let accounts = [offline("Alt_01"), offline("Alt_02")];
            with_accounts(app, &accounts);
            app.model.config.connect_on_launch = true;
            app.model.apply(Event::Games(vec![game(1, &accounts[1])]));
        });
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Jogar no Screen")));
        assert_eq!(count(&harness, "Abre como Alt_01. Conexão direta com redescreen.com"), 1);
        assert_eq!(count(&harness, "Abrir Minecraft"), 0);
    }

    #[test]
    fn a_free_account_without_direct_connection() {
        let mut harness = harness(window, |app| {
            with_accounts(app, &[offline("Alt_01")]);
            app.model.config.connect_on_launch = false;
        });
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Abrir Minecraft")));
        assert_eq!(count(&harness, "Abre como Alt_01. Iniciar pelo menu principal"), 1);
        assert_eq!(count(&harness, "Jogar no Screen"), 0);
    }

    #[test]
    fn no_open_games_card_without_a_game() {
        let mut harness = harness(window, |app| with_accounts(app, &[offline("Alt_01")]));
        harness.run_steps(2);
        assert_eq!(count(&harness, "Abertos agora"), 0);
        assert_eq!(count(&harness, "Fechar jogo"), 0);
    }

    #[test]
    fn the_open_games_card_lists_each_game() {
        let mut harness = harness(window, |app| {
            let accounts = [offline("Alt_01"), microsoft(1, "Jogador"), offline("Alt_02")];
            with_accounts(app, &accounts);
            let other = GameInfo { instance_name: "Minecraft 1.21.10".into(), mc_version: "1.21.10".into(), ..started("minecraft-1-21-10", &accounts[2], 2, 0) };
            app.model.apply(Event::Games(vec![started("rede-screen", &accounts[1], 1, 3), other]));
            app.model.error = Some("sem internet".into());
        });
        harness.run_steps(2);
        // The banner's button dismisses the message; only the rows' close a game.
        button(&harness, "Fechar");
        assert_eq!(count(&harness, "Abertos agora"), 1);
        assert_eq!(count(&harness, "Jogador"), 1);
        assert_eq!(count(&harness, "Alt_02"), 1);
        assert_eq!(count(&harness, "offline"), 1, "only the offline account's game is tagged");
        assert_eq!(count(&harness, "Rede Screen · 1.21.11 · há 3 min"), 1);
        assert_eq!(count(&harness, "Minecraft 1.21.10 · agora"), 1);
        assert_eq!(harness.query_all_by_role_and_label(Role::Button, "Fechar jogo").count(), 2);
        assert_eq!(count(&harness, SHARED), 0, "games of different instances share nothing");
    }

    #[test]
    fn games_of_one_instance_are_told_they_share_the_folder() {
        let mut harness = harness(window, |app| {
            let accounts = [offline("Alt_01"), offline("Alt_02")];
            with_accounts(app, &accounts);
            app.model.apply(Event::Games(vec![game(1, &accounts[0]), game(2, &accounts[1])]));
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, SHARED), 1);
        assert_eq!(count(&harness, "offline"), 2);
    }

    #[test]
    fn fechar_jogo_closes_only_its_own_game() {
        let (mut harness, sent) = recording(|app| {
            let accounts = [offline("Alt_01"), offline("Alt_02")];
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
    fn play_sends_the_selected_account_and_the_connect_flag() {
        let accounts = [offline("Alt_01"), offline("Alt_02")];
        let wanted = accounts[1].uuid;
        let (mut harness, sent) = recording(move |app| {
            with_accounts(app, &accounts);
            app.model.accounts.selected = Some(accounts[1].uuid);
            app.model.config.connect_on_launch = false;
        });
        harness.run_steps(2);
        assert!(sent.borrow().is_empty(), "nothing is sent before a click");
        button(&harness, "Abrir Minecraft").click();
        harness.run_steps(2);
        assert!(
            matches!(sent.borrow().as_slice(), [Command::Play { account, connect: false }] if *account == wanted),
            "{:?}",
            sent.borrow()
        );
    }

    #[test]
    fn play_with_direct_connection_says_so() {
        let account = offline("Alt_01");
        let wanted = account.uuid;
        let (mut harness, sent) = recording(move |app| with_accounts(app, &[account]));
        harness.run_steps(2);
        button(&harness, "Jogar no Screen").click();
        harness.run_steps(2);
        assert!(matches!(sent.borrow().as_slice(), [Command::Play { account, connect: true }] if *account == wanted), "{:?}", sent.borrow());
    }

    #[test]
    fn entrar_de_novo_asks_for_the_login() {
        let (mut harness, sent) = recording(|app| {
            let account = microsoft(1, "Jogador");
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
            let account = offline("Alt_01");
            with_accounts(app, std::slice::from_ref(&account));
            app.model.apply(Event::Games(vec![game(1, &account)]));
        });
        harness.run_steps(2);
        button(&harness, "Jogar no Screen").click();
        harness.run_steps(2);
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());
    }

    #[test]
    fn play_screen_without_an_account() {
        let mut harness = harness(window, |_| {});
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Entrar com Microsoft")));
        assert!(is_enabled(&button(&harness, "Jogar offline")));
        assert_eq!(count(&harness, "Use a conta vinculada ao Minecraft Java."), 1);
        button(&harness, "Sem conta");
        assert_eq!(harness.query_all_by_role(Role::TextInput).count(), 0, "the nick field waits for Jogar offline");
    }

    #[test]
    fn play_screen_with_the_offline_form_and_a_short_nick() {
        let mut harness = harness(window, |app| {
            app.offline_form = true;
            app.nick_text = "ab".into();
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, LENGTH), 1);
        assert!(!is_enabled(&button(&harness, "Criar conta")));
        button(&harness, "Cancelar");
        assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("ab"));
        assert_eq!(count(&harness, LINKED), 0, "the form takes the hint's place");
        assert_eq!(count(&harness, "Jogar offline"), 0, "the form is already open");
        button(&harness, "Entrar com Microsoft");
    }

    #[test]
    fn the_login_link_stays_while_the_offline_form_is_open() {
        let mut harness = harness(window, |app| {
            app.offline_form = true;
            app.model.login_url = Some(URL.into());
        });
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Copiar o link")));
        assert_eq!(count(&harness, PAGE_OPEN), 1);
        assert_eq!(count(&harness, LINKED), 0);
        nick_field(&harness);
    }

    #[test]
    fn the_login_link_without_an_account() {
        let mut harness = harness(window, |app| app.model.login_url = Some(URL.into()));
        harness.run_steps(2);
        button(&harness, "Copiar o link");
        button(&harness, "Jogar offline");
        assert_eq!(count(&harness, PAGE_OPEN), 1);
        assert_eq!(count(&harness, LINKED), 0);
    }

    #[test]
    fn play_screen_with_an_offline_account() {
        let mut harness = harness(window, |app| with_accounts(app, &[offline("Alt_01")]));
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Jogar no Screen")));
        button(&harness, "Alt_01");
        assert_eq!(count(&harness, "Entrar com Microsoft"), 0);
        assert_eq!(count(&harness, "Jogar offline"), 0);
    }

    #[test]
    fn play_screen_without_microsoft_login() {
        let mut harness = harness(window, |app| app.microsoft_login = false);
        harness.run_steps(2);
        assert_eq!(count(&harness, "Entrar com Microsoft"), 0);
        assert_eq!(count(&harness, "Jogar offline"), 0);
        assert_eq!(count(&harness, NO_MICROSOFT), 1);
        nick_field(&harness);
        assert!(!is_enabled(&button(&harness, "Criar conta")), "an empty nick can't be used");
        assert_eq!(count(&harness, LENGTH), 0, "no complaint before anything is typed");
    }

    #[test]
    fn play_screen_without_microsoft_login_and_an_accented_nick() {
        let mut harness = harness(window, |app| {
            app.microsoft_login = false;
            app.nick_text = "João".into();
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, CHARACTERS), 1);
        assert!(!is_enabled(&button(&harness, "Criar conta")));
    }

    #[test]
    fn play_screen_without_microsoft_login_and_an_offline_account() {
        let mut harness = harness(window, |app| {
            app.microsoft_login = false;
            with_accounts(app, &[offline("Alt_01")]);
        });
        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Jogar no Screen")));
        assert_eq!(count(&harness, NO_MICROSOFT), 0);
    }

    #[test]
    fn typing_an_accented_nick_shows_the_characters_message() {
        let mut harness = harness(window, |app| app.offline_form = true);
        harness.run_steps(2);
        nick_field(&harness).click();
        harness.run_steps(2);
        nick_field(&harness).type_text("João");
        harness.run_steps(2);
        assert_eq!(count(&harness, CHARACTERS), 1);
        assert!(!is_enabled(&button(&harness, "Criar conta")));
    }

    #[test]
    fn creating_an_offline_account_from_the_play_screen() {
        let mut harness = harness(window, |_| {});
        harness.run_steps(2);
        button(&harness, "Jogar offline").click();
        harness.run_steps(2);
        assert!(app(&mut harness).offline_form);

        nick_field(&harness).click();
        harness.run_steps(2);
        nick_field(&harness).type_text(" Alt_01 ");
        harness.run_steps(2);
        button(&harness, "Criar conta").click();
        step_until(&mut harness, |app| app.model.selected_account().is_some());

        let app = app(&mut harness);
        assert!(!app.offline_form);
        assert_eq!(app.nick_text, "");
        let saved = app.saved_accounts();
        let account = saved.selected().expect("an account is selected");
        assert_eq!((account.name.as_str(), account.kind), ("Alt_01", AccountKind::Offline));
        assert_eq!(saved.accounts.len(), 1);

        harness.run_steps(2);
        assert!(is_enabled(&button(&harness, "Jogar no Screen")));
        button(&harness, "Alt_01");
    }

    #[test]
    fn enter_in_the_nick_field_creates_the_account() {
        let mut harness = harness(window, |app| app.microsoft_login = false);
        harness.run_steps(2);
        nick_field(&harness).click();
        harness.run_steps(2);
        nick_field(&harness).type_text("Alt_02");
        harness.run_steps(2);
        harness.key_press(egui::Key::Enter);
        step_until(&mut harness, |app| app.model.selected_account().is_some());

        let saved = app(&mut harness).saved_accounts();
        assert_eq!(saved.selected().map(|account| account.name.as_str()), Some("Alt_02"));
    }

    #[test]
    fn cancel_closes_the_form_and_forgets_the_nick() {
        let mut harness = harness(window, |app| {
            app.offline_form = true;
            app.nick_text = "Alt".into();
        });
        harness.run_steps(2);
        button(&harness, "Cancelar").click();
        harness.run_steps(2);
        let app = app(&mut harness);
        assert!(!app.offline_form);
        assert_eq!(app.nick_text, "");
    }
}
