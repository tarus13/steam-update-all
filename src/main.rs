// No console window on Windows: the helper runs in the background and talks through dialogs.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use steam_update_all::autostart::SystemRunner;
use steam_update_all::cli::{self, Command, Context};
use steam_update_all::devtools::Local;
use steam_update_all::injector::{self, Injector};
use steam_update_all::paths::{self, CURRENT_OS, Env};
use steam_update_all::payload;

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
        Command::Interactive => match ui::choose_interactive(is_installed()) {
            Some(c) => execute(c),
            None => ui::show(cli::HELP),
        },
    }
}

fn is_installed() -> bool {
    paths::config_dir(CURRENT_OS, &Env::from_system())
        .is_some_and(|d| d.join(steam_update_all::state::STATE_FILE).exists())
}

fn execute(command: Command) -> ExitCode {
    let devtools = Local::default();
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
    let devtools = Local::default();
    let mut injector = Injector::new(payload::expression(), injector::RECHECK);
    injector::run(
        &devtools,
        &mut injector,
        std::thread::sleep,
        || true,
        |line| println!("{line}"),
    );
    ExitCode::SUCCESS
}

#[cfg(not(windows))]
mod ui {
    use std::process::ExitCode;
    use steam_update_all::cli::Command;

    pub fn show(text: &str) -> ExitCode {
        println!("{text}");
        ExitCode::SUCCESS
    }

    pub fn fail(text: &str) -> ExitCode {
        eprintln!("{text}");
        ExitCode::FAILURE
    }

    /// On Linux, running with no arguments just shows the help.
    pub fn choose_interactive(_installed: bool) -> Option<Command> {
        None
    }
}

#[cfg(windows)]
mod ui {
    use std::process::ExitCode;
    use steam_update_all::cli::Command;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MessageBoxW,
    };

    const TITLE: &str = "Steam Update All";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn message_box(text: &str, flags: u32) -> i32 {
        let (text, title) = (wide(text), wide(TITLE));
        // SAFETY: both strings are valid, NUL-terminated UTF-16 that outlive the call.
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), flags) }
    }

    pub fn show(text: &str) -> ExitCode {
        message_box(text, MB_OK | MB_ICONINFORMATION);
        ExitCode::SUCCESS
    }

    pub fn fail(text: &str) -> ExitCode {
        message_box(text, MB_OK | MB_ICONERROR);
        ExitCode::FAILURE
    }

    /// Double-clicked: offer to install, or to uninstall if already installed.
    pub fn choose_interactive(installed: bool) -> Option<Command> {
        let (question, command) = if installed {
            ("Steam Update All is installed.\n\nUninstall it?", Command::Uninstall)
        } else {
            (
                "Add an \"Update All\" button to Steam's Downloads page?\n\n\
                 It runs in the background for your Windows user only.",
                Command::Install,
            )
        };
        (message_box(question, MB_YESNO | MB_ICONQUESTION) == IDYES).then_some(command)
    }
}
