//! Turns a prepared version into a running game.

use std::{
    ffi::{OsStr, OsString},
    io,
    path::Path,
    process::Stdio,
};

use schema::version::{LaunchArgument, LaunchArgumentValue, MinecraftVersion};
use uuid::Uuid;

use crate::{accounts::AccountKind, install::GameFiles, rules::RuleContext};

pub const LAUNCHER_NAME: &str = "ScreenLauncher";

/// Who is playing. For a Microsoft account `access_token` is a secret: it goes
/// to the game and nowhere else. An offline account carries a placeholder.
#[derive(Clone)]
pub struct Session {
    pub name: String,
    pub uuid: Uuid,
    pub access_token: String,
    pub kind: AccountKind,
}

impl Session {
    /// What must be hidden in the game's output: the token for a Microsoft
    /// account, nothing for an offline one (its placeholder would otherwise
    /// be cut out of unrelated lines).
    pub fn secret(&self) -> &str {
        match self.kind {
            AccountKind::Microsoft => &self.access_token,
            AccountKind::Offline => "",
        }
    }
}

/// The `${user_type}` the game expects for each kind of account.
fn user_type(kind: AccountKind) -> &'static str {
    match kind {
        AccountKind::Microsoft => "msa",
        AccountKind::Offline => "legacy",
    }
}

/// Where the game goes by itself as soon as it opens, on the versions that
/// have Quick Play (1.20 on).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuickPlay {
    /// The address of a server.
    Server(String),
    /// A world, by its folder in `saves/`.
    World(String),
}

#[derive(Clone, Debug, Default)]
pub struct LaunchOptions {
    pub memory_mb: u32,
    /// Java options of the player's own, as [`split_flags`] gives them.
    pub jvm_args: Vec<String>,
    pub quick_play: Option<QuickPlay>,
}

#[derive(thiserror::Error, Clone, Debug, PartialEq, Eq)]
pub enum FlagError {
    #[error("Falta fechar as aspas.")]
    OpenQuote,
    #[error("“{0}” não é uma flag: toda flag começa com -.")]
    NotAFlag(String),
    #[error("{0} não pode ser usada aqui: o launcher já cuida disso ou o jogo não abriria.")]
    Forbidden(String),
}

/// Separates the Java options in `text`. Quotes keep together what has a
/// space in it. What would keep the game from opening is refused.
pub fn split_flags(text: &str) -> Result<Vec<String>, FlagError> {
    /// These take the next word as their value.
    const WITH_VALUE: [&str; 6] = ["--add-opens", "--add-exports", "--add-modules", "--add-reads", "--limit-modules", "--patch-module"];
    const FORBIDDEN: [&str; 16] = [
        "-jar", "-cp", "-classpath", "--class-path", "-p", "--module-path", "-m", "--module", "-version", "--version", "-showversion",
        "-help", "--help", "-h", "-X", "--dry-run",
    ];
    let mut flags: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    for letter in text.chars() {
        match quote {
            Some(open) if letter == open => quote = None,
            Some(_) => word.get_or_insert_default().push(letter),
            None if letter == '"' || letter == '\'' => {
                quote = Some(letter);
                word.get_or_insert_default();
            },
            None if letter.is_whitespace() => flags.extend(word.take()),
            None => word.get_or_insert_default().push(letter),
        }
    }
    if quote.is_some() {
        return Err(FlagError::OpenQuote);
    }
    flags.extend(word);

    for (index, flag) in flags.iter().enumerate() {
        let is_value = index > 0 && WITH_VALUE.contains(&flags[index - 1].as_str());
        if !flag.starts_with('-') && !is_value {
            return Err(FlagError::NotAFlag(flag.clone()));
        }
        if FORBIDDEN.contains(&flag.split('=').next().unwrap_or_default()) {
            return Err(FlagError::Forbidden(flag.clone()));
        }
    }
    Ok(flags)
}

