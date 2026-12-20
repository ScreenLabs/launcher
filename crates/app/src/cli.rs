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
};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

const HELP: &str = "\
Uso: screen-launcher [comando]

Sem comando abre a janela.

  ping                         mostra o status do servidor do pack
  update                       procura um launcher mais novo e instala
  mods [versão]                mostra quais mods o pack instala
  prepare [versão]             baixa jogo, Java e mods, sem abrir
  launch [versão] [opções]     baixa o que falta e abre o jogo
      --no-connect             abre no menu, sem entrar no servidor
      --fake-session           (só build de desenvolvimento) sem conta:
                               o jogo abre mas não entra em servidor
      --account <nome>     abre com essa conta guardada (padrão: a selecionada)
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
        Some("mods") => {
            let (instance, _) = choose_instance(&dirs, &pack, &mut config, word)?;
            let lock = mods::resolve(&client, &pack, instance.extras(), &instance.minecraft, None).await.map_err(text)?;
            print_lock(&lock);
            Ok(())
        },
        Some("prepare") => {
            let (instance, options_from) = choose_instance(&dirs, &pack, &mut config, word)?;
            let prepared =
                backend::prepare(&client, &dirs, &pack, &config, &instance, options_from.as_deref(), false, &progress_printer())
                    .await
                    .map_err(text)?;
            println!("pronto: {} (Minecraft {}) em {}", prepared.instance.name, prepared.instance.minecraft, prepared.folder.display());
            println!("  java:        {}", prepared.files.java.display());
            println!("  bibliotecas: {}", prepared.files.classpath.len());
            print_lock(&prepared.lock);
            match servers::list_servers(&prepared.folder.join("servers.dat")) {
                Some(list) => println!("  servidores:  {}", list.iter().map(|(n, ip)| format!("{n} ({ip})")).collect::<Vec<_>>().join(", ")),
                None => println!("  servidores:  (lista ilegível)"),
            }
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
            let (instance, options_from) = choose_instance(&dirs, &pack, &mut config, word)?;
            let mut launched = backend::prepare_and_launch(
                &client,
                &dirs,
                &pack,
                &config,
                &instance,
                options_from.as_deref(),
                &session,
                connect,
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

/// The instance a command works on: the one called `word` (its folder or
/// its name), or the selected one. The data folder is first left as the
/// window leaves it when it opens: old version folders adopted, and an
/// instance there for the network. The second value is the instance whose
/// `options.txt` a new one starts with.
fn choose_instance(dirs: &Dirs, pack: &Pack, config: &mut Config, word: Option<&str>) -> Result<(Instance, Option<String>), String> {
    let selected = config.selected_instance.clone();
    instances::adopt(dirs, config, pack);
    instances::ensure_network(dirs, config, pack).map_err(text)?;
    if config.selected_instance != selected {
        config.save(dirs).map_err(text)?;
    }
    let list = instances::list(dirs);
    let instance = match word {
        Some(word) => list.iter().find(|instance| instance.id == word || instance.name.to_lowercase() == word.to_lowercase()).ok_or_else(|| {
            let ids: Vec<&str> = list.iter().map(|instance| instance.id.as_str()).collect();
            format!("não achei a instância \"{word}\"; instâncias: {}", ids.join(", "))
        })?,
        None => instances::selected(&list, config.selected_instance.as_deref()).ok_or("não há instância nenhuma")?,
    };
    let options_from = instances::played_last(&list, &instance.id).map(|played| played.id.clone());
    Ok((instance.clone(), options_from))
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
