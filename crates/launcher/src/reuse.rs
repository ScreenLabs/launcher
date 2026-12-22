//! Game files other launchers already have on this machine. Their folders are
//! only read, and a file is taken only when its sha1 is the one expected, so
//! nothing of theirs has to be trusted.

use std::path::{Path, PathBuf};

use crate::http::{part_path, sha1_bytes};

/// The folders of the other launchers that exist here.
#[derive(Clone, Debug, Default)]
pub struct Others {
    roots: Vec<PathBuf>,
}

impl Others {
    pub fn on_this_machine() -> Others {
        let Some(base) = directories::BaseDirs::new() else {
            return Others::default();
        };
        let (data, home) = (base.data_dir(), base.home_dir());
        // Mojang's own launcher first: it is the one most people have.
        let official = match std::env::consts::OS {
            "windows" => data.join(".minecraft"),
            "macos" => data.join("minecraft"),
            _ => home.join(".minecraft"),
        };
        let curseforge = match std::env::consts::OS {
            "windows" => home.join("curseforge"),
            _ => home.join("Documents").join("curseforge"),
        };
        Others::at(vec![
            official,
            data.join("PandoraLauncher"),
            data.join("PrismLauncher"),
            data.join("ModrinthApp").join("meta"),
            curseforge.join("minecraft").join("Install"),
        ])
    }

    pub fn at(roots: Vec<PathBuf>) -> Others {
        Others { roots: roots.into_iter().filter(|root| root.is_dir()).collect() }
    }

    fn each(&self, place: impl Fn(&Path) -> PathBuf) -> Vec<PathBuf> {
        self.roots.iter().map(|root| place(root)).collect()
    }

    /// Where a sound or texture would be. `hash` is 40 hexadecimal digits.
    pub(crate) fn asset(&self, hash: &str) -> Vec<PathBuf> {
        self.each(|root| root.join("assets").join("objects").join(&hash[..2]).join(hash))
    }

    /// Where the library of that path, already checked to be a safe one, would be.
    pub(crate) fn library(&self, path: &str) -> Vec<PathBuf> {
        self.each(|root| root.join("libraries").join(path))
    }

    /// Where the game's own jar would be.
    pub(crate) fn client(&self, version: &str) -> Vec<PathBuf> {
        let mut places = self.each(|root| root.join("versions").join(version).join(format!("{version}.jar")));
        // Pandora and Prism keep it with the libraries.
        places.extend(self.library(&format!("net/minecraft/{version}/minecraft-client-{version}.jar")));
        places.extend(self.library(&format!("com/mojang/minecraft/{version}/minecraft-{version}-client.jar")));
        places
    }

    /// Where a file of a Java runtime would be. `file`, its path inside the
    /// runtime, was already checked to be a safe one.
    pub(crate) fn java(&self, component: &str, platform: &str, file: &str) -> Vec<PathBuf> {
        let mut places = self.each(|root| root.join("runtime").join(component).join(platform).join(component).join(file));
        places.extend(self.each(|root| root.join("runtime").join(component).join(platform).join(file)));
        places
    }
}

/// Copies the first of `places` whose sha1 is `sha1` to `dest`. False when
/// none is, or when it could not be written: the file is then downloaded.
pub(crate) fn copy_first(places: &[PathBuf], sha1: &str, dest: &Path) -> bool {
    let matching = places.iter().filter_map(|place| std::fs::read(place).ok()).find(|bytes| sha1_bytes(bytes).eq_ignore_ascii_case(sha1));
    matching.is_some_and(|bytes| put(&bytes, dest).is_ok())
}

/// Writes through a `.part`, so `dest` is either absent or whole.
pub(crate) fn put(bytes: &[u8], dest: &Path) -> std::io::Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let part = part_path(dest);
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO: &str = "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d";

    #[test]
    fn only_a_file_with_the_right_content_is_copied() {
        let temp = tempfile::tempdir().unwrap();
        let (broken, good) = (temp.path().join("a"), temp.path().join("b"));
        for root in [&broken, &good] {
            std::fs::create_dir_all(root.join("assets").join("objects").join("aa")).unwrap();
        }
        // The same size, other content: what a damaged copy looks like.
        std::fs::write(broken.join("assets").join("objects").join("aa").join(HELLO), "hellO").unwrap();
        let dest = temp.path().join("ours").join("aa").join(HELLO);

        let others = Others::at(vec![broken.clone(), temp.path().join("not there")]);
        assert_eq!(others.asset(HELLO).len(), 1, "a launcher that is not installed is not looked at");
        assert!(!copy_first(&others.asset(HELLO), HELLO, &dest));
        assert!(!dest.exists());

        let theirs = good.join("assets").join("objects").join("aa").join(HELLO);
        std::fs::write(&theirs, "hello").unwrap();
        assert!(copy_first(&Others::at(vec![broken, good]).asset(HELLO), HELLO, &dest));
        assert_eq!(std::fs::read(&dest).unwrap(), b"hello");
        assert_eq!(std::fs::read(&theirs).unwrap(), b"hello", "theirs stays where it is");
    }
}
