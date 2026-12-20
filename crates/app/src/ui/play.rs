//! The first screen: the big button and the two choices that matter.

use eframe::egui::{self, Align, Layout};
use launcher::backend::Command;

use super::{App, accounts};
use crate::theme;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        hero(app, ui);
        ui.add_space(6.0);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| action(app, ui));
        });
        ui.add_space(6.0);
        options(app, ui);
        ui.add_space(14.0);
    });
}

fn hero(app: &App, ui: &mut egui::Ui) {
    let mods = app.model.lock.as_ref().map_or(app.pack.mods.len(), |lock| lock.entries.len());
    theme::hero(ui, &app.art.hero, |ui| {
        ui.set_width(ui.available_width());
        ui.add_space(82.0);
        ui.label(theme::bold("MINECRAFT  /  JAVA EDITION", 12.5).color(theme::PRIMARY));
        ui.label(theme::bold(&app.pack.server.name, 40.0));
        let unit = if mods == 1 { "mod" } else { "mods" };
        ui.label(theme::bold(format!("Fabric  {}    ·    {mods} {unit}", app.mc_version()), 15.0));
    });
}

fn action(app: &mut App, ui: &mut egui::Ui) {
    let selected = app.model.selected_account().map(|account| account.uuid);
    let open_game = selected.and_then(|uuid| app.model.game_of(uuid)).map(|game| game.id);
    match open_game {
        _ if app.model.preparing => {
            ui.vertical(|ui| {
                let Some(progress) = app.model.progress.clone() else {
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
        },
        Some(id) => {
            if ui.add(theme::hero_quiet_button("Fechar jogo")).clicked() {
                app.backend.send(Command::Kill(id));
            }
            ui.label(theme::bold("Jogando…", 17.0));
            hint(ui, "O Minecraft está aberto. Boa partida!");
        },
        None if needs_login(app) => sign_in(app, ui),
        None => {
            if ui.add(theme::hero_button(if app.model.config.connect_on_launch { "Jogar no Screen" } else { "Abrir Minecraft" }, 200.0)).clicked()
                && let Some(account) = selected
            {
                app.backend.send(Command::Play { account, connect: app.model.config.connect_on_launch });
            }
            let hint = if app.model.config.connect_on_launch {
                format!("Conexão direta com {}", app.pack.server.address)
            } else {
                "Iniciar pelo menu principal".to_string()
            };
            self::hint(ui, &hint);
        },
    }
}

/// No account to play with: none selected, or its session ended.
fn needs_login(app: &App) -> bool {
    app.model.selected_account().is_none_or(|account| app.model.needs_login(account.uuid))
}

/// What the card offers when there is no account to play with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SignIn {
    /// The selected Microsoft account's session ended.
    LoginAgain,
    /// No account yet: Microsoft or offline.
    Choose,
    /// No account yet, and the nick field is open.
    ChooseOffline,
    /// This build has no Microsoft login: a nick is the only way in.
    NickOnly,
}

fn sign_in_kind(has_account: bool, microsoft_login: bool, offline_form: bool) -> SignIn {
    match (microsoft_login, has_account, offline_form) {
        (false, _, _) => SignIn::NickOnly,
        (true, true, _) => SignIn::LoginAgain,
        (true, false, false) => SignIn::Choose,
        (true, false, true) => SignIn::ChooseOffline,
    }
}

fn sign_in(app: &mut App, ui: &mut egui::Ui) {
    let kind = sign_in_kind(app.model.selected_account().is_some(), app.microsoft_login, app.offline_form);
    if kind == SignIn::NickOnly {
        ui.vertical(|ui| {
            hint(ui, "Escolha um nick para jogar. O login com a Microsoft chega numa próxima versão.");
            accounts::nick_form(app, ui, "Criar conta");
        });
        return;
    }

    // The nick field goes under the buttons: on one line with them it would
    // not fit a narrow window.
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            if ui.add(theme::hero_button("Entrar com Microsoft", 240.0)).clicked() {
                app.backend.send(Command::Login);
            }
            if kind != SignIn::LoginAgain && ui.add(theme::hero_quiet_button("Jogar offline")).clicked() {
                app.offline_form = true;
            }
            if kind != SignIn::ChooseOffline {
                login_hint(app, ui);
            }
        });
        if kind == SignIn::ChooseOffline {
            ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                if accounts::nick_form(app, ui, "Criar conta") {
                    app.offline_form = false;
                }
                if ui.add(egui::Button::new(theme::muted("Cancelar", 14.0)).frame(false)).clicked() {
                    app.offline_form = false;
                    app.nick_text.clear();
                }
            });
        }
    });
}

