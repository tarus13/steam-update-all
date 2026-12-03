//! Windows autostart: the per-user Run registry key.

use super::{RUN_VALUE, run_command};
use std::io;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Start the helper fully in the background, not tied to the installer and without a
/// console: DETACHED_PROCESS (0x0000_0008) | CREATE_NO_WINDOW (0x0800_0000).
const SPAWN_FLAGS: u32 = 0x0800_0008;

pub fn install(exe: &Path) -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    key.set_value(RUN_VALUE, &run_command(exe))?;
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

pub fn uninstall() -> io::Result<()> {
    if !is_installed() {
        return Ok(());
    }
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)?
        .delete_value(RUN_VALUE)
}

pub fn is_installed() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .and_then(|k| k.get_value::<String, _>(RUN_VALUE))
        .is_ok()
}
