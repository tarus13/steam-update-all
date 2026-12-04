// No console window on Windows: the helper runs in the background and talks through dialogs.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use steam_update_all::autostart::SystemRunner;
use steam_update_all::cli::{self, Choice, Command, Context};
use steam_update_all::devtools::Local;
use steam_update_all::injector::{self, Injector};
use steam_update_all::paths::{self, CURRENT_OS, Env};
use steam_update_all::payload;
use steam_update_all::targets::Kind;
use steam_update_all::upkeep::{self, Upkeep};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match cli::parse(&args) {
        Ok(c) => c,
        Err(e) => return ui::fail(&format!("{}\n\n{}", e.0, cli::HELP)),
    };
    match command {
        Command::Run => run_service(),
        Command::Help => ui::show(cli::HELP),
        Command::Version => ui::show(env!("CARGO_PKG_VERSION")),
        Command::Install | Command::Uninstall | Command::Status => execute(command),
        Command::Interactive => {
            ui::allow_dialogs();
            match ui::choose_interactive() {
                Choice::Run(c) => execute(c),
                Choice::Declined => ExitCode::SUCCESS,
                Choice::NotInteractive => ui::show(cli::HELP),
            }
        }
    }
}

/// Steam's debug port. `STEAM_UPDATE_ALL_PORT` overrides it (used by the tests, so they
/// never reach a real Steam). Either way only 127.0.0.1 is contacted.
fn devtools() -> Local {
    let port = std::env::var("STEAM_UPDATE_ALL_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(steam_update_all::devtools::DEFAULT_PORT);
    Local {
        port,
        ..Local::default()
    }
}

fn execute(command: Command) -> ExitCode {
    let devtools = devtools();
    let mut runner = SystemRunner;
    let is_steam = |p: &Path| paths::looks_like_steam(p);
    let mut ctx = Context {
        os: CURRENT_OS,
        env: Env::from_system(),
        devtools: &devtools,
        runner: &mut runner,
        current_exe: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("steam-update-all")),
        is_steam: &is_steam,
    };
    let result = match command {
        Command::Install => cli::install(&mut ctx),
        Command::Uninstall => cli::uninstall(&mut ctx),
        _ => cli::status(&mut ctx),
    };
    match result {
        Ok(lines) => ui::show(&lines.join("\n")),
        Err(e) => ui::fail(&e.0),
    }
}

fn run_service() -> ExitCode {
    let devtools = devtools();
    let mut injector = Injector::new(
        vec![
            (Kind::MainWindow, payload::expression()),
            (Kind::Background, payload::native_expression()),
        ],
        injector::RECHECK,
    );
    let mut upkeep = Upkeep::new(
        paths::config_dir(CURRENT_OS, &Env::from_system()),
        upkeep::EVERY,
    );
    // Runs until a package or Homebrew upgrade replaces this program, then exits so the
    // service manager starts the new version.
    injector::run(
        &devtools,
        &mut injector,
        |now| upkeep.tick(now),
        std::thread::sleep,
        || !upkeep::program_was_replaced(),
        |line| println!("{line}"),
    );
    println!("the program was updated; restarting into the new version");
    ExitCode::from(upkeep::RESTART_EXIT)
}

// The dialogs (Windows) / terminal output (elsewhere) live in their own files.
#[cfg_attr(windows, path = "ui_windows.rs")]
#[cfg_attr(not(windows), path = "ui_unix.rs")]
mod ui;
