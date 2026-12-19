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

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = crate::http::part_path(path);
    std::fs::write(&temporary, nbt::encode::write_named(&nbt))?;
    std::fs::rename(&temporary, path)?;
    Ok(change)
}

/// `(name, address)` of every entry, in the order the game shows them.
pub fn list_servers(path: &Path) -> Option<Vec<(String, String)>> {
    let nbt = read(&std::fs::read(path).ok()?)?;
    let root = nbt.as_compound()?;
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
