//! Terminal commands that drive the same code as the window.

use std::{process::ExitCode, sync::Arc};

use launcher::{
    account::{self, AccountError},
    accounts::Accounts,
    backend,
    config::Config,
    dirs::Dirs,
    http,
    install::{Progress, ProgressUpdate},
    instances::{self, Instance},
    launch, mods,
    pack::{self, Pack},
    ping, servers,
    update::{self, Outcome},
    versions::{self, Offered, Sources},
};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

const HELP: &str = "\
Uso: screen-launcher [comando]

Sem comando abre a janela.

  ping                         mostra o status do servidor do pack
  update                       procura um launcher mais novo e instala
  instances                    lista as instâncias (* marca a selecionada)
  mods [instância]             mostra quais mods a instância recebe
  prepare [instância]          baixa jogo, Java e mods, sem abrir
  launch [instância] [opções]  baixa o que falta e abre o jogo
      --no-connect             abre no menu, sem entrar no servidor
      --fake-session           (só build de desenvolvimento) sem conta:
                               o jogo abre mas não entra em servidor
      --account <nome>     abre com essa conta guardada (padrão: a selecionada)

A instância vale pelo nome da pasta ou pelo nome dela; sem ela, a selecionada.
Uma versão do Minecraft no lugar (1.20.1, por exemplo) usa a instância dessa
versão; prepare e launch criam uma quando ainda não há.
";

pub fn run(arguments: &[String]) -> ExitCode {
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime");
    match runtime.block_on(dispatch(arguments)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("erro: {message}");
            ExitCode::FAILURE
        },
    }
}

async fn dispatch(arguments: &[String]) -> Result<(), String> {
    // The account name is a value, not a flag or a word, so it comes out first.
    let mut arguments = arguments.to_vec();
    let chosen = take_option(&mut arguments, "--account")?;
    let flags: Vec<&str> = arguments.iter().map(String::as_str).filter(|a| a.starts_with("--")).collect();
    let mut words = arguments.iter().map(String::as_str).filter(|a| !a.starts_with("--"));
    let command = words.next();
    let word = words.next();

    if command == Some("update") {
        return self_update().await;
    }

    let dirs = Dirs::resolve().map_err(text)?;
    let client = http::client();
    let pack = pack::load(&client, &dirs).await;
    let mut config = Config::load(&dirs);

    match command {
        Some("ping") => {
            let status = ping::ping(&pack.server.address).await.map_err(text)?;
            println!("{} ({})", pack.server.name, pack.server.address);
            println!("  jogadores: {}/{}", status.online, status.max);
            println!("  latência:  {} ms", status.latency_ms);
            println!("  versão:    {}", status.version);
            println!("  mensagem:  {}", status.motd.replace('\n', " | "));
            Ok(())
        },
        Some("instances") => {
            let list = settle(&dirs, &pack, &mut config)?;
            let selected = instances::selected(&list, config.selected_instance.as_deref()).map(|instance| instance.id.as_str());
            for line in instance_lines(&list, selected, &pack) {
                println!("{line}");
            }
            Ok(())
        },
        Some("mods") => {
            let (instance, _) = choose_instance(&client, &dirs, &pack, &mut config, word, false).await?;
            let lock = mods::resolve(&client, &pack, instance.extras(), &instance.minecraft, None).await.map_err(text)?;
            print_lock(&lock);
            Ok(())
        },
        Some("prepare") => {
            let (instance, options_from) = choose_instance(&client, &dirs, &pack, &mut config, word, true).await?;
            let prepared =
                backend::prepare(&client, &dirs, &pack, &config, &instance, options_from.as_deref(), false, &progress_printer())
                    .await
                    .map_err(text)?;
            println!("pronto: {} (Minecraft {}) em {}", prepared.instance.name, prepared.instance.minecraft, prepared.folder.display());
            println!("  java:        {}", prepared.files.java.display());
            println!("  bibliotecas: {}", prepared.files.classpath.len());
            print_lock(&prepared.lock);
            let listed = servers::list_servers(&prepared.folder.join("servers.dat"));
            println!("{}", servers_line(pack.covers(&prepared.instance.minecraft), listed));
            Ok(())
        },
        Some("launch") => {
            let session = if flags.contains(&"--fake-session") {
                fake_session()?
            } else {
                let accounts = Accounts::load(&dirs);
                let account = match &chosen {
                    Some(name) => accounts.by_name(name).ok_or_else(|| {
                        let names: Vec<&str> = accounts.accounts.iter().map(|account| account.name.as_str()).collect();
                        format!("nenhuma conta chamada {name}; contas: {}", names.join(", "))
                    })?,
                    None => accounts.selected().ok_or_else(|| text(AccountError::NotLoggedIn))?,
                };
                account::session(&client, account).await.map_err(text)?
            };
            let connect = !flags.contains(&"--no-connect");
            let (instance, options_from) = choose_instance(&client, &dirs, &pack, &mut config, word, true).await?;
            let mut launched = backend::prepare_and_launch(
                &client,
                &dirs,
                &pack,
                &config,
                &instance,
                options_from.as_deref(),
                &session,
                backend::launch_options(&pack, &config, &instance, connect),
                false,
                &progress_printer(),
            )
            .await
            .map_err(text)?;
            println!("jogo iniciado: {} (Minecraft {})", launched.instance.name, launched.instance.minecraft);

            let token: Arc<str> = session.secret().into();
            let stdout = launched.child.stdout.take().map(|out| tokio::spawn(echo(out, Arc::clone(&token))));
            let stderr = launched.child.stderr.take().map(|out| tokio::spawn(echo(out, token)));
            let status = launched.child.wait().await.map_err(text)?;
            for task in [stdout, stderr].into_iter().flatten() {
                let _ = task.await;
            }
            println!("jogo fechou: {status}");
            Ok(())
        },
        Some("help") | None => {
            print!("{HELP}");
            Ok(())
        },
        Some(other) => Err(format!("comando desconhecido: {other}\n\n{HELP}")),
    }
}