/// Next to the Microsoft button: what to do, or how to get back to the page.
fn login_hint(app: &App, ui: &mut egui::Ui) {
    match app.model.login_url.clone() {
        Some(url) => {
            if ui.add(theme::hero_quiet_button("Copiar o link")).clicked() {
                ui.ctx().copy_text(url);
            }
            hint(ui, "Abri a página da Microsoft no navegador. É só terminar por lá!");
        },
        None => {
            hint(ui, "Use a conta vinculada ao Minecraft Java.");
        },
    }
}

/// The line next to the big button; it wraps instead of pushing the card wider.
fn hint(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(theme::text(text, 14.0)).wrap());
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

fn options(app: &mut App, ui: &mut egui::Ui) {
    let unlocked = !app.model.preparing;
    let current = app.mc_version();
    let mut chosen = current.clone();
    let mut connect = app.model.config.connect_on_launch;
    let address = app.pack.server.address.clone();

    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        option(ui, "Versão do Minecraft", "Cada versão tem a própria pasta, com mundos e opções.", |ui| {
            ui.add_enabled_ui(unlocked, |ui| {
                egui::ComboBox::from_id_salt("versao").width(120.0).selected_text(&current).show_ui(ui, |ui| {
                    for version in &app.pack.versions {
                        ui.selectable_value(&mut chosen, version.clone(), version);
                    }
                });
            });
        });
        ui.separator();
        option(ui, "Entrar direto no servidor", &format!("O jogo abre e já conecta em {address}."), |ui| {
            ui.add_enabled_ui(unlocked, |ui| toggle(ui, &mut connect, "Entrar direto no servidor"));
        });
    });

    if chosen != current {
        app.model.config.version = Some(chosen);
        app.save_config();
        app.backend.send(Command::LoadMods);
    }
    if connect != app.model.config.connect_on_launch {
        app.model.config.connect_on_launch = connect;
        app.save_config();
    }
}

/// An on/off switch.
fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) {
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
    use eframe::egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;
    use launcher::accounts::AccountKind;

    use super::*;
    use crate::ui::testing::{app, button, count, harness, is_enabled, microsoft, nick_field, offline, step_until, window, with_accounts};

    const LENGTH: &str = "O nick precisa ter de 3 a 16 caracteres.";
    const CHARACTERS: &str = "Use só letras sem acento, números e _.";
    const NO_MICROSOFT: &str = "Escolha um nick para jogar. O login com a Microsoft chega numa próxima versão.";

    #[test]
    fn what_the_card_offers_without_an_account() {
        assert_eq!(sign_in_kind(false, true, false), SignIn::Choose);
        assert_eq!(sign_in_kind(false, true, true), SignIn::ChooseOffline);
        assert_eq!(sign_in_kind(true, true, false), SignIn::LoginAgain);
        assert_eq!(sign_in_kind(true, true, true), SignIn::LoginAgain);
        for (has_account, offline_form) in [(false, false), (false, true), (true, false)] {
            assert_eq!(sign_in_kind(has_account, false, offline_form), SignIn::NickOnly);
        }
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
        assert_eq!(count(&harness, "Use a conta vinculada ao Minecraft Java."), 0, "the form takes the hint's place");
        button(&harness, "Entrar com Microsoft");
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
    fn an_expired_microsoft_account_asks_for_the_login_again() {
        let mut harness = harness(window, |app| {
            let account = microsoft(1, "Jogador");
            app.model.expired.insert(account.uuid);
            with_accounts(app, &[account]);
        });
        harness.run_steps(2);
        button(&harness, "Entrar com Microsoft");
        assert_eq!(count(&harness, "Jogar offline"), 0);
        assert_eq!(count(&harness, "Jogar no Screen"), 0);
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
