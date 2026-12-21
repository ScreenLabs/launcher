//! The game's multiplayer list (`servers.dat`).

use std::{io, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerListChange {
    /// There was no list; one was created with the server in it.
    Created,
    /// The server was added on top of the player's own entries.
    Added,
    AlreadyPresent,
    /// The file exists but could not be understood, so it was left as it is.
    SkippedUnreadable,
}

/// Makes sure `address` is in the multiplayer list, keeping every entry the
/// player already has. A file that can't be read is never overwritten.
pub fn ensure_server(path: &Path, name: &str, address: &str) -> io::Result<ServerListChange> {
    let (mut nbt, change) = match std::fs::read(path) {
        Ok(bytes) => match read(&bytes) {
            Some(nbt) => (nbt, ServerListChange::Added),
            None => return Ok(ServerListChange::SkippedUnreadable),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => (nbt::NBT::new(), ServerListChange::Created),
        Err(error) => return Err(error),
    };

    let Some(mut root) = nbt.as_compound_mut() else {
        return Ok(ServerListChange::SkippedUnreadable);
    };

    if let Some(servers) = root.find_list("servers", nbt::TAG_COMPOUND_ID) {
        let present = servers
            .iter()
            .filter_map(|entry| entry.as_compound())
            .any(|entry| entry.find_string("ip").is_some_and(|ip| ip.eq_ignore_ascii_case(address)));
        if present {
            return Ok(ServerListChange::AlreadyPresent);
        }
    } else if root.contains_key("servers") {
        // An empty list has no element type yet; anything else under this
        // name is not a server list this code understands.
        if root.find_list_of_any("servers").is_some_and(|list| list.len() == 0) {
            root.remove("servers");
        } else {
            return Ok(ServerListChange::SkippedUnreadable);
        }
    }

    if root.find_list("servers", nbt::TAG_COMPOUND_ID).is_none() {
        root.create_list("servers", nbt::TAG_COMPOUND_ID);
    }
    let mut servers = root.find_list_mut("servers", nbt::TAG_COMPOUND_ID).expect("a lista acabou de ser criada");
    let mut entry = servers.create_compound();
    entry.insert_string("name", name.to_string());
    entry.insert_string("ip", address.to_string());
    let last = servers.len() - 1;
    servers.move_index(last, 0);

    save(path, &nbt)?;
    Ok(change)
}

fn save(path: &Path, nbt: &nbt::NBT) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = crate::http::part_path(path);
    std::fs::write(&temporary, nbt::encode::write_named(nbt))?;
    std::fs::rename(&temporary, path)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Save { index: Option<usize>, name: String, address: String },
    Remove(usize),
    Move { from: usize, to: usize },
}

pub fn valid_address(address: &str) -> bool {
    if address.is_empty() || address.len() > 255 || address.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if address.parse::<std::net::Ipv6Addr>().is_ok() {
        return true;
    }
    let (host, port) = crate::ping::split_host_port(address);
    if port == Some(0) || host.is_empty() {
        return false;
    }
    if address.starts_with('[') {
        return host.parse::<std::net::Ipv6Addr>().is_ok() && (address.ends_with(']') || port.is_some());
    }
    host.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_')) && host.chars().any(char::is_alphanumeric)
}

/// Apply indices only to the list the player saw. Keep any additional tags
/// written by the game, even if they changed since the list was opened.
pub fn edit(path: &Path, expected: &[(String, String)], edit: Edit) -> io::Result<()> {
    let changed = || io::Error::other("A lista mudou ou está ilegível. Atualize e tente novamente.");
    let mut nbt = match std::fs::read(path) {
        Ok(bytes) => read(&bytes).ok_or_else(changed)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let mut nbt = nbt::NBT::new();
            nbt.as_compound_mut().unwrap().create_list("servers", nbt::TAG_COMPOUND_ID);
            nbt
        },
        Err(error) => return Err(error),
    };
    if entries(&nbt).as_deref() != Some(expected) {
        return Err(changed());
    }
    let mut root = nbt.as_compound_mut().ok_or_else(changed)?;
    if expected.is_empty() {
        root.remove("servers");
        root.create_list("servers", nbt::TAG_COMPOUND_ID);
    }
    let mut list = root.find_list_mut("servers", nbt::TAG_COMPOUND_ID).ok_or_else(changed)?;
    match edit {
        Edit::Save { index, name, address } => {
            if name.trim().is_empty() || name.len() > 1024 || !valid_address(&address) {
                return Err(io::Error::other("Confira o nome e o endereço do servidor."));
            }
            let mut entry = match index {
                Some(i) => list.compound_mut(i).ok_or_else(changed)?,
                None => list.create_compound(),
            };
            entry.remove("name");
            entry.remove("ip");
            entry.insert_string("name", name);
            entry.insert_string("ip", address);
        },
        Edit::Remove(index) if list.remove_index(index) => {},
        Edit::Move { from, to } if list.move_index(from, to) => {},
        _ => return Err(changed()),
    }
    save(path, &nbt)
}