/// Leaves the data folder as the window leaves it when it opens (old
/// version folders adopted, an instance there for the network) and lists
/// the instances.
fn settle(dirs: &Dirs, pack: &Pack, config: &mut Config) -> Result<Vec<Instance>, String> {
    let selected = config.selected_instance.clone();
    instances::adopt(dirs, config, pack);
    instances::ensure_network(dirs, config, pack).map_err(text)?;
    if config.selected_instance != selected {
        config.save(dirs).map_err(text)?;
    }
    Ok(instances::list(dirs))
}

/// What a word after a command turned out to be.
#[derive(Debug, PartialEq, Eq)]
enum Resolved {
    Existing(Instance),
    /// A Minecraft version nobody has an instance of: one to be made.
    Create { name: String, minecraft: String },
    Unknown,
}

/// `word` is an instance (its folder, its name, or its Minecraft version)
/// or, failing that, one of the versions an instance can be made for.
fn resolve(list: &[Instance], offered: &[Offered], word: &str) -> Resolved {
    if let Some(found) = instances::find(list, word) {
        return Resolved::Existing(found.clone());
    }
    match offered.iter().any(|offered| offered.minecraft == word) {
        true => Resolved::Create { name: instances::free_name(&format!("Minecraft {word}"), list), minecraft: word.to_string() },
        false => Resolved::Unknown,
    }
}

/// The instance a command works on: the one `word` names, or the selected
/// one. A Minecraft version with no instance gets one made, when `create`;
/// otherwise it is only described, with nothing put on disk. The word never
/// changes which instance is the selected one. The second value is the
/// instance whose `options.txt` a new one starts with.
async fn choose_instance(
    client: &http::Client,
    dirs: &Dirs,
    pack: &Pack,
    config: &mut Config,
    word: Option<&str>,
    create: bool,
) -> Result<(Instance, Option<String>), String> {
    let list = settle(dirs, pack, config)?;
    let instance = match word {
        None => instances::selected(&list, config.selected_instance.as_deref()).cloned().ok_or("não há instância nenhuma")?,
        Some(word) => {
            // The versions are only asked for when no instance answers to the word.
            let offered = match instances::find(&list, word) {
                Some(_) => Vec::new(),
                None => versions::fetch(client, dirs, &Sources::official(), pack).await,
            };
            match resolve(&list, &offered, word) {
                Resolved::Existing(instance) => instance,
                Resolved::Create { name, minecraft } if create => {
                    let made = instances::create(dirs, &name, &minecraft).map_err(text)?;
                    println!("instância nova: {} (pasta {})", made.name, made.id);
                    made
                },
                Resolved::Create { name, minecraft } => Instance::new(String::new(), name, minecraft),
                Resolved::Unknown => {
                    let ids: Vec<&str> = list.iter().map(|instance| instance.id.as_str()).collect();
                    return Err(format!("não achei instância nem versão \"{word}\"; instâncias: {}", ids.join(", ")));
                },
            }
        },
    };
    let options_from = instances::played_last(&list, &instance.id).map(|played| played.id.clone());
    Ok((instance, options_from))
}

