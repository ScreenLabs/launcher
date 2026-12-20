//! The accounts the launcher knows: `accounts.json`, the selected one, and
//! the rules for offline nicks. The file holds no token; a Microsoft token
//! lives in the system credential store, under the account's uuid.

use std::io;

use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    config::{read_json, write_json_atomic},
    dirs::Dirs,
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    #[default]
    Microsoft,
    Offline,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Account {
    pub uuid: Uuid,
    pub name: String,
    #[serde(default)]
    pub kind: AccountKind,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Accounts {
    /// May name an account that is no longer listed; use [`Accounts::selected`].
    pub selected: Option<Uuid>,
    pub accounts: Vec<Account>,
}

#[derive(thiserror::Error, Clone, Copy, Debug, PartialEq, Eq)]
pub enum NickError {
    #[error("O nick precisa ter de 3 a 16 caracteres.")]
    Length,
    #[error("Use só letras sem acento, números e _.")]
    Characters,
    #[error("Já existe uma conta com esse nome.")]
    Taken,
}

/// The uuid the game gives a player in offline mode: a version 3 UUID of the
/// MD5 of `OfflinePlayer:<nick>`.
pub fn offline_uuid(nick: &str) -> Uuid {
    uuid::Builder::from_md5_bytes(Md5::digest(format!("OfflinePlayer:{nick}")).into()).into_uuid()
}

impl Accounts {
    /// Never fails. A file that can't be read is set aside as
    /// `accounts.json.bad`; a leftover single-account `account.json` from an
    /// older launcher is migrated (or dropped when `accounts.json` exists).
    pub fn load(dirs: &Dirs) -> Accounts {
        let path = dirs.accounts_file();
        let old = dirs.account_file();
        if let Ok(text) = std::fs::read_to_string(&path) {
            match serde_json::from_str::<Accounts>(&text) {
                Ok(list) => {
                    let _ = std::fs::remove_file(&old);
                    return list;
                },
                Err(error) => {
                    log::warn!("accounts.json ilegível ({error}); guardado como accounts.json.bad");
                    let _ = std::fs::rename(&path, path.with_extension("json.bad"));
                },
            }
        }
        let Some(account) = read_json::<Account>(&old) else {
            return Accounts::default();
        };
        let list = Accounts { selected: Some(account.uuid), accounts: vec![account] };
        if list.save(dirs).is_ok() {
            let _ = std::fs::remove_file(&old);
        }
        list
    }

    pub fn save(&self, dirs: &Dirs) -> io::Result<()> {
        write_json_atomic(&dirs.accounts_file(), self)
    }

    /// The selected account, or the first one when `selected` is not listed.
    pub fn selected(&self) -> Option<&Account> {
        self.selected.and_then(|uuid| self.get(uuid)).or_else(|| self.accounts.first())
    }

    pub fn get(&self, uuid: Uuid) -> Option<&Account> {
        self.accounts.iter().find(|account| account.uuid == uuid)
    }

    pub fn by_name(&self, name: &str) -> Option<&Account> {
        self.accounts.iter().find(|account| account.name.eq_ignore_ascii_case(name))
    }

    /// Replaces the account with the same uuid in place, or appends it. Selects it.
    pub fn upsert(&mut self, account: Account) {
        self.selected = Some(account.uuid);
        match self.accounts.iter_mut().find(|listed| listed.uuid == account.uuid) {
            Some(listed) => *listed = account,
            None => self.accounts.push(account),
        }
    }

    /// False when the account is not listed.
    pub fn select(&mut self, uuid: Uuid) -> bool {
        let listed = self.get(uuid).is_some();
        if listed {
            self.selected = Some(uuid);
        }
        listed
    }

    pub fn remove(&mut self, uuid: Uuid) -> Option<Account> {
        let index = self.accounts.iter().position(|account| account.uuid == uuid)?;
        let removed = self.accounts.remove(index);
        if self.selected == Some(uuid) {
            self.selected = self.accounts.first().map(|account| account.uuid);
        }
        Some(removed)
    }

    /// Why this nick can't be used, checked in this order: length, characters,
    /// repeated. The nick is trimmed first.
    pub fn nick_problem(&self, nick: &str) -> Option<NickError> {
        let nick = nick.trim();
        if !(3..=16).contains(&nick.chars().count()) {
            return Some(NickError::Length);
        }
        if !nick.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Some(NickError::Characters);
        }
        self.by_name(nick).map(|_| NickError::Taken)
    }

    /// Adds an offline account for the trimmed nick and selects it.
    pub fn add_offline(&mut self, nick: &str) -> Result<Account, NickError> {
        if let Some(problem) = self.nick_problem(nick) {
            return Err(problem);
        }
        let nick = nick.trim();
        let account = Account { uuid: offline_uuid(nick), name: nick.to_string(), kind: AccountKind::Offline };
        self.upsert(account.clone());
        Ok(account)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dirs() -> (tempfile::TempDir, Dirs) {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().join("launcher"));
        std::fs::create_dir_all(&dirs.root).unwrap();
        (temp, dirs)
    }

    fn account(n: u128, name: &str, kind: AccountKind) -> Account {
        Account { uuid: Uuid::from_u128(n), name: name.into(), kind }
    }

    #[test]
    fn offline_uuid_matches_the_game() {
        assert_eq!(offline_uuid("Notch").to_string(), "b50ad385-829d-3141-a216-7e7d7539ba7f");
    }

    #[test]
    fn missing_files_give_an_empty_list() {
        let (_temp, dirs) = temp_dirs();
        let list = Accounts::load(&dirs);
        assert_eq!(list, Accounts::default());
        assert_eq!(list.selected(), None);
    }

    #[test]
    fn roundtrip() {
        let (_temp, dirs) = temp_dirs();
        let mut list = Accounts::default();
        list.upsert(account(1, "Jogador", AccountKind::Microsoft));
        list.upsert(account(2, "Alt_01", AccountKind::Offline));
        list.save(&dirs).unwrap();
        assert_eq!(Accounts::load(&dirs), list);
    }

    #[test]
    fn old_account_file_becomes_the_first_account() {
        let (_temp, dirs) = temp_dirs();
        std::fs::write(dirs.account_file(), r#"{"uuid": "00000000-0000-0000-0000-000000000007", "name": "Jogador"}"#).unwrap();

        let list = Accounts::load(&dirs);
        assert_eq!(list.accounts, vec![account(7, "Jogador", AccountKind::Microsoft)]);
        assert_eq!(list.selected, Some(Uuid::from_u128(7)));
        assert!(dirs.accounts_file().exists());
        assert!(!dirs.account_file().exists());
        assert_eq!(Accounts::load(&dirs), list);
    }

    #[test]
    fn both_files_keep_the_new_one() {
        let (_temp, dirs) = temp_dirs();
        let mut list = Accounts::default();
        list.upsert(account(1, "Novo", AccountKind::Microsoft));
        list.save(&dirs).unwrap();
        std::fs::write(dirs.account_file(), r#"{"uuid": "00000000-0000-0000-0000-000000000002", "name": "Velho"}"#).unwrap();

        let loaded = Accounts::load(&dirs);
        assert_eq!(loaded.accounts.len(), 1);
        assert_eq!(loaded.accounts[0].name, "Novo");
        assert!(!dirs.account_file().exists());
    }

    #[test]
    fn unreadable_file_is_set_aside() {
        let (_temp, dirs) = temp_dirs();
        std::fs::write(dirs.accounts_file(), "{ nope").unwrap();

        assert_eq!(Accounts::load(&dirs), Accounts::default());
        assert_eq!(std::fs::read_to_string(dirs.root.join("accounts.json.bad")).unwrap(), "{ nope");
        assert!(!dirs.accounts_file().exists());
    }

    #[test]
    fn selected_falls_back_to_the_first() {
        let mut list = Accounts { selected: Some(Uuid::from_u128(99)), accounts: Vec::new() };
        assert_eq!(list.selected(), None);
        list.accounts.push(account(1, "Um", AccountKind::Microsoft));
        list.accounts.push(account(2, "Dois", AccountKind::Offline));
        assert_eq!(list.selected(), Some(&list.accounts[0]));
        list.selected = Some(Uuid::from_u128(2));
        assert_eq!(list.selected(), Some(&list.accounts[1]));
    }

    #[test]
    fn upsert_replaces_the_same_uuid_and_selects() {
        let mut list = Accounts::default();
        list.upsert(account(1, "Antigo", AccountKind::Microsoft));
        list.upsert(account(1, "Novo", AccountKind::Microsoft));
        assert_eq!(list.accounts.len(), 1);
        assert_eq!(list.accounts[0].name, "Novo");
        assert_eq!(list.selected, Some(Uuid::from_u128(1)));
    }

    #[test]
    fn a_microsoft_name_equal_to_an_offline_nick_keeps_both() {
        let mut list = Accounts::default();
        list.upsert(account(1, "Notch", AccountKind::Microsoft));
        list.add_offline("Notch").unwrap_err();
        list.upsert(Account { uuid: offline_uuid("Notch"), name: "Notch".into(), kind: AccountKind::Offline });
        assert_eq!(list.accounts.len(), 2);
    }

    #[test]
    fn removing_the_selected_moves_the_selection() {
        let mut list = Accounts::default();
        list.upsert(account(1, "Um", AccountKind::Microsoft));
        list.upsert(account(2, "Dois", AccountKind::Offline));
        assert_eq!(list.selected, Some(Uuid::from_u128(2)));

        assert_eq!(list.remove(Uuid::from_u128(2)).map(|a| a.name), Some("Dois".into()));
        assert_eq!(list.selected, Some(Uuid::from_u128(1)));
        assert_eq!(list.remove(Uuid::from_u128(9)), None);
        list.remove(Uuid::from_u128(1));
        assert_eq!(list.selected, None);
        assert_eq!(list.selected(), None);
    }

    #[test]
    fn nick_rules() {
        let mut list = Accounts::default();
        assert_eq!(list.nick_problem("ab"), Some(NickError::Length));
        assert_eq!(list.nick_problem("a".repeat(17).as_str()), Some(NickError::Length));
        assert_eq!(list.nick_problem("João"), Some(NickError::Characters));
        assert_eq!(list.nick_problem("com espaço"), Some(NickError::Characters));
        let added = list.add_offline("  Alt_01\n").unwrap();
        assert_eq!((added.name.as_str(), added.kind, added.uuid), ("Alt_01", AccountKind::Offline, offline_uuid("Alt_01")));
        assert_eq!(list.selected(), Some(&added));
        assert_eq!(list.nick_problem("alt_01"), Some(NickError::Taken));
    }
}
