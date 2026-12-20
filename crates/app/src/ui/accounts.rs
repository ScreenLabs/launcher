//! The accounts: the menu behind the pill at the top right, the Settings
//! card, and the nick field that creates an offline account.

use eframe::egui::{self, Align, Align2, Color32, Layout, Margin, RectAlign, Sense, UiBuilder};
use launcher::{
    accounts::{AccountKind, Accounts},
    backend::Command,
};
use uuid::Uuid;

use super::{App, Icon, Tab, model::Model, pill_frame, settings, tag};
use crate::theme;

const MENU_WIDTH: f32 = 250.0;
const MODAL_WIDTH: f32 = 380.0;
const OFFLINE_NOTE: &str = "Só um nick, sem senha. Não entra em servidor com autenticação ligada.";
pub(super) const NICK_HINT: &str = "Nick, de 3 a 16 caracteres";

/// The pill at the top right and the menu it opens. Laid out from the right.
pub fn menu(app: &mut App, ui: &mut egui::Ui) {
    let label = pill_label(&app.model);
    let head = app.model.selected_account().and_then(|account| app.heads.get(&account.uuid)).cloned();
    let mut pill = pill_frame().begin(ui);
    // The whole pill is the button: pressing on the name must not start selecting it.
    pill.content_ui.style_mut().interaction.selectable_labels = false;
    pill.content_ui.spacing_mut().item_spacing.x = 7.0;
    pill.content_ui.horizontal(|ui| match &label {
        // Laid out from the right: the name goes in first so it ends up after the square.
        PillLabel::Account { initial, name } => {
            ui.label(theme::bold(name, 13.5));
            avatar(ui, 20.0, head.as_ref(), initial);
        },
        PillLabel::NoAccount => {
            ui.label(theme::muted("Sem conta", 13.5));
        },
    });
    let response = pill.allocate_space(ui).interact(Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.text()));
    if response.hovered() {
        pill.frame.fill = theme::FILL_2;
    }
    pill.paint(ui);

    egui::Popup::menu(&response).align(RectAlign::BOTTOM_END).gap(6.0).show(|ui| menu_items(app, ui));
}

/// What the menu lists, top to bottom. Every choice closes it.
fn menu_items(app: &mut App, ui: &mut egui::Ui) {
    ui.set_width(MENU_WIDTH);
    for row in rows(&app.model) {
        let head = app.heads.get(&row.uuid).cloned();
        if menu_row(ui, &row, head.as_ref()).clicked() {
            app.backend.send(Command::SelectAccount(row.uuid));
            ui.close();
        }
    }
    ui.separator();
    if app.microsoft_login && ui.button("+ Conta Microsoft").clicked() {
        app.backend.send(Command::Login);
        ui.close();
    }
    if ui.button("+ Conta offline").clicked() {
        app.open_offline_modal();
        ui.close();
    }
    if ui.button("Gerenciar contas").clicked() {
        app.tab = Tab::Settings;
        ui.close();
    }
}

/// One account in the menu: the mark, the head, the name, a dot while its game
/// is open, and its tag on the right. The whole line is the button.
fn menu_row(ui: &mut egui::Ui, row: &Row, head: Option<&egui::TextureHandle>) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, row.selected, &row.name));
    if response.hovered() {
        ui.painter().rect_filled(rect, 8.0, theme::FILL_2);
    }
    let inside = rect.shrink2(egui::vec2(10.0, 0.0));
    let mut line = ui.new_child(UiBuilder::new().max_rect(inside).layout(Layout::left_to_right(Align::Center)));
    // A selectable label senses clicks and sits on top of the row, so a click
    // on the name or the tag would select text instead of the account.
    line.style_mut().interaction.selectable_labels = false;
    line.spacing_mut().item_spacing.x = 7.0;
    check_mark(&mut line, row.selected);
    avatar(&mut line, 18.0, head, &initial(&row.name));
    line.label(theme::bold(&row.name, 14.0));
    if row.playing {
        theme::dot(&mut line, theme::GOOD);
    }
    if let Some(tag) = row.tag {
        line.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(theme::bold(tag.text(), 12.5).color(tag.color()));
        });
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The account's face: the head of its skin, or its initial on orange while
/// there is none (no skin, or not fetched yet).
fn avatar(ui: &mut egui::Ui, side: f32, head: Option<&egui::TextureHandle>, initial: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), Sense::hover());
    match head {
        Some(head) => theme::paint_texture(ui, head, rect, (side * 0.25) as u8),
        None => {
            ui.painter().rect_filled(rect, side * 0.3, theme::PRIMARY);
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, initial, theme::bold_font(side * 0.6), theme::ON_INK);
        },
    }
}

