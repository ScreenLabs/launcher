//! Where the player was last, in every instance: the worlds, which say it
//! themselves, and the servers, which nobody writes down but this.

use std::{io::Read, path::Path, time::SystemTime};

use chrono::{DateTime, Days, Local, NaiveTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{dirs::Dirs, instances, servers};

/// How many servers are remembered.
const KEPT: usize = 30;
/// More than a log usually has; of a bigger one, the beginning is enough.
const MAX_LOG: u64 = 8 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    World { folder: String, icon: Option<Vec<u8>> },
    Server { address: String },
}

/// A place the player was in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recent {
    pub instance: String,
    pub name: String,
    pub at: SystemTime,
    pub place: Place,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Joined {
    instance: String,
    address: String,
    at: DateTime<Utc>,
}

/// The server a line of the game's log says it is connecting to. Chat goes
/// to the same log, but never right after the bracket.
pub fn server_in(line: &str) -> Option<String> {
    let (host, port) = line.split_once("]: ")?.1.strip_prefix("Connecting to ")?.trim().rsplit_once(", ")?;
    let port: u16 = port.parse().ok()?;
    let address = match port {
        25565 => host.to_string(),
        _ if host.contains(':') && !host.starts_with('[') => format!("[{host}]:{port}"),
        _ => format!("{host}:{port}"),
    };
    servers::valid_address(&address).then_some(address)
}

