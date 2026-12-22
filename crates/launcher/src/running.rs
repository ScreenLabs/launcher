//! The games that are open, written down, so a launcher that was closed
//! finds them again: a game goes on without the launcher that opened it.

use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{accounts::Account, config::write_json_atomic, dirs::Dirs, games::GameInfo};

/// How much of what a game wrote before the launcher came back is read.
const MAX_BEFORE: u64 = 2 * 1024 * 1024;

/// An open game, as it is on disk: one file for each.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Record {
    pub pid: u32,
    /// When the system says the process started. A number of a process is
    /// used again after it ends, so the number alone says nothing.
    #[serde(default)]
    pub born: u64,
    pub account: Account,
    pub instance: String,
    pub instance_name: String,
    pub minecraft: String,
    pub started: DateTime<Utc>,
}

impl Record {
    /// Writes down that `game` is the process `pid`.
    pub fn keep(dirs: &Dirs, game: &GameInfo, pid: u32) -> io::Result<Record> {
        let record = Record {
            pid,
            born: process::born(pid)?,
            account: game.account.clone(),
            instance: game.instance.clone(),
            instance_name: game.instance_name.clone(),
            minecraft: game.mc_version.clone(),
            started: Utc::now(),
        };
        std::fs::create_dir_all(dirs.running())?;
        write_json_atomic(&record.file(dirs), &record)?;
        Ok(record)
    }

    fn file(&self, dirs: &Dirs) -> PathBuf {
        dirs.running().join(format!("{}.json", self.pid))
    }

    /// Erases it. `false` when it was erased already: two launchers may be
    /// watching the same game, and only one of them counts its time.
    pub fn forget(&self, dirs: &Dirs) -> bool {
        match std::fs::remove_file(self.file(dirs)) {
            Ok(()) => true,
            Err(error) => error.kind() != io::ErrorKind::NotFound,
        }
    }
}

/// The games written down that are still open. The others are erased.
pub fn still_open(dirs: &Dirs) -> Vec<(Record, Process)> {
    let Ok(files) = std::fs::read_dir(dirs.running()) else {
        return Vec::new();
    };
    let mut open = Vec::new();
    for file in files.flatten() {
        let path = file.path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let record = std::fs::read(&path).ok().and_then(|bytes| serde_json::from_slice::<Record>(&bytes).ok());
        let found = record.and_then(|record| {
            let process = Process::find(&record, &dirs.instance(&record.instance))?;
            Some((record, process))
        });
        match found {
            Some(found) => open.push(found),
            None => {
                let _ = std::fs::remove_file(&path);
            },
        }
    }
    open.sort_by_key(|(record, _)| record.started);
    open
}

pub use process::Process;

#[cfg(windows)]
mod process {
    use std::{
        io,
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        path::Path,
    };

    use windows::Win32::{
        Foundation::{FILETIME, HANDLE, WAIT_TIMEOUT},
        System::Threading::{
            GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess,
            WaitForSingleObject,
        },
    };

    /// A process of another launcher. While this is held, its number is not
    /// given to another one.
    pub struct Process(OwnedHandle);

    impl Process {
        pub fn find(record: &super::Record, _folder: &Path) -> Option<Process> {
            let process = Process::open(record.pid).ok()?;
            (process.born().ok()? == record.born && process.is_open()).then_some(process)
        }

        fn open(pid: u32) -> io::Result<Process> {
            let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
            // SAFETY: the handle that comes back is ours alone, and closed once, by `OwnedHandle`.
            unsafe { Ok(Process(OwnedHandle::from_raw_handle(OpenProcess(access, false, pid)?.0))) }
        }

        fn handle(&self) -> HANDLE {
            HANDLE(self.0.as_raw_handle())
        }

        fn born(&self) -> io::Result<u64> {
            let [mut born, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
            // SAFETY: the handle is open and the four places outlive the call.
            unsafe { GetProcessTimes(self.handle(), &mut born, &mut ended, &mut kernel, &mut user)? };
            Ok(u64::from(born.dwHighDateTime) << 32 | u64::from(born.dwLowDateTime))
        }

        pub fn is_open(&self) -> bool {
            // SAFETY: the handle is open; no wait is asked for.
            unsafe { WaitForSingleObject(self.handle(), 0) == WAIT_TIMEOUT }
        }

        pub fn kill(&self) {
            // SAFETY: the handle is open.
            if let Err(error) = unsafe { TerminateProcess(self.handle(), 1) } {
                log::warn!("não consegui fechar o jogo: {error}");
            }
        }
    }

    pub fn born(pid: u32) -> io::Result<u64> {
        Process::open(pid)?.born()
    }
}

#[cfg(not(windows))]
mod process {
    use std::{
        io,
        path::{Path, PathBuf},
        process::Command,
    };

    /// A process of another launcher, known by the folder of its instance,
    /// which the game is told when it opens.
    pub struct Process {
        pid: u32,
        folder: PathBuf,
    }

    impl Process {
        pub fn find(record: &super::Record, folder: &Path) -> Option<Process> {
            let process = Process { pid: record.pid, folder: folder.to_path_buf() };
            process.is_open().then_some(process)
        }