/// The letter that stands for an account without a head.
fn initial(name: &str) -> String {
    name.chars().next().unwrap_or('?').to_uppercase().to_string()
}

/// `✓` beside the selected account; the same room left empty beside the others,
/// so the names line up.
fn check_mark(ui: &mut egui::Ui, selected: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(14.0), Sense::hover());
    if selected {
        Icon::Check.paint(ui.painter(), rect, theme::PRIMARY);
    }
}

/// The "Contas" card of the Settings screen.
pub fn settings_card(app: &mut App, ui: &mut egui::Ui) {
    let rows = rows(&app.model);
    let login_url = app.model.login_url.clone();
    let preparing = app.model.preparing;
    let mut remove = None;
    let mut login = false;
    let mut offline = false;
    settings::section(ui, "Contas", "A conta marcada é a que o botão Jogar usa.", |_| {}, |ui| {
        ui.add_space(4.0);
        if rows.is_empty() {
            ui.label(theme::muted("Nenhuma conta ainda.", 13.5));
        }
        for row in &rows {
            ui.horizontal(|ui| {
                check_mark(ui, row.selected);
                ui.label(theme::bold(&row.name, 14.5));
                if let Some(kind) = row.tag {
                    tag(ui, kind.text(), kind.color());
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // While a game is being prepared the backend refuses to
                    // remove its account, and the window can't tell which one it is.
                    let why = if preparing { "Espere o jogo terminar de abrir" } else { "Feche o jogo dessa conta primeiro" };
                    let button =
                        ui.add_enabled(!row.playing && !preparing, egui::Button::new("Remover")).on_disabled_hover_text(why);
                    if button.clicked() {
                        remove = Some(row.uuid);
                    }
                });
            });
        }
        ui.separator();
        if app.microsoft_login {
            login = ui.button("Adicionar conta Microsoft").clicked();
            if let Some(url) = &login_url {
                ui.horizontal(|ui| login_link(ui, url));
            }
        }
        offline = ui.button("Adicionar conta offline").clicked();
    });
    if offline {
        app.open_offline_modal();
    }
    if let Some(uuid) = remove {
        app.backend.send(Command::RemoveAccount(uuid));
    }
    if login {
        app.backend.send(Command::Login);
    }
}

/// The window that creates an offline account, over whatever screen is
/// showing: a nick and its button. Enter counts as the button. "Cancelar", Esc
/// or a click outside close it with nothing done.
pub fn offline_modal(app: &mut App, ui: &egui::Ui) {
    if !app.offline_modal {
        return;
    }
    let focus = std::mem::take(&mut app.focus_nick);
    let frame = egui::Frame::popup(ui.style()).inner_margin(Margin::same(22)).corner_radius(18);
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("offline-account")).frame(frame).show(ui.ctx(), |ui| {
        ui.set_width(MODAL_WIDTH);
        ui.label(theme::bold("Conta offline", 20.0));
        ui.add(egui::Label::new(theme::muted(OFFLINE_NOTE, 13.5)).wrap());
        ui.add_space(12.0);
        // The form works on `nick_text`: for as long as it is drawn, that is this window's text.
        std::mem::swap(&mut app.nick_text, &mut app.modal_nick);
        close |= nick_form(app, ui, "Adicionar", focus);
        std::mem::swap(&mut app.nick_text, &mut app.modal_nick);
        ui.add_space(8.0);
        close |= ui.add(egui::Button::new(theme::muted("Cancelar", 14.0)).frame(false)).clicked();
    });
    if close || modal.should_close() {
        app.offline_modal = false;
        app.modal_nick.clear();
    }
}

/// While the Microsoft page is open: its link, for when the browser did not
/// show up, and what to do there.
pub fn login_link(ui: &mut egui::Ui, url: &str) {
    if ui.add(theme::hero_quiet_button("Copiar o link")).clicked() {
        ui.ctx().copy_text(url.to_string());
    }
    ui.add(egui::Label::new(theme::text("Abri a página da Microsoft no navegador. É só terminar por lá!", 14.0)).wrap());
}

