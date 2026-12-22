//! Who is preparing and which games are open.
//!
//! Preparing (the account, downloads, mods) is one thing at a time for the
//! whole launcher; open games are a list, one per account, each in the
//! folder of its instance. This module only keeps the books: the backend
//! asks it before starting anything and tells it what happened.

use std::time::{Duration, Instant};

use uuid::Uuid;

use crate::{accounts::Account, instances::Instance, running::Record};

pub type GameId = u32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameInfo {
    pub id: GameId,
    pub account: Account,
    /// The instance it runs in: the name of its folder.
    pub instance: String,
    /// What the player calls that instance, as it was when the game opened.
    pub instance_name: String,
    pub mc_version: String,
    pub started: Instant,
}

#[derive(thiserror::Error, Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    #[error("O launcher está preparando outra coisa. Espere terminar.")]
    Busy,
    #[error("{0} já está com o jogo aberto.")]
    AccountInUse(String),
    #[error("Feche os jogos antes de mexer em mods, texturas ou shaders.")]
    GamesOpen,
    #[error("Feche primeiro o jogo aberto em {0}.")]
    InstanceInUse(String),
}

#[derive(Default)]
pub struct Games {
    preparing: bool,
    /// The account whose game is being prepared, if what is being prepared is a game.
    launching: Option<Uuid>,
    open: Vec<GameInfo>,
    /// The last id handed out; ids are never reused, so a late `Kill` for a
    /// game that closed can never hit a newer one.
    last_id: GameId,
}

impl Games {
    /// Starts preparing a game for `account`.
    pub fn begin_launch(&mut self, account: &Account) -> Result<(), Refusal> {
        if self.preparing {
            return Err(Refusal::Busy);
        }
        if self.has_account(account.uuid) {
            return Err(Refusal::AccountInUse(account.name.clone()));
        }
        self.preparing = true;
        self.launching = Some(account.uuid);
        Ok(())
    }

    /// Starts changing mods, which every open game would be using.
    pub fn begin_mods(&mut self) -> Result<(), Refusal> {
        if self.preparing {
            return Err(Refusal::Busy);
        }
        if !self.open.is_empty() {
            return Err(Refusal::GamesOpen);
        }
        self.preparing = true;
        Ok(())
    }

    /// Starts something with a whole instance: deleting it, or copying it
    /// out. Like any preparation it is one thing at a time, so no game can
    /// open in the folder meanwhile; a game already open in it refuses.
    pub fn begin_alone(&mut self, instance: &Instance) -> Result<(), Refusal> {
        if self.preparing {
            return Err(Refusal::Busy);
        }
        if self.running_in(&instance.id) {
            return Err(Refusal::InstanceInUse(instance.name.clone()));
        }
        self.preparing = true;
        Ok(())
    }

    /// Starts something that touches no instance there is.
    pub fn begin_apart(&mut self) -> Result<(), Refusal> {
        if self.preparing {
            return Err(Refusal::Busy);
        }
        self.preparing = true;
        Ok(())
    }

    /// The preparation ended without a game.
    pub fn finish(&mut self) {
        self.preparing = false;
        self.launching = None;
    }

    /// The preparation ended with a running game.
    pub fn opened(&mut self, account: Account, instance: &Instance) -> GameInfo {
        self.preparing = false;
        self.launching = None;
        self.last_id += 1;
        let game = GameInfo {
            id: self.last_id,
            account,
            instance: instance.id.clone(),
            instance_name: instance.name.clone(),
            mc_version: instance.minecraft.clone(),
            started: Instant::now(),
        };
        self.open.push(game.clone());
        game
    }

    /// A game an earlier launcher opened, and that is still there.
    pub fn found(&mut self, record: &Record) -> GameInfo {
        self.last_id += 1;
        let ago = (chrono::Utc::now() - record.started).to_std().unwrap_or(Duration::ZERO);
        let game = GameInfo {
            id: self.last_id,
            account: record.account.clone(),
            instance: record.instance.clone(),
            instance_name: record.instance_name.clone(),
            mc_version: record.minecraft.clone(),
            started: Instant::now().checked_sub(ago).unwrap_or_else(Instant::now),
        };
        self.open.push(game.clone());
        game
    }

    /// `None` when that game is not open, closed already or never was.
    pub fn closed(&mut self, id: GameId) -> Option<GameInfo> {
        let index = self.open.iter().position(|game| game.id == id)?;
        Some(self.open.remove(index))
    }

    pub fn open(&self) -> &[GameInfo] {
        &self.open
    }

    pub fn is_preparing(&self) -> bool {
        self.preparing
    }

    /// True when a game is open in that instance, so its folder's mods are
    /// in use.
    pub fn running_in(&self, instance: &str) -> bool {
        self.open.iter().any(|game| game.instance == instance)
    }