/// Everything after the `java` executable: JVM options, main class, game
/// options. Each element is one argument, whatever characters it holds.
pub fn build_args(
    version: &MinecraftVersion,
    files: &GameFiles,
    game_dir: &Path,
    session: &Session,
    options: &LaunchOptions,
) -> Vec<OsString> {
    let context = ArgumentContext {
        rules: RuleContext {
            quick_play_multiplayer: matches!(options.quick_play, Some(QuickPlay::Server(_))),
            quick_play_singleplayer: matches!(options.quick_play, Some(QuickPlay::World(_))),
        },
        version,
        files,
        game_dir,
        session,
        options,
        classpath: std::env::join_paths(&files.classpath).unwrap_or_default(),
        uuid_text: session.uuid.as_simple().to_string(),
    };

    // The game prints accents and symbols; without these Java on Windows
    // would write them in the system code page.
    let mut args: Vec<OsString> =
        ["-Dfile.encoding=UTF-8", "-Dstdout.encoding=UTF-8", "-Dstderr.encoding=UTF-8"].map(OsString::from).to_vec();
    args.push(format!("-Xmx{}m", options.memory_mb.max(512)).into());
    // After the memory: of two of the same, Java takes the last.
    args.extend(options.jvm_args.iter().map(OsString::from));

    let (jvm, game) = match &version.arguments {
        Some(arguments) => (&arguments.jvm[..], &arguments.game[..]),
        None => (&[][..], &[][..]),
    };
    context.expand_all(jvm, &mut args);
    args.push(version.main_class.as_str().into());
    context.expand_all(game, &mut args);
    args
}

struct ArgumentContext<'a> {
    rules: RuleContext,
    version: &'a MinecraftVersion,
    files: &'a GameFiles,
    game_dir: &'a Path,
    session: &'a Session,
    options: &'a LaunchOptions,
    classpath: OsString,
    uuid_text: String,
}

impl ArgumentContext<'_> {
    fn expand_all(&self, arguments: &[LaunchArgument], out: &mut Vec<OsString>) {
        for argument in arguments {
            let value = match argument {
                LaunchArgument::Single(value) => value,
                LaunchArgument::Ruled(ruled) if self.rules.check_rules(&ruled.rules) => &ruled.value,
                LaunchArgument::Ruled(_) => continue,
            };
            match value {
                LaunchArgumentValue::Single(text) => out.push(self.expand(text)),
                LaunchArgumentValue::Multiple(texts) => out.extend(texts.iter().map(|text| self.expand(text))),
            }
        }
    }

    /// Replaces every `${name}` in one argument.
    fn expand(&self, argument: &str) -> OsString {
        let mut expanded = OsString::new();
        let mut rest = argument;
        while let Some(start) = rest.find("${") {
            let Some(length) = rest[start..].find('}') else { break };
            expanded.push(&rest[..start]);
            expanded.push(self.value_of(&rest[start + 2..start + length]));
            rest = &rest[start + length + 1..];
        }
        expanded.push(rest);
        expanded
    }

    fn value_of(&self, name: &str) -> &OsStr {
        match name {
            "natives_directory" => self.files.natives_dir.as_os_str(),
            "library_directory" => self.files.libraries_dir.as_os_str(),
            "classpath_separator" => OsStr::new(if cfg!(windows) { ";" } else { ":" }),
            "classpath" => &self.classpath,
            "launcher_name" => OsStr::new(LAUNCHER_NAME),
            "launcher_version" => OsStr::new(env!("CARGO_PKG_VERSION")),
            "auth_player_name" => OsStr::new(&self.session.name),
            "auth_uuid" => OsStr::new(&self.uuid_text),
            "auth_access_token" | "auth_session" => OsStr::new(&self.session.access_token),
            "version_name" => OsStr::new(self.version.id.as_str()),
            "version_type" => OsStr::new("release"),
            "game_directory" => self.game_dir.as_os_str(),
            "assets_root" | "game_assets" => self.files.assets_root.as_os_str(),
            "assets_index_name" => OsStr::new(&self.files.asset_index),
            "user_type" => OsStr::new(user_type(self.session.kind)),
            "user_properties" => OsStr::new("{}"),
            "quickPlayMultiplayer" => match &self.options.quick_play {
                Some(QuickPlay::Server(address)) => OsStr::new(address),
                _ => OsStr::new(""),
            },
            "quickPlaySingleplayer" => match &self.options.quick_play {
                Some(QuickPlay::World(folder)) => OsStr::new(folder),
                _ => OsStr::new(""),
            },
            // Only used for telemetry.
            "clientid" | "auth_xuid" => OsStr::new(""),
            unknown => {
                log::warn!("argumento do jogo com valor desconhecido: ${{{unknown}}}");
                OsStr::new("")
            },
        }
    }
}

