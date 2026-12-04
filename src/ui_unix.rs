//! Output on Linux and other non-Windows systems: plain text in a terminal, desktop dialogs
//! when started from the app menu.

use std::io::IsTerminal;
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use steam_update_all::cli::{self, Choice, Command as Cmd};
use steam_update_all::dialogs::{self, Tool};
use steam_update_all::paths::{self, CURRENT_OS, Env};

/// Dialogs are only for a start with no arguments (the app menu entry); explicit commands
/// always print, so scripts never get pop-ups.
static DIALOGS_ALLOWED: AtomicBool = AtomicBool::new(false);

pub fn allow_dialogs() {
    DIALOGS_ALLOWED.store(true, Ordering::Relaxed);
}

/// A dialog tool when started from the app menu (no arguments, no terminal), else None.
/// `STEAM_UPDATE_ALL_NO_DIALOGS` turns dialogs off (scripts, tests).
fn gui() -> Option<Tool> {
    if !DIALOGS_ALLOWED.load(Ordering::Relaxed)
        || std::env::var_os("STEAM_UPDATE_ALL_NO_DIALOGS").is_some()
        || std::io::stdin().is_terminal()
        || std::io::stdout().is_terminal()
    {
        return None;
    }
    let path = std::env::var_os("PATH");
    dialogs::pick(|p| dialogs::on_path(p, path.as_deref()))
}

/// Runs a dialog; true if it exited successfully (OK / Yes).
fn dialog(tool: Tool, args: &[String]) -> bool {
    Command::new(tool.program())
        .args(args)
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn show(text: &str) -> ExitCode {
    match gui() {
        Some(tool) => {
            dialog(tool, &dialogs::message_args(tool, text, false));
        }
        None => println!("{text}"),
    }
    ExitCode::SUCCESS
}

pub fn fail(text: &str) -> ExitCode {
    match gui() {
        Some(tool) => {
            dialog(tool, &dialogs::message_args(tool, text, true));
        }
        None => eprintln!("{text}"),
    }
    ExitCode::FAILURE
}

fn is_installed() -> bool {
    paths::config_dir(CURRENT_OS, &Env::from_system())
        .is_some_and(|d| d.join(steam_update_all::state::STATE_FILE).exists())
}

/// From the app menu: offer to install, or to uninstall if already installed.
/// In a terminal: just show the usage help.
pub fn choose_interactive() -> Choice {
    let Some(tool) = gui() else {
        return Choice::NotInteractive;
    };
    let (question, command) = if is_installed() {
        (cli::ASK_UNINSTALL, Cmd::Uninstall)
    } else {
        (cli::ASK_INSTALL, Cmd::Install)
    };
    if dialog(tool, &dialogs::question_args(tool, question)) {
        Choice::Run(command)
    } else {
        Choice::Declined
    }
}
