//! Windows autostart: the per-user Run registry key.

use super::{RUN_VALUE, run_command};
use std::io;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Start the helper fully in the background: no console, not tied to the installer.
const SPAWN_FLAGS: u32 = DETACHED_PROCESS | CREATE_NO_WINDOW;

pub fn install(exe: &Path) -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    key.set_value(RUN_VALUE, &run_command(exe))?;
    Command::new(exe)
        .arg("run")
        .creation_flags(SPAWN_FLAGS)
        .spawn()
        .map(|_| ())
}

pub fn uninstall() -> io::Result<()> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)?;
    match key.delete_value(RUN_VALUE) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn is_installed() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .and_then(|k| k.get_value::<String, _>(RUN_VALUE))
        .is_ok()
}
