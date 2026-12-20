//! Launcher da Rede Screen.
//!
//! Sem argumentos abre a janela. Com um comando (`ping`, `mods`, `prepare`,
//! `launch`) faz o mesmo trabalho pelo terminal, o que serve para testar o
//! núcleo sem interface.

// A release build is a window application: no console behind it on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod cli;
mod instance;
mod logbuf;
mod theme;
mod ui;

fn main() -> std::process::ExitCode {
    log::set_logger(&StderrLogger).ok();
    log::set_max_level(log::LevelFilter::Info);
    instance::hold();

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.is_empty() { window() } else { cli::run(&arguments) }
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

/// Warnings and errors of the launcher itself: on stderr, and kept for the
/// window's Logs screen.
struct StderrLogger;

impl log::Log for StderrLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info && metadata.target().starts_with("launcher")
            || metadata.level() <= log::Level::Warn
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("[{}] {}", record.level(), record.args());
            logbuf::LAUNCHER_LOG.push(format!("[launcher/{}] {}", record.level(), record.args()));
        }
    }

    fn flush(&self) {}
}
