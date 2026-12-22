//! Where the launcher keeps its files.

use std::{io, path::PathBuf};

/// Overrides the data folder. Used by tests and handy for a portable install.
pub const HOME_ENV: &str = "SCREEN_LAUNCHER_HOME";

/// `old` is the folder of up to 0.7, when the launcher had another name. Who
/// has it goes on in it: nothing is moved.
fn choose(old: PathBuf, new: PathBuf) -> PathBuf {
    if old.is_dir() { old } else { new }
}

#[derive(Clone, Debug)]
pub struct Dirs {
    pub root: PathBuf,
}

impl Dirs {
    pub fn resolve() -> io::Result<Dirs> {
        if let Some(home) = std::env::var_os(HOME_ENV).filter(|home| !home.is_empty()) {
            return Ok(Dirs::at(PathBuf::from(home)));
        }
        let of = |qualifier, organization, application| {
            directories::ProjectDirs::from(qualifier, organization, application).map(|project| project.data_dir().to_path_buf())
        };
        let (Some(old), Some(new)) = (of("com", "RedeScreen", "ScreenLauncher"), of("", "", "Pericles")) else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "não achei a pasta de dados do usuário"));
        };
        Ok(Dirs::at(choose(old, new)))
    }

    pub fn at(root: PathBuf) -> Dirs {
        Dirs { root }
    }

    pub fn meta(&self) -> PathBuf {
        self.root.join("meta")
    }

    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }

    pub fn libraries(&self) -> PathBuf {
        self.root.join("libraries")
    }

    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }

    pub fn runtimes(&self) -> PathBuf {
        self.root.join("runtimes")
    }

    /// Where every instance has its folder.
    pub fn instances(&self) -> PathBuf {
        self.root.join("instances")
    }

    /// Game folder of one instance, named by its id. Each instance has its
    /// own so a world or `options.txt` is never opened by another game.
    pub fn instance(&self, id: &str) -> PathBuf {
        self.instances().join(id)
    }

    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.json")
    }

    /// The single-account file of older launchers, only read to migrate it.
    pub fn account_file(&self) -> PathBuf {
        self.root.join("account.json")
    }

    pub fn accounts_file(&self) -> PathBuf {
        self.root.join("accounts.json")
    }

    /// The heads of the accounts' skins, kept for a start without network.
    pub fn heads(&self) -> PathBuf {
        self.root.join("heads")
    }

    /// The servers the player went into last.
    pub fn recent_file(&self) -> PathBuf {
        self.root.join("recent.json")
    }

    /// The games that are open, one file for each.
    pub fn running(&self) -> PathBuf {
        self.root.join("running")
    }

    /// The skins the player has: the ones added and the ones already worn.
    pub fn skins(&self) -> PathBuf {
        self.root.join("skins")
    }

    /// The icons of Modrinth projects, kept for a start without network.
    pub fn icons(&self) -> PathBuf {
        self.root.join("icons")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let (old, new) = (temp.path().join("antiga"), temp.path().join("nova"));
        (temp, old, new)
    }

    #[test]
    fn players_who_were_here_keep_their_folder() {
        let (_temp, old, new) = folders();
        std::fs::create_dir(&old).unwrap();
        assert_eq!(choose(old.clone(), new.clone()), old);
        std::fs::create_dir(&new).unwrap();
        assert_eq!(choose(old.clone(), new), old, "the new one there too changes nothing");
    }

    #[test]
    fn a_new_computer_gets_the_new_folder() {
        let (_temp, old, new) = folders();
        assert_eq!(choose(old, new.clone()), new);
    }
}