/// Hides the account token in a line of game output.
pub fn redact(line: &str, token: &str) -> String {
    if token.is_empty() { line.to_string() } else { line.replace(token, "***") }
}

/// Starts the game with its output on pipes, so the launcher can show it.
pub fn spawn(java: &Path, args: Vec<OsString>, game_dir: &Path) -> io::Result<tokio::process::Child> {
    let mut command = tokio::process::Command::new(java);
    command.args(args).current_dir(game_dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    without_window(&mut command);
    command.spawn()
}

/// Keeps Windows from opening a console for the program.
pub(crate) fn without_window(command: &mut tokio::process::Command) {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::meta::tests::merged_fixture;

    const TOKEN: &str = "eyJhbGciOiJIUzI1NiJ9.secret-token";

    fn files(root: &Path) -> GameFiles {
        GameFiles {
            java: root.join("runtimes").join("bin").join("java"),
            classpath: vec![root.join("libraries").join("a.jar"), root.join("versions").join("1.21.11.jar")],
            libraries_dir: root.join("libraries"),
            assets_root: root.join("assets"),
            asset_index: "29".into(),
            natives_dir: root.join("natives"),
        }
    }

    fn session() -> Session {
        Session { name: "Jogador".into(), uuid: Uuid::from_u128(0x1234), access_token: TOKEN.into(), kind: AccountKind::Microsoft }
    }

    #[test]
    fn offline_session_passes_its_placeholder_token_and_hides_nothing() {
        let session =
            Session { name: "Alt_01".into(), uuid: Uuid::from_u128(1), access_token: "0".into(), kind: AccountKind::Offline };
        let root = PathBuf::from("root");
        let options = LaunchOptions { memory_mb: 4096, ..LaunchOptions::default() };
        let args = build_args(&merged_fixture(), &files(&root), &root.join("game"), &session, &options);
        assert_eq!(after(&args, "--accessToken").unwrap(), "0");
        assert_eq!(after(&args, "--username").unwrap(), "Alt_01");
        assert_eq!(session.secret(), "");
        assert_eq!(redact("Chunk 10 de 100", session.secret()), "Chunk 10 de 100");
    }

    #[test]
    fn microsoft_session_hides_its_token() {
        assert_eq!(session().secret(), TOKEN);
    }

    #[test]
    fn user_type_follows_the_account_kind() {
        assert_eq!(user_type(AccountKind::Microsoft), "msa");
        assert_eq!(user_type(AccountKind::Offline), "legacy");
    }

    fn args(root: &Path, game_dir: &Path, server: Option<&str>) -> Vec<OsString> {
        args_into(root, game_dir, server.map(|address| QuickPlay::Server(address.into())))
    }

    fn args_into(root: &Path, game_dir: &Path, quick_play: Option<QuickPlay>) -> Vec<OsString> {
        let options = LaunchOptions { memory_mb: 4096, quick_play, ..LaunchOptions::default() };
        build_args(&merged_fixture(), &files(root), game_dir, &session(), &options)
    }

    fn after<'a>(args: &'a [OsString], flag: &str) -> Option<&'a OsString> {
        args.iter().position(|arg| arg == flag).and_then(|index| args.get(index + 1))
    }

    #[test]
    fn args_contain_expanded_placeholders() {
        let root = PathBuf::from("root");
        let args = args(&root, &root.join("game"), Some("redescreen.com"));
        for arg in &args {
            assert!(!arg.to_string_lossy().contains("${"), "{arg:?}");
        }
        assert_eq!(after(&args, "--username").unwrap(), "Jogador");
        assert_eq!(after(&args, "--accessToken").unwrap(), TOKEN);
        assert_eq!(after(&args, "--uuid").unwrap(), "00000000000000000000000000001234");
        assert_eq!(after(&args, "--assetIndex").unwrap(), "29");
        assert_eq!(after(&args, "--version").unwrap(), "1.21.11");
    }

    #[test]
    fn main_class_sits_between_jvm_and_game_args() {
        let root = PathBuf::from("root");
        let args = args(&root, &root.join("game"), None);
        let main = args.iter().position(|arg| arg == "net.fabricmc.loader.impl.launch.knot.KnotClient").expect("main class");
        let classpath = args.iter().position(|arg| arg == "-cp").unwrap();
        let username = args.iter().position(|arg| arg == "--username").unwrap();
        assert!(classpath < main && main < username);
    }

    #[test]
    fn classpath_joins_every_jar() {
        let root = PathBuf::from("root");
        let args = args(&root, &root.join("game"), None);
        let expected = std::env::join_paths(files(&root).classpath).unwrap();
        assert_eq!(after(&args, "-cp").unwrap(), &expected);
    }

    #[test]
    fn quick_play_adds_the_argument_of_where_it_goes() {
        let root = PathBuf::from("root");
        let with = args(&root, &root.join("game"), Some("redescreen.com"));
        assert_eq!(after(&with, "--quickPlayMultiplayer").unwrap(), "redescreen.com");
        assert!(after(&with, "--quickPlaySingleplayer").is_none());

        let world = args_into(&root, &root.join("game"), Some(QuickPlay::World("Mundo do João (1)".into())));
        assert_eq!(after(&world, "--quickPlaySingleplayer").unwrap(), "Mundo do João (1)");
        assert!(after(&world, "--quickPlayMultiplayer").is_none());

        let without = args(&root, &root.join("game"), None);
        assert!(!without.iter().any(|arg| arg.to_string_lossy().starts_with("--quickPlay")));
    }

    #[test]
    fn memory_flag_present() {
        let root = PathBuf::from("root");
        assert!(args(&root, &root.join("game"), None).iter().any(|arg| arg == "-Xmx4096m"));
    }

    #[test]
    fn the_players_flags_come_after_the_memory_and_before_the_game() {
        let root = PathBuf::from("root");
        let jvm_args = split_flags("-XX:+UseZGC -Xmx9g").unwrap();
        let options = LaunchOptions { memory_mb: 4096, jvm_args, quick_play: None };
        let args = build_args(&merged_fixture(), &files(&root), &root.join("game"), &session(), &options);
        let at = |wanted: &str| args.iter().position(|arg| arg == wanted).expect("there");
        assert!(at("-Xmx4096m") < at("-XX:+UseZGC") && at("-XX:+UseZGC") < at("-Xmx9g"));
        assert!(at("-Xmx9g") < at("net.fabricmc.loader.impl.launch.knot.KnotClient"));
    }

    #[test]
    fn flags_are_split_and_checked() {
        let split = |text| split_flags(text).unwrap();
        assert!(split("  \n ").is_empty());
        assert_eq!(split("-Xms2G\n -Dnome=\"João Silva\" '-Dx=a b'"), ["-Xms2G", "-Dnome=João Silva", "-Dx=a b"]);
        assert_eq!(split("--add-opens java.base/java.lang=ALL-UNNAMED").len(), 2);
        assert_eq!(split_flags("-Dx=\"a"), Err(FlagError::OpenQuote));
        assert_eq!(split_flags("Xmx2G"), Err(FlagError::NotAFlag("Xmx2G".into())));
        assert_eq!(split_flags("-Xmx2G @arquivo"), Err(FlagError::NotAFlag("@arquivo".into())));
        for refused in ["-jar", "-cp", "--class-path=x", "-version", "--module"] {
            assert_eq!(split_flags(refused), Err(FlagError::Forbidden(refused.into())));
        }
    }

    #[test]
    fn demo_and_resolution_args_are_absent() {
        let root = PathBuf::from("root");
        let args = args(&root, &root.join("game"), None);
        for unwanted in ["--demo", "--width", "--height", "--quickPlayPath"] {
            assert!(!args.iter().any(|arg| arg == unwanted), "{unwanted}");
        }
    }

    #[test]
    fn paths_with_spaces_and_accents_stay_one_argument() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("João Silva");
        let game_dir = root.join("instances").join("1.21.11");

        let args = args(&root, &game_dir, None);

        assert_eq!(after(&args, "--gameDir").unwrap(), game_dir.as_os_str());
        assert_eq!(after(&args, "--assetsDir").unwrap(), root.join("assets").as_os_str());
        let mut natives = OsString::from("-Djava.library.path=");
        natives.push(root.join("natives"));
        assert!(args.contains(&natives));
    }

    #[test]
    fn redact_hides_token() {
        assert_eq!(redact(&format!("Setting user: Jogador token {TOKEN}!"), TOKEN), "Setting user: Jogador token ***!");
        assert_eq!(redact("nothing secret here", TOKEN), "nothing secret here");
        assert_eq!(redact("an empty token changes nothing", ""), "an empty token changes nothing");
    }
}
