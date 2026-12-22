//! The accounts the launcher knows: `accounts.json` and the selected one. All
//! of them are Microsoft accounts that own the game. The file holds no token;
//! it lives in the system credential store, under the account's uuid.

use std::io;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    config::{read_json, write_json_atomic},
    dirs::Dirs,
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Account {
    pub uuid: Uuid,
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(from = "Saved")]
pub struct Accounts {
    /// May name an account that is no longer listed; use [`Accounts::selected`].
    pub selected: Option<Uuid>,
    pub accounts: Vec<Account>,
}

/// `accounts.json` as any launcher wrote it. Up to 0.6.0 an account said its
/// `kind`, and one that was only a nick, with no proof of owning the game,
/// was "offline": those are left out here, the only way into [`Accounts`].
#[derive(Default, Deserialize)]
#[serde(default)]
struct Saved {
    selected: Option<Uuid>,
    accounts: Vec<SavedAccount>,
}

#[derive(Deserialize)]
struct SavedAccount {
    uuid: Uuid,
    name: String,
    kind: Option<String>,
}

impl From<Saved> for Accounts {
    fn from(saved: Saved) -> Accounts {
        let owned = saved.accounts.into_iter().filter(|account| account.kind.as_deref().is_none_or(|kind| kind == "microsoft"));
        Accounts { selected: saved.selected, accounts: owned.map(|SavedAccount { uuid, name, .. }| Account { uuid, name }).collect() }
    }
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

    fn account(n: u128, name: &str) -> Account {
        Account { uuid: Uuid::from_u128(n), name: name.into() }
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
        list.upsert(account(1, "Jogador"));
        list.upsert(account(2, "Alt_01"));
        list.save(&dirs).unwrap();
        assert_eq!(Accounts::load(&dirs), list);
    }

    /// Launchers up to 0.6.0 kept accounts that were only a nick. Nobody showed
    /// they own the game with one, so it is not an account any more.
    #[test]
    fn an_offline_account_of_an_older_launcher_is_left_out() {
        let (_temp, dirs) = temp_dirs();
        std::fs::write(
            dirs.accounts_file(),
            r#"{"selected": "00000000-0000-0000-0000-000000000002", "accounts": [
                {"uuid": "00000000-0000-0000-0000-000000000002", "name": "Alt_01", "kind": "offline"},
                {"uuid": "00000000-0000-0000-0000-000000000001", "name": "Jogador", "kind": "microsoft"},
                {"uuid": "00000000-0000-0000-0000-000000000003", "name": "Outro"}]}"#,
        )
        .unwrap();

        let list = Accounts::load(&dirs);
        assert_eq!(list.accounts.iter().map(|account| account.name.as_str()).collect::<Vec<_>>(), ["Jogador", "Outro"]);
        assert_eq!(list.selected().map(|account| account.name.as_str()), Some("Jogador"));
        assert!(list.by_name("Alt_01").is_none());
    }

    #[test]
    fn old_account_file_becomes_the_first_account() {
        let (_temp, dirs) = temp_dirs();
        std::fs::write(dirs.account_file(), r#"{"uuid": "00000000-0000-0000-0000-000000000007", "name": "Jogador"}"#).unwrap();

        let list = Accounts::load(&dirs);
        assert_eq!(list.accounts, vec![account(7, "Jogador")]);
        assert_eq!(list.selected, Some(Uuid::from_u128(7)));
        assert!(dirs.accounts_file().exists());
        assert!(!dirs.account_file().exists());
        assert_eq!(Accounts::load(&dirs), list);
    }

    #[test]
    fn both_files_keep_the_new_one() {
        let (_temp, dirs) = temp_dirs();
        let mut list = Accounts::default();
        list.upsert(account(1, "Novo"));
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
        list.accounts.push(account(1, "Um"));
        list.accounts.push(account(2, "Dois"));
        assert_eq!(list.selected(), Some(&list.accounts[0]));
        list.selected = Some(Uuid::from_u128(2));
        assert_eq!(list.selected(), Some(&list.accounts[1]));
    }

    #[test]
    fn upsert_replaces_the_same_uuid_and_selects() {
        let mut list = Accounts::default();
        list.upsert(account(1, "Antigo"));
        list.upsert(account(1, "Novo"));
        assert_eq!(list.accounts.len(), 1);
        assert_eq!(list.accounts[0].name, "Novo");
        assert_eq!(list.selected, Some(Uuid::from_u128(1)));
    }

    #[test]
    fn removing_the_selected_moves_the_selection() {
        let mut list = Accounts::default();
        list.upsert(account(1, "Um"));
        list.upsert(account(2, "Dois"));
        assert_eq!(list.selected, Some(Uuid::from_u128(2)));

        assert_eq!(list.remove(Uuid::from_u128(2)).map(|a| a.name), Some("Dois".into()));
        assert_eq!(list.selected, Some(Uuid::from_u128(1)));
        assert_eq!(list.remove(Uuid::from_u128(9)), None);
        list.remove(Uuid::from_u128(1));
        assert_eq!(list.selected, None);
        assert_eq!(list.selected(), None);
    }
}
