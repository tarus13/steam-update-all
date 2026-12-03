//! Dialog boxes on Windows (the program has no console window there).

use std::process::ExitCode;
use steam_update_all::cli::{Choice, Command};
use steam_update_all::paths::{self, CURRENT_OS, Env};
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

/// `STEAM_UPDATE_ALL_NO_DIALOGS` set: print instead of showing dialogs
/// (for scripted installs and the tests).
fn dialogs() -> bool {
    std::env::var_os("STEAM_UPDATE_ALL_NO_DIALOGS").is_none()
}

pub fn show(text: &str) -> ExitCode {
    if dialogs() {
        message_box(text, MB_OK | MB_ICONINFORMATION);
    } else {
        println!("{text}");
    }
    ExitCode::SUCCESS
}

pub fn fail(text: &str) -> ExitCode {
    if dialogs() {
        message_box(text, MB_OK | MB_ICONERROR);
    } else {
        eprintln!("{text}");
    }
    ExitCode::FAILURE
}

fn is_installed() -> bool {
    paths::config_dir(CURRENT_OS, &Env::from_system())
        .is_some_and(|d| d.join(steam_update_all::state::STATE_FILE).exists())
}

/// Double-clicked: offer to install, or to uninstall if already installed.
pub fn choose_interactive() -> Choice {
    if !dialogs() {
        return Choice::NotInteractive;
    }
    let installed = is_installed();
    let (question, command) = if installed {
        (
            "Steam Update All is installed.\n\nUninstall it?",
            Command::Uninstall,
        )
    } else {
        (
            "Add an \"Update All\" button to Steam's Downloads page?\n\n\
             It runs in the background for your Windows user only.",
            Command::Install,
        )
    };
    if message_box(question, MB_YESNO | MB_ICONQUESTION) == IDYES {
        Choice::Run(command)
    } else {
        Choice::Declined
    }
}
