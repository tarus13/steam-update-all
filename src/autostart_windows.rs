//! Windows: the per-user Run registry key (start at login) and the per-user
//! "Installed apps" entry.

use super::{APP_KEY, AppValue, RUN_VALUE, apps_entry, run_command};
use std::io;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const UNINSTALL_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
/// Start the helper fully in the background, not tied to the installer and without a
/// console: DETACHED_PROCESS (0x0000_0008) | CREATE_NO_WINDOW (0x0800_0000).
const SPAWN_FLAGS: u32 = 0x0800_0008;

pub fn install(exe: &Path) -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    key.set_value(RUN_VALUE, &run_command(exe))?;
    register_app(exe)?;
    // The background helper gets no input/output of its own: it must not hold on to the
    // installer's console or redirected output after the installer exits.
    Command::new(exe)
        .arg("run")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(SPAWN_FLAGS)
        .spawn()
        .map(|_| ())
}

/// Adds the "Installed apps" entry for `exe`.
fn register_app(exe: &Path) -> io::Result<()> {
    let size = std::fs::metadata(exe).map(|m| m.len()).unwrap_or(0);
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(app_key())?;
    for (name, value) in apps_entry(exe, size) {
        match value {
            AppValue::Text(text) => key.set_value(name, &text)?,
            AppValue::Number(number) => key.set_value(name, &number)?,
        }
    }
    Ok(())
}

fn app_key() -> String {
    format!("{UNINSTALL_KEY}\\{APP_KEY}")
}

pub fn uninstall() -> io::Result<()> {
    if is_installed() {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)?
            .delete_value(RUN_VALUE)?;
    }
    if is_listed() {
        RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(app_key())?;
    }
    Ok(())
}

/// Whether the "Installed apps" entry exists.
pub fn is_listed() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(app_key(), KEY_READ)
        .is_ok()
}

pub fn move_running_exe_away(exe: &Path) -> io::Result<()> {
    let target = std::env::temp_dir().join(format!(
        "steam-update-all-removed-{}.exe",
        std::process::id()
    ));
    std::fs::rename(exe, target)
}

pub fn is_installed() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .and_then(|k| k.get_value::<String, _>(RUN_VALUE))
        .is_ok()
}
