//! Where the launcher keeps its files.

use std::{io, path::PathBuf};

/// Overrides the data folder. Used by tests and handy for a portable install.
pub const HOME_ENV: &str = "SCREEN_LAUNCHER_HOME";

#[derive(Clone, Debug)]
pub struct Dirs {
    pub root: PathBuf,
}

impl Dirs {
    pub fn resolve() -> io::Result<Dirs> {
        if let Some(home) = std::env::var_os(HOME_ENV).filter(|home| !home.is_empty()) {
            return Ok(Dirs::at(PathBuf::from(home)));
        }
        let project = directories::ProjectDirs::from("com", "RedeScreen", "ScreenLauncher")
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "não achei a pasta de dados do usuário"))?;
        Ok(Dirs::at(project.data_dir().to_path_buf()))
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

    /// The copy of the published pack kept for a start without network.
    pub fn pack_file(&self) -> PathBuf {
        self.root.join("pack.json")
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

    /// The places the player took off the recent ones.
    pub fn forgotten_file(&self) -> PathBuf {
        self.root.join("recent-forgotten.json")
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