    /// True when the account has an open game or a game being prepared: in
    /// both cases it is in use and can't be removed. Preparing mods uses no
    /// account.
    pub fn has_account(&self, uuid: Uuid) -> bool {
        self.launching == Some(uuid) || self.open.iter().any(|game| game.account.uuid == uuid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::AccountKind;

    fn miguel() -> Account {
        Account { uuid: Uuid::from_u128(1), name: "Miguel".into(), kind: AccountKind::Microsoft }
    }

    fn instance(id: &str) -> Instance {
        Instance::new(id.into(), format!("Instância {id}"), "1.21.11".into())
    }

    fn alt() -> Account {
        Account { uuid: Uuid::from_u128(2), name: "Alt_01".into(), kind: AccountKind::Offline }
    }

    #[test]
    fn one_preparation_at_a_time() {
        let mut games = Games::default();
        assert_eq!(games.begin_launch(&miguel()), Ok(()));
        assert!(games.is_preparing());
        assert_eq!(games.begin_launch(&alt()), Err(Refusal::Busy));
        assert_eq!(games.begin_mods(), Err(Refusal::Busy));
        games.finish();
        assert!(!games.is_preparing());
        assert_eq!(games.begin_launch(&alt()), Ok(()));
    }

    #[test]
    fn an_account_opens_one_game() {
        let mut games = Games::default();
        games.begin_launch(&miguel()).unwrap();
        let game = games.opened(miguel(), &instance("a"));
        assert_eq!(game.id, 1);
        assert!(!games.is_preparing());
        assert_eq!(games.begin_launch(&miguel()), Err(Refusal::AccountInUse("Miguel".into())));
        assert_eq!(Refusal::AccountInUse("Miguel".into()).to_string(), "Miguel já está com o jogo aberto.");
        assert_eq!(games.begin_launch(&alt()), Ok(()));
    }

    #[test]
    fn mods_wait_for_every_game_to_close() {
        let mut games = Games::default();
        games.begin_launch(&miguel()).unwrap();
        games.opened(miguel(), &instance("a"));
        assert_eq!(games.begin_mods(), Err(Refusal::GamesOpen));
        assert!(!games.is_preparing());
        games.closed(1);
        assert_eq!(games.begin_mods(), Ok(()));
        assert!(games.is_preparing());
    }

    #[test]
    fn ids_are_never_reused_and_closing_twice_is_nothing() {
        let mut games = Games::default();
        assert_eq!(games.opened(miguel(), &instance("a")).id, 1);
        assert_eq!(games.closed(1).map(|game| game.account), Some(miguel()));
        assert_eq!(games.closed(1), None);
        assert_eq!(games.closed(99), None);
        assert_eq!(games.opened(miguel(), &instance("a")).id, 2);
        assert_eq!(games.open().len(), 1);
    }

    #[test]
    fn the_account_being_prepared_is_in_use() {
        let mut games = Games::default();
        games.begin_launch(&miguel()).unwrap();
        assert!(games.has_account(miguel().uuid));
        assert!(!games.has_account(alt().uuid), "another account can still be removed");
        games.finish();
        assert!(!games.has_account(miguel().uuid));

        games.begin_mods().unwrap();
        assert!(!games.has_account(miguel().uuid));
        assert!(!games.has_account(alt().uuid));
        games.finish();

        games.begin_launch(&miguel()).unwrap();
        games.opened(miguel(), &instance("a"));
        assert!(games.has_account(miguel().uuid));
        games.closed(1);
        assert!(!games.has_account(miguel().uuid));
    }

    #[test]
    fn a_game_knows_its_instance() {
        let mut games = Games::default();
        let game = games.opened(miguel(), &instance("a"));
        assert_eq!((game.instance.as_str(), game.instance_name.as_str(), game.mc_version.as_str()), ("a", "Instância a", "1.21.11"));
        assert!(games.has_account(miguel().uuid));
        assert!(!games.has_account(alt().uuid));
    }

    #[test]
    fn games_of_different_instances_of_the_same_version_do_not_share() {
        let mut games = Games::default();
        games.opened(miguel(), &instance("a"));
        assert!(games.running_in("a"));
        assert!(!games.running_in("b"), "same Minecraft version, another folder");
        assert!(!games.running_in("1.21.11"), "the version is not what is looked at");
    }

    #[test]
    fn an_instance_in_use_is_not_deleted() {
        let mut games = Games::default();
        games.begin_launch(&miguel()).unwrap();
        assert_eq!(games.begin_alone(&instance("a")), Err(Refusal::Busy));
        assert_eq!(games.begin_alone(&instance("b")), Err(Refusal::Busy), "one thing at a time");
        games.opened(miguel(), &instance("a"));

        assert_eq!(games.begin_alone(&instance("a")), Err(Refusal::InstanceInUse("Instância a".into())));
        assert!(!games.is_preparing());
        assert_eq!(
            Refusal::InstanceInUse("Instância a".into()).to_string(),
            "Feche primeiro o jogo aberto em Instância a."
        );

        assert_eq!(games.begin_alone(&instance("b")), Ok(()), "a game open elsewhere does not hold this one");
        assert_eq!(games.begin_launch(&alt()), Err(Refusal::Busy));
        games.finish();
        assert_eq!(games.begin_launch(&alt()), Ok(()));
    }
}
