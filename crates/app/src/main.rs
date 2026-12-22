//! Launcher da Rede Screen.
//!
//! Sem argumentos abre a janela. Com um comando (`ping`, `mods`, `prepare`,
//! `launch`) faz o mesmo trabalho pelo terminal, o que serve para testar o
//! núcleo sem interface.

// A window application: opened by a click, no console comes behind it on
// Windows, whose closing would close the launcher too.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod cli;
mod instance;
mod theme;
mod ui;

fn main() -> std::process::ExitCode {
    #[cfg(all(windows, debug_assertions))]
    use_the_terminal();
    log::set_logger(&StderrLogger).ok();
    log::set_max_level(log::LevelFilter::Info);
    instance::hold();

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.is_empty() { window() } else { cli::run(&arguments) }
}

/// Writes to the terminal a development build was started from, if any: a
/// window application starts without one.
#[cfg(all(windows, debug_assertions))]
fn use_the_terminal() {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: takes no pointer. It fails when there is no terminal, and then
    // there is nowhere to write.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

fn window() -> std::process::ExitCode {
    // Asked once, before any update renames the file under this name.
    let exe = std::env::current_exe().ok();
    if let Some(exe) = &exe {
        launcher::update::cleanup(exe);
    }

    let opened = launcher::dirs::Dirs::resolve()
        .map_err(|error| error.to_string())
        .and_then(|dirs| {
            // No network before the window is up: the published pack comes
            // in afterwards and replaces this one.
            let pack = launcher::pack::local(&dirs);
            ui::run(dirs, pack, exe)
        });
    match opened {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("erro: {message}");
            std::process::ExitCode::FAILURE
        },
    }
}

/// Warnings and errors of the launcher itself, on stderr.
struct StderrLogger;

impl log::Log for StderrLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info && metadata.target().starts_with("launcher")
            || metadata.level() <= log::Level::Warn
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("[{}] {}", record.level(), record.args());
        }
    }

    fn flush(&self) {}
}