/// The line of `prepare` about the game's server list. Only an instance the
/// pack covers has one written by the launcher.
fn servers_line(covered: bool, listed: Option<Vec<(String, String)>>) -> String {
    let said = match (covered, listed) {
        (false, _) => "(o pack não vale nesta versão: a lista do jogo não é mexida)".to_string(),
        (true, Some(list)) => list.iter().map(|(name, address)| format!("{name} ({address})")).collect::<Vec<_>>().join(", "),
        (true, None) => "(lista ilegível)".to_string(),
    };
    format!("  servidores:  {said}")
}

/// One line per instance for the `instances` command: `*` on the selected
/// one, its folder, its name, its Minecraft version, and whether the pack
/// goes into it.
fn instance_lines(list: &[Instance], selected: Option<&str>, pack: &Pack) -> Vec<String> {
    let width = |of: fn(&Instance) -> &str| list.iter().map(|instance| of(instance).chars().count()).max().unwrap_or(0);
    let (ids, names, versions) = (width(|instance| &instance.id), width(|instance| &instance.name), width(|instance| &instance.minecraft));
    let line = |instance: &Instance| {
        let mark = if Some(instance.id.as_str()) == selected { '*' } else { ' ' };
        let network = if pack.covers(&instance.minecraft) { format!("({})", instances::NETWORK_NAME) } else { String::new() };
        format!("{mark} {:ids$}  {:names$}  {:versions$}  {network}", instance.id, instance.name, instance.minecraft).trim_end().to_string()
    };
    list.iter().map(line).collect()
}

/// The same update the window does when it opens, with the answer in words.
async fn self_update() -> Result<(), String> {
    let client = http::client();
    let Some(base) = update::source() else {
        return Err(format!("este build não se atualiza sozinho (defina {} para testar)", update::UPDATE_URL_ENV));
    };
    let exe = std::env::current_exe().map_err(text)?;
    update::cleanup(&exe);
    match update::run(&client, &base, update::CURRENT_VERSION, update::platform(), &exe).await.map_err(text)? {
        Outcome::UpToDate => println!("já está na versão mais nova (v{})", update::CURRENT_VERSION),
        Outcome::Installed { version } => println!("atualizado para v{version}; abra de novo"),
        Outcome::Manual { version, page } => println!("v{version} disponível em {page}"),
    }
    Ok(())
}

#[cfg(debug_assertions)]
fn fake_session() -> Result<launch::Session, String> {
    Ok(account::fake_session())
}