/// A nick field and a `button` that creates an offline account with it.
/// Enter in the field counts as the button. True when an account was asked for.
/// `focus` brings the field into view and puts the typing there.
pub fn nick_form(app: &mut App, ui: &mut egui::Ui, button: &str, focus: bool) -> bool {
    let mut submitted = false;
    ui.vertical(|ui| {
        let check = ui
            .horizontal(|ui| {
                let field = egui::TextEdit::singleline(&mut app.nick_text)
                    .hint_text(NICK_HINT)
                    .margin(Margin::symmetric(12, 8))
                    .desired_width(220.0);
                let field = ui.add(field);
                if focus {
                    field.request_focus();
                    field.scroll_to_me(Some(Align::Center));
                }
                let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                let check = nick_check(&app.model.accounts, &app.nick_text);
                let clicked = ui.add_enabled(check.ready, theme::primary_button(button)).clicked();
                submitted = check.ready && (clicked || entered);
                if entered && !check.ready {
                    // Enter on a nick that can't be used: keep typing.
                    field.request_focus();
                }
                check
            })
            .inner;
        if let Some(message) = check.message {
            ui.label(theme::text(message, 13.0).color(theme::BAD));
        }
    });
    if !submitted {
        return false;
    }
    let nick = app.nick_text.trim().to_string();
    app.backend.send(Command::AddOffline(nick));
    app.nick_text.clear();
    true
}

/// What the pill at the top right says.
#[derive(Debug, PartialEq, Eq)]
enum PillLabel {
    Account { initial: String, name: String },
    NoAccount,
}

impl PillLabel {
    fn text(&self) -> &str {
        match self {
            PillLabel::Account { name, .. } => name,
            PillLabel::NoAccount => "Sem conta",
        }
    }
}

fn pill_label(model: &Model) -> PillLabel {
    match model.selected_account() {
        Some(account) => PillLabel::Account {
            initial: initial(&account.name),
            name: account.name.clone(),
        },
        None => PillLabel::NoAccount,
    }
}

/// One account as the menu and the Settings card show it.
#[derive(Debug, PartialEq, Eq)]
struct Row {
    uuid: Uuid,
    name: String,
    /// The one the Play button uses.
    selected: bool,
    /// It has a game open, so it can't be removed.
    playing: bool,
    tag: Option<Tag>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tag {
    Offline,
    /// A Microsoft account whose session ended.
    LoginAgain,
}

impl Tag {
    fn text(self) -> &'static str {
        match self {
            Tag::Offline => "offline",
            Tag::LoginAgain => "entre de novo",
        }
    }

    fn color(self) -> Color32 {
        match self {
            Tag::Offline => theme::MUTED,
            Tag::LoginAgain => theme::BAD,
        }
    }
}

/// The accounts in the order of the list. Only Microsoft sessions expire,
/// so an account has one tag at most.
fn rows(model: &Model) -> Vec<Row> {
    let selected = model.selected_account().map(|account| account.uuid);
    model
        .accounts
        .accounts
        .iter()
        .map(|account| Row {
            uuid: account.uuid,
            name: account.name.clone(),
            selected: selected == Some(account.uuid),
            playing: model.game_of(account.uuid).is_some(),
            tag: match account.kind {
                AccountKind::Offline => Some(Tag::Offline),
                AccountKind::Microsoft if model.needs_login(account.uuid) => Some(Tag::LoginAgain),
                AccountKind::Microsoft => None,
            },
        })
        .collect()
}

/// What the nick form says about what is typed.
#[derive(Debug, PartialEq, Eq)]
struct NickCheck {
    /// Why the nick can't be used; nothing while the field is empty.
    message: Option<String>,
    /// The button is enabled.
    ready: bool,
}