/// `(name, address)` of every entry, in the order the game shows them.
pub fn list_servers(path: &Path) -> Option<Vec<(String, String)>> {
    entries(&read(&std::fs::read(path).ok()?)?)
}

fn entries(nbt: &nbt::NBT) -> Option<Vec<(String, String)>> {
    let root = nbt.as_compound()?;
    if root.find_list_of_any("servers").is_some_and(|list| list.len() == 0) {
        return Some(Vec::new());
    }
    let servers = root.find_list("servers", nbt::TAG_COMPOUND_ID)?;
    Some(
        servers
            .iter()
            .filter_map(|entry| entry.as_compound())
            .map(|entry| {
                let text = |key| entry.find_string(key).cloned().unwrap_or_default();
                (text("name"), text("ip"))
            })
            .collect(),
    )
}

/// Parses the file, treating anything odd, a decoder panic included, as
/// "not readable". The bytes come from the player's disk and may be damaged.
fn read(bytes: &[u8]) -> Option<nbt::NBT> {
    if bytes.is_empty() {
        return None;
    }
    let bytes = bytes.to_vec();
    std::panic::catch_unwind(move || nbt::decode::read_named(&mut &bytes[..]).ok()).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (&str, &str) = ("Rede Screen", "redescreen.com");

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(name, ip)| (name.to_string(), ip.to_string())).collect()
    }

    fn write_list(path: &Path, servers: &[(&str, &str)]) {
        let mut nbt = nbt::NBT::new();
        let mut root = nbt.as_compound_mut().unwrap();
        let mut list = root.create_list("servers", nbt::TAG_COMPOUND_ID);
        for (name, ip) in servers {
            let mut entry = list.create_compound();
            entry.insert_string("name", name.to_string());
            entry.insert_string("ip", ip.to_string());
            entry.insert_byte("acceptTextures", 1);
        }
        std::fs::write(path, nbt::encode::write_named(&nbt)).unwrap();
    }

    #[test]
    fn editing_and_moving_preserve_the_games_tags() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("servers.dat");
        write_list(&path, &[SCREEN]);
        let save = |index, name: &str, ip: &str| Edit::Save { index, name: name.into(), address: ip.into() };
        let apply = |action| edit(&path, &list_servers(&path).unwrap(), action).unwrap();
        apply(save(None, "Outro", "localhost:25599"));
        apply(save(Some(0), "Amigos", "[::1]:25565"));
        apply(Edit::Move { from: 0, to: 1 });
        assert_eq!(list_servers(&path).unwrap(), pairs(&[("Outro", "localhost:25599"), ("Amigos", "[::1]:25565")]));
        apply(Edit::Remove(0));
        let data = read(&std::fs::read(&path).unwrap()).unwrap();
        let root = data.as_compound().unwrap();
        let list = root.find_list("servers", nbt::TAG_COMPOUND_ID).unwrap();
        assert_eq!(list.get(0).unwrap().as_compound().unwrap().find_byte("acceptTextures"), Some(&1));
        apply(Edit::Remove(0));
        assert!(list_servers(&path).unwrap().is_empty());
    }

    #[test]
    fn edits_create_missing_lists_and_refuse_stale_or_invalid_changes() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("game").join("servers.dat");
        edit(&path, &[], Edit::Save { index: None, name: "Local".into(), address: "localhost".into() }).unwrap();
        let before = std::fs::read(&path).unwrap();
        assert!(edit(&path, &[], Edit::Remove(0)).is_err());
        let list = list_servers(&path).unwrap();
        assert!(edit(&path, &list, Edit::Move { from: 0, to: 1 }).is_err());
        for ip in ["", "a b", "https://host", "host:0", "host:65536", "host:abc", "[::1]:"] {
            assert!(!valid_address(ip), "{ip}");
        }
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::write(&path, b"bad").unwrap();
        assert!(edit(&path, &list, Edit::Remove(0)).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"bad");
    }

    #[test]
    fn creates_file_when_missing() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("game").join("servers.dat");

        assert_eq!(ensure_server(&path, SCREEN.0, SCREEN.1).unwrap(), ServerListChange::Created);

        assert_eq!(list_servers(&path).unwrap(), pairs(&[SCREEN]));
    }

    #[test]
    fn adds_entry_and_preserves_existing() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("servers.dat");
        write_list(&path, &[("Amigos", "mc.exemplo.net"), ("Outro", "outro.exemplo.net:25570")]);

        assert_eq!(ensure_server(&path, SCREEN.0, SCREEN.1).unwrap(), ServerListChange::Added);

        assert_eq!(
            list_servers(&path).unwrap(),
            pairs(&[SCREEN, ("Amigos", "mc.exemplo.net"), ("Outro", "outro.exemplo.net:25570")])
        );
    }

    #[test]
    fn keeps_other_fields_of_existing_entries() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("servers.dat");
        write_list(&path, &[("Amigos", "mc.exemplo.net")]);

        ensure_server(&path, SCREEN.0, SCREEN.1).unwrap();

        let bytes = std::fs::read(&path).unwrap();
        let nbt = nbt::decode::read_named(&mut &bytes[..]).unwrap();
        let root = nbt.as_compound().unwrap();
        let list = root.find_list("servers", nbt::TAG_COMPOUND_ID).unwrap();
        let friends = list.get(1).unwrap().as_compound().unwrap();
        assert_eq!(friends.find_byte("acceptTextures"), Some(&1));
    }

    #[test]
    fn does_not_duplicate() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("servers.dat");
        write_list(&path, &[("Amigos", "mc.exemplo.net"), ("meu screen", "RedeScreen.com")]);
        let before = std::fs::read(&path).unwrap();

        assert_eq!(ensure_server(&path, SCREEN.0, SCREEN.1).unwrap(), ServerListChange::AlreadyPresent);
        assert_eq!(ensure_server(&path, SCREEN.0, SCREEN.1).unwrap(), ServerListChange::AlreadyPresent);

        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn unreadable_file_is_left_untouched() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("servers.dat");
        for garbage in [&b"\x0a\x00\x00\x09\x00\x07servers\xff\xff\xff\xff\xff"[..], b"not nbt at all", b"\x0a", b""] {
            std::fs::write(&path, garbage).unwrap();

            assert_eq!(ensure_server(&path, SCREEN.0, SCREEN.1).unwrap(), ServerListChange::SkippedUnreadable, "{garbage:?}");

            assert_eq!(std::fs::read(&path).unwrap(), garbage);
        }
    }

    #[test]
    fn empty_list_written_by_the_game_is_filled() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("servers.dat");
        // What the game writes when the player has no servers: a list of "end" tags.
        std::fs::write(&path, b"\x0a\x00\x00\x09\x00\x07servers\x00\x00\x00\x00\x00\x00").unwrap();

        assert_eq!(ensure_server(&path, SCREEN.0, SCREEN.1).unwrap(), ServerListChange::Added);

        assert_eq!(list_servers(&path).unwrap(), pairs(&[SCREEN]));
    }
}