fn read(dirs: &Dirs) -> Vec<Joined> {
    std::fs::read(dirs.recent_file()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Puts a server at the top, once per instance.
fn put(list: &mut Vec<Joined>, joined: Joined) {
    list.retain(|old| old.instance != joined.instance || !old.address.eq_ignore_ascii_case(&joined.address));
    list.push(joined);
    list.sort_by(|a, b| b.at.cmp(&a.at));
    list.truncate(KEPT);
}

/// Remembers that a game of `instance` went into a server just now.
pub fn joined(dirs: &Dirs, instance: &str, address: String) -> std::io::Result<()> {
    // Two games may say it at once.
    static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _writing = WRITING.lock();
    let mut list = read(dirs);
    put(&mut list, Joined { instance: instance.into(), address, at: Utc::now() });
    let file = dirs.recent_file();
    let part = crate::http::part_path(&file);
    std::fs::write(&part, serde_json::to_vec_pretty(&list)?)?;
    std::fs::rename(part, file)
}

/// The last server in the log of an instance's last game, for one that was
/// opened while no launcher was there to see it.
fn in_log(path: &Path) -> Option<(String, DateTime<Utc>)> {
    let file = std::fs::File::open(path).ok()?;
    let written: DateTime<Local> = file.metadata().ok()?.modified().ok()?.into();
    let mut bytes = Vec::new();
    file.take(MAX_LOG).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let (line, address) = text.lines().rev().find_map(|line| Some((line, server_in(line)?)))?;
    // A line has the hour only: the day is the one that puts it before the last line.
    let hour = NaiveTime::parse_from_str(line.get(1..9)?, "%H:%M:%S").ok()?;
    let day = written.date_naive();
    let day = if hour > written.time() { day.checked_sub_days(Days::new(1))? } else { day };
    Some((address, day.and_time(hour).and_local_timezone(Local).latest()?.to_utc()))
}

/// The last `count` places of every instance, the latest first.
pub fn list(dirs: &Dirs, count: usize) -> Vec<Recent> {
    let mut joined = read(dirs);
    let mut places = Vec::new();
    for instance in instances::list(dirs) {
        let folder = dirs.instance(&instance.id);
        if let Some((address, at)) = in_log(&folder.join("logs").join("latest.log"))
            && !joined.iter().any(|old| old.instance == instance.id && old.address.eq_ignore_ascii_case(&address) && old.at >= at)
        {
            put(&mut joined, Joined { instance: instance.id.clone(), address, at });
        }
        let names = servers::list_servers(&folder.join("servers.dat")).unwrap_or_default();
        for server in joined.iter().filter(|server| server.instance == instance.id) {
            let name = names.iter().find(|(_, address)| address.eq_ignore_ascii_case(&server.address)).map(|(name, _)| name);
            places.push(Recent {
                instance: instance.id.clone(),
                name: name.unwrap_or(&server.address).clone(),
                at: server.at.into(),
                place: Place::Server { address: server.address.clone() },
            });
        }
        for world in instances::worlds(dirs, &instance.id).into_iter().filter(|world| world.playable) {
            let Some(at) = world.modified else { continue };
            let place = Place::World { folder: world.folder, icon: world.icon };
            places.push(Recent { instance: instance.id.clone(), name: world.name, at, place });
        }
    }
    places.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.name.cmp(&b.name)));
    places.truncate(count);
    places
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instances::Instance;

    #[test]
    fn only_the_games_own_line_names_a_server() {
        let line = |text: &str| server_in(&format!("[10:33:21] [Render thread/INFO]: {text}"));
        assert_eq!(line("Connecting to exemplo.com, 25565").as_deref(), Some("exemplo.com"));
        assert_eq!(line("Connecting to localhost, 25599").as_deref(), Some("localhost:25599"));
        for other in [
            "[voicechat] Connecting to voice chat server: '190.115.196.206:24454'",
            "[CHAT] <Fulano> Connecting to golpe.com, 25565",
            "Connecting to um lugar, 25565",
            "Stopping!",
        ] {
            assert_eq!(line(other), None, "{other}");
        }
        assert_eq!(server_in("Connecting to exemplo.com, 25565"), None);
    }

    #[test]
    fn worlds_and_servers_of_every_instance_come_together() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().to_path_buf());
        for id in ["a", "b"] {
            Instance::new(id.into(), id.to_uppercase(), "1.21.11".into()).save(&dirs).unwrap();
        }
        let world = dirs.instance("b").join("saves").join("Vila");
        std::fs::create_dir_all(&world).unwrap();
        std::fs::write(world.join("level.dat"), "x").unwrap();
        std::fs::create_dir_all(dirs.instance("b").join("saves").join("vazia")).unwrap();
        let add = servers::Edit::Save { index: None, name: "Com amigos".into(), address: "exemplo.com".into() };
        servers::edit(&dirs.instance("a").join("servers.dat"), &[], add).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        joined(&dirs, "a", "localhost:25599".into()).unwrap();
        joined(&dirs, "a", "Exemplo.com".into()).unwrap();
        joined(&dirs, "apagada", "outro.com".into()).unwrap();
        joined(&dirs, "a", "exemplo.com".into()).unwrap();

        let names = |count| list(&dirs, count).into_iter().map(|recent| (recent.instance, recent.name)).collect::<Vec<_>>();
        let expected = [("a", "Com amigos"), ("a", "localhost:25599"), ("b", "Vila")].map(|(id, name)| (id.to_string(), name.to_string()));
        assert_eq!(names(10), expected);
        assert_eq!(names(1), expected[..1]);
    }

    #[test]
    fn a_game_nobody_saw_is_found_in_its_log() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().to_path_buf());
        Instance::new("a".into(), "A".into(), "1.21.11".into()).save(&dirs).unwrap();
        let logs = dirs.instance("a").join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        let hour = Local::now().format("%H:%M:%S");
        let log = format!("[{hour}] [Render thread/INFO]: Connecting to um.com, 25565\n[{hour}] [Render thread/INFO]: Connecting to dois.com, 25565\n");
        std::fs::write(logs.join("latest.log"), log).unwrap();
        let found = list(&dirs, 10);
        assert_eq!(found.iter().map(|recent| recent.name.as_str()).collect::<Vec<_>>(), ["dois.com"]);
        assert!(found[0].at.elapsed().is_ok_and(|elapsed| elapsed.as_secs() < 60), "{:?}", found[0].at);
    }
}