fn nick_check(accounts: &Accounts, typed: &str) -> NickCheck {
    let problem = accounts.nick_problem(typed);
    NickCheck {
        message: problem.filter(|_| !typed.is_empty()).map(|problem| problem.to_string()),
        ready: problem.is_none(),
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{
        CursorIcon,
        accesskit::{Role, Toggled},
    };
    use egui_kittest::{
        Harness,
        kittest::{NodeT, Queryable},
    };
    use launcher::accounts::Account;

    use super::*;
    use crate::ui::testing::{
        TestApp, app, button, click_at, count, cursor, game, harness, is_enabled, microsoft, nick_field, offline, press_at, release_at,
        step_until, text, window, with_accounts,
    };

    const LENGTH: &str = "O nick precisa ter de 3 a 16 caracteres.";
    const CHARACTERS: &str = "Use só letras sem acento, números e _.";
    const TAKEN: &str = "Já existe uma conta com esse nome.";

    /// An offline account (selected), a Microsoft one whose session ended and
    /// a Microsoft one with a game open.
    fn three_accounts(app: &mut App) -> [Account; 3] {
        let accounts = [offline("Alt_01"), microsoft(1, "Jogador"), microsoft(2, "Outro")];
        with_accounts(app, &accounts);
        app.model.expired.insert(accounts[1].uuid);
        app.model.games = vec![game(1, &accounts[2])];
        accounts
    }

    fn check(message: Option<&str>, ready: bool) -> NickCheck {
        NickCheck { message: message.map(str::to_string), ready }
    }

    #[test]
    fn the_nick_form_says_what_is_wrong() {
        let mut accounts = Accounts::default();
        accounts.add_offline("Alt_01").unwrap();
        assert_eq!(nick_check(&accounts, "ab"), check(Some(LENGTH), false));
        assert_eq!(nick_check(&accounts, "João"), check(Some(CHARACTERS), false));
        assert_eq!(nick_check(&accounts, "alt_01"), check(Some(TAKEN), false));
        assert_eq!(nick_check(&accounts, " Alt_02 "), check(None, true));
        assert_eq!(nick_check(&accounts, ""), check(None, false), "an empty field is not an error yet");
        assert_eq!(nick_check(&Accounts::default(), " Alt_01 "), check(None, true));
    }

    #[test]
    fn the_pill_names_the_selected_account() {
        let mut model = Model::default();
        assert_eq!(pill_label(&model), PillLabel::NoAccount);
        assert_eq!(PillLabel::NoAccount.text(), "Sem conta");

        model.accounts.accounts = vec![offline("alt_01"), offline("Zé_2")];
        assert_eq!(pill_label(&model), PillLabel::Account { initial: "A".into(), name: "alt_01".into() });
        model.accounts.selected = Some(model.accounts.accounts[1].uuid);
        assert_eq!(pill_label(&model), PillLabel::Account { initial: "Z".into(), name: "Zé_2".into() });
    }

    #[test]
    fn a_row_shows_the_mark_the_open_game_and_the_tag() {
        let accounts = [offline("Alt_01"), microsoft(1, "Jogador"), microsoft(2, "Outro"), microsoft(3, "Quieto")];
        let mut model = Model::default();
        model.accounts.accounts = accounts.to_vec();
        model.accounts.selected = Some(accounts[1].uuid);
        model.expired.insert(accounts[1].uuid);
        model.games = vec![game(1, &accounts[2])];

        let row = |account: &Account, selected, playing, tag| Row { uuid: account.uuid, name: account.name.clone(), selected, playing, tag };
        assert_eq!(rows(&model), [
            row(&accounts[0], false, false, Some(Tag::Offline)),
            row(&accounts[1], true, false, Some(Tag::LoginAgain)),
            row(&accounts[2], false, true, None),
            row(&accounts[3], false, false, None),
        ]);
        assert!(rows(&Model::default()).is_empty());
    }

    #[test]
    fn menu_lists_the_accounts_and_the_ways_to_add_one() {
        let mut harness = harness(menu_items, |app| {
            three_accounts(app);
        });
        harness.run_steps(2);
        let selected = button(&harness, "Alt_01");
        assert_eq!(selected.accesskit_node().toggled(), Some(Toggled::True));
        assert_eq!(button(&harness, "Jogador").accesskit_node().toggled(), Some(Toggled::False));
        button(&harness, "Outro");
        assert_eq!(count(&harness, "offline"), 1);
        assert_eq!(count(&harness, "entre de novo"), 1);
        button(&harness, "+ Conta Microsoft");
        button(&harness, "+ Conta offline");
        button(&harness, "Gerenciar contas");
    }

    #[test]
    fn menu_without_microsoft_login() {
        let mut harness = harness(menu_items, |app| {
            app.microsoft_login = false;
            three_accounts(app);
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "+ Conta Microsoft"), 0);
        button(&harness, "+ Conta offline");
        button(&harness, "Gerenciar contas");
    }

    #[test]
    fn menu_with_no_account() {
        let mut harness = harness(menu_items, |_| {});
        harness.run_steps(2);
        assert_eq!(harness.query_all_by_role(Role::Button).count(), 3);
        button(&harness, "+ Conta Microsoft");
    }

    #[test]
    fn the_pill_opens_the_menu() {
        let mut harness = harness(window, |_| {});
        harness.run_steps(2);
        assert_eq!(count(&harness, "Gerenciar contas"), 0);
        button(&harness, "Sem conta").click();
        harness.run_steps(2);
        button(&harness, "Gerenciar contas").click();
        harness.run_steps(3);
        assert!(app(&mut harness).tab == Tab::Settings);
        assert_eq!(count(&harness, "Gerenciar contas"), 0, "the menu closed");
        assert_eq!(count(&harness, "Contas"), 1);
    }

    /// How many nick fields are on screen and still empty.
    fn nick_fields(harness: &Harness<'_, Option<TestApp>>) -> usize {
        harness.query_all_by(|node| node.placeholder() == Some(NICK_HINT)).count()
    }

    /// Opens the offline account window from the menu behind the pill.
    fn open_the_nick_window(harness: &mut Harness<'_, Option<TestApp>>, pill: &str) {
        button(harness, pill).click();
        harness.run_steps(2);
        button(harness, "+ Conta offline").click();
        harness.run_steps(3);
    }

    #[test]
    fn plus_offline_account_opens_a_window_that_creates_the_account() {
        let mut harness = harness(window, |_| {});
        harness.run_steps(2);
        open_the_nick_window(&mut harness, "Sem conta");

        assert!(app(&mut harness).tab == Tab::Play, "the screen behind stays where it was");
        assert!(app(&mut harness).offline_modal);
        assert_eq!(count(&harness, "Conta offline"), 1);
        assert_eq!(count(&harness, OFFLINE_NOTE), 1);
        // The field takes the typing at once.
        assert!(nick_field(&harness).is_focused());
        assert!(!app(&mut harness).focus_nick, "only once");
        assert!(!is_enabled(&button(&harness, "Adicionar")), "nothing typed yet");

        nick_field(&harness).type_text("Alt_01");
        harness.run_steps(2);
        assert_eq!(app(&mut harness).modal_nick, "Alt_01");
        assert_eq!(app(&mut harness).nick_text, "", "the Play screen's field is another text");
        button(&harness, "Adicionar").click();
        step_until(&mut harness, |app| app.model.accounts.accounts.len() == 1);

        assert_eq!(app(&mut harness).saved_accounts().selected(), Some(&offline("Alt_01")));
        assert!(!app(&mut harness).offline_modal);
        harness.run_steps(2);
        assert_eq!(count(&harness, "Conta offline"), 0, "the window closed");
        button(&harness, "Alt_01");
    }

    #[test]
    fn enter_in_the_nick_window_creates_the_account() {
        let mut harness = harness(window, |_| {});
        harness.run_steps(2);
        open_the_nick_window(&mut harness, "Sem conta");
        nick_field(&harness).type_text("Alt_02");
        harness.run_steps(2);
        harness.key_press(egui::Key::Enter);
        step_until(&mut harness, |app| app.model.accounts.accounts.len() == 1);
        assert!(!app(&mut harness).offline_modal);
    }

    #[test]
    fn the_nick_window_says_what_is_wrong_and_adds_nothing() {
        let mut harness = harness(window, |app| with_accounts(app, &[offline("Alt_01")]));
        harness.run_steps(2);
        open_the_nick_window(&mut harness, "Alt_01");

        nick_field(&harness).type_text("ab");
        harness.run_steps(2);
        assert_eq!(count(&harness, LENGTH), 1);
        assert!(!is_enabled(&button(&harness, "Adicionar")));
        // Enter on a nick that can't be used leaves the window open, to keep typing.
        harness.key_press(egui::Key::Enter);
        harness.run_steps(2);
        assert!(app(&mut harness).offline_modal);
        assert_eq!(app(&mut harness).model.accounts.accounts.len(), 1);
    }

    #[test]
    fn the_nick_window_closes_with_nothing_done() {
        let mut harness = harness(window, |_| {});
        harness.run_steps(2);

        // "Cancelar".
        open_the_nick_window(&mut harness, "Sem conta");
        nick_field(&harness).type_text("Alt_01");
        harness.run_steps(2);
        button(&harness, "Cancelar").click();
        harness.run_steps(2);
        assert!(!app(&mut harness).offline_modal);
        assert_eq!(count(&harness, "Conta offline"), 0);

        // Esc. And the window opens empty again, not with what was typed before.
        open_the_nick_window(&mut harness, "Sem conta");
        assert_eq!(app(&mut harness).modal_nick, "");
        assert_eq!(nick_fields(&harness), 1);
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        assert!(!app(&mut harness).offline_modal);

        assert!(app(&mut harness).model.accounts.accounts.is_empty());
        assert!(!app(&mut harness).dirs.accounts_file().exists(), "nothing was asked of the backend");
    }

    #[test]
    fn gerenciar_contas_opens_settings_without_the_nick_window() {
        let mut harness = harness(window, |_| {});
        harness.run_steps(2);
        button(&harness, "Sem conta").click();
        harness.run_steps(2);
        button(&harness, "Gerenciar contas").click();
        harness.run_steps(3);
        assert!(app(&mut harness).tab == Tab::Settings);
        assert!(!app(&mut harness).offline_modal);
        assert_eq!(nick_fields(&harness), 0);
    }

    #[test]
    fn settings_offer_the_login_link_while_the_page_is_open() {
        let mut harness = harness(window, |app| {
            app.tab = Tab::Settings;
            with_accounts(app, &[offline("Alt_01")]);
            app.model.login_url = Some("https://login.example/abc".into());
        });
        harness.run_steps(2);
        button(&harness, "Adicionar conta Microsoft");
        assert!(is_enabled(&button(&harness, "Copiar o link")));
        assert_eq!(count(&harness, "Abri a página da Microsoft no navegador. É só terminar por lá!"), 1);
    }

    #[test]
    fn settings_without_the_login_page_have_no_link() {
        let mut harness = harness(window, |app| {
            app.tab = Tab::Settings;
            with_accounts(app, &[offline("Alt_01")]);
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Copiar o link"), 0);
    }

    #[test]
    fn picking_an_account_in_the_menu_selects_it() {
        let mut harness = harness(window, |app| {
            app.backend.send(Command::AddOffline("Alt_01".into()));
            app.backend.send(Command::AddOffline("Alt_02".into()));
        });
        step_until(&mut harness, |app| app.model.accounts.accounts.len() == 2);
        harness.run_steps(2);

        // The last one added is selected; the pill says so.
        button(&harness, "Alt_02").click();
        harness.run_steps(2);
        button(&harness, "Alt_01").click();
        step_until(&mut harness, |app| app.model.selected_account().is_some_and(|account| account.name == "Alt_01"));

        let saved = app(&mut harness).saved_accounts();
        assert_eq!(saved.selected().map(|account| account.name.as_str()), Some("Alt_01"));
        harness.run_steps(3);
        assert_eq!(count(&harness, "Gerenciar contas"), 0, "the menu closed");
    }

    /// Alt_01 and Alt_02 on the real backend, Alt_02 selected, and the menu open.
    fn menu_open_on_two_accounts() -> Harness<'static, Option<TestApp>> {
        let mut harness = harness(window, |app| {
            app.backend.send(Command::AddOffline("Alt_01".into()));
            app.backend.send(Command::AddOffline("Alt_02".into()));
        });
        step_until(&mut harness, |app| app.model.accounts.accounts.len() == 2);
        harness.run_steps(2);
        button(&harness, "Alt_02").click();
        harness.run_steps(2);
        assert_eq!(count(&harness, "Gerenciar contas"), 1, "the menu is open");
        harness
    }

    /// A click at `pos` picks Alt_01: the selection is saved and the menu closes.
    fn click_picks_alt_01(harness: &mut Harness<'static, Option<TestApp>>, pos: egui::Pos2) {
        harness.hover_at(pos);
        harness.run_steps(2);
        assert_eq!(cursor(harness), CursorIcon::PointingHand, "the row is one button, text included");
        click_at(harness, pos);
        step_until(harness, |app| app.model.selected_account().is_some_and(|account| account.name == "Alt_01"));
        let saved = app(harness).saved_accounts();
        assert_eq!(saved.selected().map(|account| account.name.as_str()), Some("Alt_01"));
        harness.run_steps(3);
        assert_eq!(count(harness, "Gerenciar contas"), 0, "the menu closed");
    }

    #[test]
    fn clicking_an_accounts_name_in_the_menu_selects_it() {
        let mut harness = menu_open_on_two_accounts();
        let name = text(&harness, "Alt_01").rect().center();
        click_picks_alt_01(&mut harness, name);
    }

    #[test]
    fn clicking_an_accounts_tag_in_the_menu_selects_it() {
        let mut harness = menu_open_on_two_accounts();
        let row = text(&harness, "Alt_01").rect().center().y;
        let tag = harness
            .query_all_by_role_and_label(Role::Label, "offline")
            .map(|node| node.rect().center())
            .min_by(|a, b| (a.y - row).abs().total_cmp(&(b.y - row).abs()))
            .expect("the rows are tagged");
        assert!((tag.y - row).abs() < 1.0, "Alt_01's own tag");
        click_picks_alt_01(&mut harness, tag);
    }

    #[test]
    fn pressing_the_name_in_the_pill_opens_the_menu() {
        for (accounts, name) in [(vec![offline("Alt_01")], "Alt_01"), (vec![], "Sem conta")] {
            let mut harness = harness(window, |app| with_accounts(app, &accounts));
            harness.run_steps(2);
            let pos = text(&harness, name).rect().center();
            press_at(&harness, pos);
            harness.run_steps(2);
            assert_eq!(cursor(&harness), CursorIcon::PointingHand, "{name}: holding the button does not start selecting the text");
            release_at(&harness, pos);
            harness.run_steps(2);
            assert_eq!(count(&harness, "Gerenciar contas"), 1, "{name}: the menu opened");
        }
    }

    #[test]
    fn a_click_on_a_menu_items_text_counts() {
        for item in ["+ Conta offline", "Gerenciar contas"] {
            let mut harness = harness(window, |_| {});
            harness.run_steps(2);
            button(&harness, "Sem conta").click();
            harness.run_steps(2);
            // The items fill the menu's width: their text is at the left, not in the middle.
            let rect = button(&harness, item).rect();
            click_at(&harness, egui::pos2(rect.left() + 20.0, rect.center().y));
            harness.run_steps(3);
            // One opens the nick window where the player is, the other leads to Settings.
            let offline = item == "+ Conta offline";
            assert_eq!(app(&mut harness).offline_modal, offline, "{item}");
            assert!(app(&mut harness).tab == if offline { Tab::Play } else { Tab::Settings }, "{item}");
            assert_eq!(count(&harness, "Gerenciar contas"), 0, "{item}: the menu closed");
        }
    }

    #[test]
    fn settings_with_no_account() {
        let mut harness = harness(window, |app| app.tab = Tab::Settings);
        harness.run_steps(2);
        assert_eq!(count(&harness, "Nenhuma conta ainda."), 1);
        assert_eq!(count(&harness, "A conta marcada é a que o botão Jogar usa."), 1);
        button(&harness, "Adicionar conta Microsoft");
        // The nick is typed in its own window, not here.
        assert!(is_enabled(&button(&harness, "Adicionar conta offline")));
        assert_eq!(nick_fields(&harness), 0);
        assert_eq!(count(&harness, "Remover"), 0);
    }

    #[test]
    fn settings_with_no_account_and_no_microsoft_login() {
        let mut harness = harness(window, |app| {
            app.tab = Tab::Settings;
            app.microsoft_login = false;
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Nenhuma conta ainda."), 1);
        assert_eq!(count(&harness, "Adicionar conta Microsoft"), 0);
        button(&harness, "Adicionar conta offline");
    }

    #[test]
    fn settings_with_three_accounts() {
        let mut harness = harness(window, |app| {
            app.tab = Tab::Settings;
            three_accounts(app);
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Nenhuma conta ainda."), 0);
        assert_eq!(count(&harness, "offline"), 1);
        assert_eq!(count(&harness, "entre de novo"), 1);
        // The selected one is also in the pill.
        for (name, times) in [("Alt_01", 2), ("Jogador", 1), ("Outro", 1)] {
            assert_eq!(harness.query_all_by_role_and_label(Role::Label, name).count(), times, "{name}");
        }
        let removable: Vec<bool> = harness.query_all_by_role_and_label(Role::Button, "Remover").map(|node| is_enabled(&node)).collect();
        assert_eq!(removable, [true, true, false], "the account with a game open can't be removed");
        button(&harness, "Adicionar conta Microsoft");
    }

    #[test]
    fn no_account_can_be_removed_while_a_game_opens() {
        let mut harness = harness(window, |app| {
            app.tab = Tab::Settings;
            three_accounts(app);
            app.model.preparing = true;
        });
        harness.run_steps(2);
        let removable: Vec<bool> = harness.query_all_by_role_and_label(Role::Button, "Remover").map(|node| is_enabled(&node)).collect();
        assert_eq!(removable, [false, false, false]);

        let first = harness.query_all_by_role_and_label(Role::Button, "Remover").next().expect("a first row");
        first.scroll_to_me();
        harness.run_steps(3);
        harness.query_all_by_role_and_label(Role::Button, "Remover").next().expect("a first row").hover();
        // egui waits a moment before it shows a tooltip.
        for _ in 0..40 {
            harness.step();
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert_eq!(count(&harness, "Espere o jogo terminar de abrir"), 1);
    }

    #[test]
    fn settings_with_three_accounts_and_no_microsoft_login() {
        let mut harness = harness(window, |app| {
            app.tab = Tab::Settings;
            app.microsoft_login = false;
            three_accounts(app);
        });
        harness.run_steps(2);
        assert_eq!(count(&harness, "Remover"), 3);
        assert_eq!(count(&harness, "Adicionar conta Microsoft"), 0);
    }

    #[test]
    fn adding_and_removing_an_offline_account_in_settings() {
        let mut harness = harness(window, |app| app.tab = Tab::Settings);
        harness.run_steps(2);
        // The card is at the foot of the screen, under the fold.
        button(&harness, "Adicionar conta offline").scroll_to_me();
        harness.run_steps(3);
        button(&harness, "Adicionar conta offline").click();
        harness.run_steps(3);
        assert!(app(&mut harness).tab == Tab::Settings);
        assert!(nick_field(&harness).is_focused(), "the window opened over Settings, ready to type in");
        nick_field(&harness).type_text("Alt_01");
        harness.run_steps(2);
        button(&harness, "Adicionar").click();
        step_until(&mut harness, |app| app.model.accounts.accounts.len() == 1);
        let saved = app(&mut harness).saved_accounts();
        assert_eq!(saved.selected(), Some(&offline("Alt_01")));
        assert_eq!(app(&mut harness).modal_nick, "");
        assert!(!app(&mut harness).offline_modal);

        harness.run_steps(2);
        button(&harness, "Remover").click();
        step_until(&mut harness, |app| app.model.accounts.accounts.is_empty());
        assert_eq!(app(&mut harness).saved_accounts().accounts, []);
        harness.run_steps(2);
        assert_eq!(count(&harness, "Nenhuma conta ainda."), 1);
    }

    #[test]
    fn a_head_from_the_backend_becomes_the_accounts_picture() {
        use launcher::backend::Event;

        let mut harness = harness(window, |app| {
            three_accounts(app);
        });
        harness.run_steps(2);
        let accounts = app(&mut harness).model.accounts.accounts.clone();
        let head = vec![255; launcher::skins::SIDE * launcher::skins::SIDE * 4];

        let window = app(&mut harness);
        window.on_event(Event::Head { account: accounts[0].uuid, pixels: Some(head.clone()) });
        window.on_event(Event::Head { account: accounts[1].uuid, pixels: Some(vec![1, 2, 3]) });
        assert!(window.heads.contains_key(&accounts[0].uuid));
        assert!(!window.heads.contains_key(&accounts[1].uuid), "a head cut short is not a picture");

        // The pill and the menu draw with the picture, and still name the account.
        harness.run_steps(2);
        button(&harness, "Alt_01").click();
        harness.run_steps(2);
        assert!(count(&harness, "Jogador") > 0, "the menu opened with the other accounts");

        let window = app(&mut harness);
        window.on_event(Event::Head { account: accounts[0].uuid, pixels: None });
        assert!(window.heads.is_empty(), "a skin that is gone takes its picture with it");
    }

    #[test]
    fn each_head_is_asked_for_once_and_only_by_a_real_window() {
        let ctx = egui::Context::default();
        let mut test = TestApp::new(&ctx);
        let app = &mut test.app;
        let (a, b) = (offline("Alt_01"), microsoft(1, "Jogador"));
        let list = |accounts: &[Account]| Accounts { selected: None, accounts: accounts.to_vec() };

        assert!(app.heads_to_ask(&list(&[a.clone(), b.clone()])).is_empty(), "a test's window never reaches Mojang");

        app.skin_heads = true;
        assert_eq!(app.heads_to_ask(&list(&[a.clone(), b.clone()])), [a.uuid, b.uuid]);
        assert!(app.heads_to_ask(&list(&[a.clone(), b.clone()])).is_empty());

        // An account that leaves takes its picture; back in the list, it is asked for again.
        let head = vec![255; launcher::skins::SIDE * launcher::skins::SIDE * 4];
        app.on_event(launcher::backend::Event::Head { account: b.uuid, pixels: Some(head) });
        assert!(app.heads_to_ask(&list(&[a.clone()])).is_empty());
        assert!(app.heads.is_empty());
        assert_eq!(app.heads_to_ask(&list(&[a, b.clone()])), [b.uuid]);
    }
}
