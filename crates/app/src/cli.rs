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
    launch,
    loader::Loader,
    mods,
    ping,
    update::{self, Outcome},
    versions::{self, Offered, Sources},
};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

const HELP: &str = "\
Uso: screen-launcher [comando]

Sem comando abre a janela.

  ping <endereço>              mostra o status de um servidor
  update                       procura um launcher mais novo e instala
  instances                    lista as instâncias (* marca a selecionada)
  mods [instância]             mostra quais mods a instância recebe
  prepare [instância]          baixa jogo, Java e mods, sem abrir
  launch [instância] [opções]  baixa o que falta e abre o jogo
      --account <nome>     abre com essa conta guardada (padrão: a selecionada)

A instância vale pelo nome da pasta ou pelo nome dela; sem ela, a selecionada.
Uma versão do Minecraft no lugar (1.20.1, por exemplo) usa a instância dessa
versão; prepare e launch criam uma quando ainda não há.
";

const NO_VERSIONS: &str = "Não consegui a lista de versões do Minecraft. Confira a internet.";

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
    let mut words = arguments.iter().map(String::as_str).filter(|a| !a.starts_with("--"));
    let command = words.next();
    let word = words.next();

    match command {
        Some("update") => return self_update().await,
        Some("ping") => return ping_server(word).await,
        _ => {},
    }

    let dirs = Dirs::resolve().map_err(text)?;
    let client = http::client();
    let mut config = Config::load(&dirs);

    match command {
        Some("instances") => {
            let list = settle(&dirs, &mut config)?;
            let selected = instances::selected(&list, config.selected_instance.as_deref()).map(|instance| instance.id.as_str());
            for line in instance_lines(&list, selected) {
                println!("{line}");
            }
            Ok(())
        },
        Some("mods") => {
            let (instance, _) = choose_instance(&client, &dirs, &mut config, word, false).await?;
            let lock = mods::resolve(&client, instance.extras(), &instance.minecraft, None).await.map_err(text)?;
            print_lock(&lock);
            Ok(())
        },
        Some("prepare") => {
            let (instance, options_from) = choose_instance(&client, &dirs, &mut config, word, true).await?;
            let prepared =
                backend::prepare(&client, &dirs, &config, &instance, options_from.as_deref(), false, &progress_printer())
                    .await
                    .map_err(text)?;
            println!("pronto: {} (Minecraft {}) em {}", prepared.instance.name, prepared.instance.minecraft, prepared.folder.display());
            println!("  java:        {}", prepared.files.java.display());
            println!("  bibliotecas: {}", prepared.files.classpath.len());
            print_lock(&prepared.lock);
            Ok(())
        },
        Some("launch") => {
            let accounts = Accounts::load(&dirs);
            let account = match &chosen {
                Some(name) => accounts.by_name(name).ok_or_else(|| {
                    let names: Vec<&str> = accounts.accounts.iter().map(|account| account.name.as_str()).collect();
                    format!("nenhuma conta chamada {name}; contas: {}", names.join(", "))
                })?,
                None => accounts.selected().ok_or_else(|| text(AccountError::NotLoggedIn))?,
            };
            let session = account::session(&client, account).await.map_err(text)?;
            let (instance, options_from) = choose_instance(&client, &dirs, &mut config, word, true).await?;
            let mut launched = backend::prepare_and_launch(
                &client,
                &dirs,
                &config,
                &instance,
                options_from.as_deref(),
                &session,
                backend::launch_options(&config, &instance),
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

/// Asks a server how it is.
async fn ping_server(address: Option<&str>) -> Result<(), String> {
    let address = address.ok_or("Diga o endereço: ping <endereço>")?;
    let status = ping::ping(address).await.map_err(text)?;
    println!("{address}");
    println!("  jogadores: {}/{}", status.online, status.max);
    println!("  latência:  {} ms", status.latency_ms);
    println!("  versão:    {}", status.version);
    println!("  mensagem:  {}", status.motd.replace('\n', " | "));
    Ok(())
}

/// Leaves the data folder as the window leaves it when it opens (old
/// version folders adopted, the pack of older launchers handed over) and
/// lists the instances.
fn settle(dirs: &Dirs, config: &mut Config) -> Result<Vec<Instance>, String> {
    let selected = config.selected_instance.clone();
    instances::adopt(dirs, config);
    instances::leave_pack(dirs);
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

/// The newest release of `offered`.
fn newest(offered: &[Offered]) -> Option<&str> {
    offered.iter().find(|offered| !offered.snapshot).map(|offered| offered.minecraft.as_str())
}

/// The instance a command works on: the one `word` names, or the selected
/// one. With no instance at all, one of the newest Minecraft. A Minecraft version with no instance gets one made, when `create`;
/// otherwise it is only described, with nothing put on disk. The word never
/// changes which instance is the selected one. The second value is the
/// instance whose `options.txt` a new one starts with.
async fn choose_instance(
    client: &http::Client,
    dirs: &Dirs,
    config: &mut Config,
    word: Option<&str>,
    create: bool,
) -> Result<(Instance, Option<String>), String> {
    let list = settle(dirs, config)?;
    let selected = instances::selected(&list, config.selected_instance.as_deref());
    let found = word.map_or(selected, |word| instances::find(&list, word));
    // The versions are only asked for when no instance answers.
    let resolved = match (found, word) {
        (Some(instance), _) => Resolved::Existing(instance.clone()),
        (None, word) => {
            let offered = versions::fetch(client, dirs, &Sources::official()).await;
            let word = match word {
                Some(word) => word,
                None => newest(&offered).ok_or(NO_VERSIONS)?,
            };
            resolve(&list, &offered, word)
        },
    };
    let instance = match resolved {
        Resolved::Existing(instance) => instance,
        Resolved::Create { name, minecraft } if create => {
            let made = instances::create(dirs, &name, &minecraft, Loader::default()).map_err(text)?;
            println!("instância nova: {} (pasta {})", made.name, made.id);
            made
        },
        Resolved::Create { name, minecraft } => Instance::new(String::new(), name, minecraft),
        Resolved::Unknown => {
            let ids: Vec<&str> = list.iter().map(|instance| instance.id.as_str()).collect();
            let word = word.unwrap_or_default();
            return Err(format!("não achei instância nem versão \"{word}\"; instâncias: {}", ids.join(", ")));
        },
    };
    let options_from = instances::played_last(&list, &instance.id).map(|played| played.id.clone());
    Ok((instance, options_from))
}

/// One line per instance for the `instances` command: `*` on the selected
/// one, its folder, its name and its Minecraft version.
fn instance_lines(list: &[Instance], selected: Option<&str>) -> Vec<String> {
    let width = |of: fn(&Instance) -> &str| list.iter().map(|instance| of(instance).chars().count()).max().unwrap_or(0);
    let (ids, names, versions) = (width(|instance| &instance.id), width(|instance| &instance.name), width(|instance| &instance.minecraft));
    let line = |instance: &Instance| {
        let mark = if Some(instance.id.as_str()) == selected { '*' } else { ' ' };
        format!("{mark} {:ids$}  {:names$}  {:versions$}", instance.id, instance.name, instance.minecraft).trim_end().to_string()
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
        let mut arguments = strings(&["launch", "--account", "Alt_01", "--fake-session"]);
        assert_eq!(take_option(&mut arguments, "--account"), Ok(Some("Alt_01".to_string())));
        assert_eq!(arguments, strings(&["launch", "--fake-session"]));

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
        let list = [new("sobrevivencia", "Sobrevivência", "1.21.11"), new("minecraft-1-20-1", "Minecraft 1.20.1", "1.19.4")];
        let offered: Vec<Offered> = ["1.21.11", "1.20.1", "1.19.4"].iter().map(|version| Offered { minecraft: version.to_string(), snapshot: false }).collect();

        assert_eq!(resolve(&list, &offered, "sobrevivência"), Resolved::Existing(list[0].clone()));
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
    fn the_list_marks_the_selected_instance() {
        let list = [new("sobrevivencia", "Sobrevivência", "1.21.11"), new("criativo", "Criativo", "1.20.1")];
        assert_eq!(
            instance_lines(&list, Some("criativo")),
            ["  sobrevivencia  Sobrevivência  1.21.11", "* criativo       Criativo       1.20.1"]
        );
        assert!(instance_lines(&[], None).is_empty());
    }

    #[test]
    fn without_an_instance_the_newest_release_is_used() {
        let offer = |minecraft: &str, snapshot| Offered { minecraft: minecraft.into(), snapshot };
        assert_eq!(newest(&[offer("26.5-snapshot-1", true), offer("26.4.1", false), offer("26.4", false)]), Some("26.4.1"));
        assert_eq!(newest(&[offer("26.5-snapshot-1", true)]), None);
        assert_eq!(newest(&[]), None);
    }

    #[test]
    fn ping_without_an_address_asks_for_one() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        assert_eq!(runtime.block_on(dispatch(&strings(&["ping"]))), Err("Diga o endereço: ping <endereço>".to_string()));
    }
}

fn print_lock(lock: &mods::Lock) {
    println!("mods, texturas e shaders para o Minecraft {}:", lock.mc_version);
    for entry in &lock.entries {
        let folder = entry.kind.folder();
        println!("  {} {} -> {folder}/{} (sha1 {})", entry.title, entry.version_number, entry.filename, entry.sha1);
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