        pub fn is_open(&self) -> bool {
            let told = Command::new("ps").args(["-ww", "-o", "args=", "-p", &self.pid.to_string()]).output();
            told.is_ok_and(|told| String::from_utf8_lossy(&told.stdout).contains(&*self.folder.to_string_lossy()))
        }

        pub fn kill(&self) {
            if self.is_open()
                && let Err(error) = Command::new("kill").args(["-9", &self.pid.to_string()]).status()
            {
                log::warn!("não consegui fechar o jogo: {error}");
            }
        }
    }

    pub fn born(_pid: u32) -> io::Result<u64> {
        Ok(0)
    }
}

/// Follows the file a game writes its log to: what it prints goes to the
/// launcher that opened it, which is not there anymore.
pub struct Tail {
    path: PathBuf,
    read: u64,
    /// The start of a line whose end was not written yet.
    rest: Vec<u8>,
}

impl Tail {
    pub fn new(folder: &Path) -> Tail {
        Tail { path: folder.join("logs").join("latest.log"), read: 0, rest: Vec::new() }
    }

    /// The lines written since the last time; the first time, the last ones there are.
    pub fn lines(&mut self) -> Vec<String> {
        self.more().unwrap_or_default()
    }

    fn more(&mut self) -> io::Result<Vec<String>> {
        let mut file = File::open(&self.path)?;
        let size = file.metadata()?.len();
        if size < self.read {
            // Another day, another file.
            self.read = 0;
            self.rest.clear();
        }
        let cut = size - self.read > MAX_BEFORE;
        if cut {
            self.read = size - MAX_BEFORE;
            self.rest.clear();
        }
        file.seek(SeekFrom::Start(self.read))?;
        self.read += file.take(MAX_BEFORE).read_to_end(&mut self.rest)? as u64;
        let Some(end) = self.rest.iter().rposition(|byte| *byte == b'\n') else {
            return Ok(Vec::new());
        };
        let whole: Vec<u8> = self.rest.drain(..=end).collect();
        let text = String::from_utf8_lossy(&whole);
        // Cut, it starts in the middle of a line.
        Ok(text.lines().skip(usize::from(cut)).map(|line| line.trim_end().to_string()).collect())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::{io::Write, time::Instant};

    use uuid::Uuid;

    use super::*;
    use crate::accounts::AccountKind;

    fn game() -> GameInfo {
        GameInfo {
            id: 1,
            account: Account { uuid: Uuid::from_u128(1), name: "Alt_01".into(), kind: AccountKind::Offline },
            instance: "a".into(),
            instance_name: "A".into(),
            mc_version: "26.4".into(),
            started: Instant::now(),
        }
    }

    /// Something that stays open for a while, told the folder of the instance as a game is.
    pub fn sleeper(folder: &Path) -> std::process::Child {
        let mut command = if cfg!(windows) {
            let mut command = std::process::Command::new("ping");
            command.args(["-n", "60", "127.0.0.1"]);
            command
        } else {
            let mut command = std::process::Command::new("sh");
            command.args(["-c", "sleep 60; true"]).arg(folder);
            command
        };
        command.stdout(std::process::Stdio::null()).spawn().unwrap()
    }

    #[test]
    fn an_open_game_is_found_again_and_a_closed_one_is_forgotten() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().to_path_buf());
        assert!(still_open(&dirs).is_empty());
        let mut child = sleeper(&dirs.instance("a"));
        let record = Record::keep(&dirs, &game(), child.id()).unwrap();

        let found = still_open(&dirs);
        assert_eq!(found.iter().map(|(record, _)| record).collect::<Vec<_>>(), [&record]);
        found[0].1.kill();
        child.wait().unwrap();
        assert!(!found[0].1.is_open());
        assert!(still_open(&dirs).is_empty());
        assert!(!record.forget(&dirs), "gone with the game");
    }

    #[cfg(windows)]
    #[test]
    fn another_process_with_the_same_number_is_not_the_game() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::at(temp.path().to_path_buf());
        let mut record = Record::keep(&dirs, &game(), std::process::id()).unwrap();
        record.born -= 1;
        write_json_atomic(&record.file(&dirs), &record).unwrap();
        assert!(still_open(&dirs).is_empty());
        std::fs::write(dirs.running().join("1.json"), "lixo").unwrap();
        assert!(still_open(&dirs).is_empty());
        assert_eq!(std::fs::read_dir(dirs.running()).unwrap().count(), 0);
    }

    #[test]
    fn the_log_is_followed_line_by_line() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("logs").join("latest.log");
        let mut tail = Tail::new(temp.path());
        assert!(tail.lines().is_empty(), "no file yet");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = File::create(&path).unwrap();
        file.write_all(b"um\r\ndois\ntr").unwrap();
        assert_eq!(tail.lines(), ["um", "dois"]);
        assert!(tail.lines().is_empty());
        file.write_all("ês\n".as_bytes()).unwrap();
        assert_eq!(tail.lines(), ["três"]);
        std::fs::write(&path, "novo\n").unwrap();
        assert_eq!(tail.lines(), ["novo"]);

        let long = format!("{}\nfim\n", "x".repeat(MAX_BEFORE as usize));
        std::fs::write(&path, long).unwrap();
        assert_eq!(Tail::new(temp.path()).lines(), ["fim"]);
    }
}