#[cfg(not(debug_assertions))]
fn fake_session() -> Result<launch::Session, String> {
    Err("--fake-session só existe em build de desenvolvimento".into())
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Takes `name` and the value after it out of `arguments`.
fn take_option(arguments: &mut Vec<String>, name: &str) -> Result<Option<String>, String> {
    let Some(index) = arguments.iter().position(|argument| argument == name) else {
        return Ok(None);
    };
    if index + 1 >= arguments.len() {
        return Err(format!("{name} precisa de um nome"));
    }
    let value = arguments.remove(index + 1);
    arguments.remove(index);
    Ok(Some(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn take_option_removes_the_pair() {
        let mut arguments = strings(&["launch", "--account", "Alt_01", "--no-connect"]);
        assert_eq!(take_option(&mut arguments, "--account"), Ok(Some("Alt_01".to_string())));
        assert_eq!(arguments, strings(&["launch", "--no-connect"]));

        let mut arguments = strings(&["launch"]);
        assert_eq!(take_option(&mut arguments, "--account"), Ok(None));
        assert_eq!(arguments, strings(&["launch"]));

        let mut arguments = strings(&["launch", "--account"]);
        assert_eq!(take_option(&mut arguments, "--account"), Err("--account precisa de um nome".to_string()));
    }

    fn new(id: &str, name: &str, minecraft: &str) -> Instance {
        Instance::new(id.into(), name.into(), minecraft.into())
    }

    #[test]
    fn a_word_is_an_instance_or_a_version_to_make_one_for() {
        let list = [new("rede-screen", "Rede Screen", "1.21.11"), new("minecraft-1-20-1", "Minecraft 1.20.1", "1.19.4")];
        let offered: Vec<Offered> = ["1.21.11", "1.20.1", "1.19.4"].iter().map(|version| Offered { minecraft: version.to_string(), in_pack: false }).collect();

        assert_eq!(resolve(&list, &offered, "rede screen"), Resolved::Existing(list[0].clone()));
        assert_eq!(resolve(&list, &offered, "1.21.11"), Resolved::Existing(list[0].clone()), "the instance of that version");
        // No instance of 1.20.1: one is made, under a name nobody has.
        let made = Resolved::Create { name: "Minecraft 1.20.1 2".into(), minecraft: "1.20.1".into() };
        assert_eq!(resolve(&list, &offered, "1.20.1"), made);
        assert_eq!(resolve(&list[..1], &offered, "1.20.1"), Resolved::Create { name: "Minecraft 1.20.1".into(), minecraft: "1.20.1".into() });
        assert_eq!(resolve(&list, &offered, "1.8.9"), Resolved::Unknown, "a version the launcher does not offer");
        assert_eq!(resolve(&list, &offered, "nada"), Resolved::Unknown);
        assert_eq!(resolve(&list, &[], "1.20.1"), Resolved::Unknown);
    }

    #[test]
    fn the_list_marks_the_selected_and_the_networks_instances() {
        let list = [new("rede-screen", "Rede Screen", "1.21.11"), new("criativo", "Criativo", "1.20.1")];
        let pack = Pack::embedded();
        assert_eq!(
            instance_lines(&list, Some("criativo"), &pack),
            ["  rede-screen  Rede Screen  1.21.11  (Rede Screen)", "* criativo     Criativo     1.20.1"]
        );
        assert!(instance_lines(&[], None, &pack).is_empty());
    }

    #[test]
    fn the_servers_line_tells_an_untouched_list_from_a_broken_one() {
        let list = vec![("Rede Screen".to_string(), "redescreen.com".to_string()), ("Outro".to_string(), "exemplo.com".to_string())];
        assert_eq!(servers_line(true, Some(list.clone())), "  servidores:  Rede Screen (redescreen.com), Outro (exemplo.com)");
        assert_eq!(servers_line(true, None), "  servidores:  (lista ilegível)");
        // Outside the pack the launcher writes no list: there being none is not a fault.
        assert_eq!(servers_line(false, None), "  servidores:  (o pack não vale nesta versão: a lista do jogo não é mexida)");
        assert_eq!(servers_line(false, Some(list)), "  servidores:  (o pack não vale nesta versão: a lista do jogo não é mexida)");
    }
}

fn print_lock(lock: &mods::Lock) {
    println!("mods, texturas e shaders para o Minecraft {}:", lock.mc_version);
    for entry in &lock.entries {
        let owner = if entry.from_pack { "pack" } else { "extra" };
        let folder = entry.kind.folder();
        println!("  [{owner}] {} {} -> {folder}/{} (sha1 {})", entry.title, entry.version_number, entry.filename, entry.sha1);
    }
    for skipped in &lock.skipped {
        println!("  [fora] {skipped}: sem versão para este Minecraft");
    }
    for entry in &lock.conflicts {
        println!("  [seu]  {}: {}/{} já existe e não é do launcher, ficou como está", entry.title, entry.kind.folder(), entry.filename);
    }
}

/// Prints progress at most once per ten percent of each step.
fn progress_printer() -> Progress {
    let last = std::sync::Mutex::new((String::new(), u64::MAX));
    Arc::new(move |update: ProgressUpdate| {
        let tenth = if update.total == 0 { 0 } else { update.done * 10 / update.total };
        let mut last = last.lock().unwrap();
        if last.0 != update.label || last.1 != tenth {
            *last = (update.label.to_string(), tenth);
            if update.total == 0 {
                println!("{}...", update.label);
            } else {
                println!("{}: {}/{}", update.label, update.done, update.total);
            }
        }
    })
}

async fn echo(output: impl AsyncRead + Unpin, token: Arc<str>) {
    let mut reader = BufReader::new(output);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => return,
            Ok(_) => println!("{}", launch::redact(String::from_utf8_lossy(&line).trim_end(), &token)),
        }
    }
}
