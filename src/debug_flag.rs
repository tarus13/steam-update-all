//! Steam's debug-flag file. When it exists, Steam opens its local-only debug port at startup.
//! (Decky Loader uses the same file.)

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const FLAG_FILE: &str = ".cef-enable-remote-debugging";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagChange {
    Created,
    AlreadyPresent,
}

pub fn flag_path(steam_root: &Path) -> PathBuf {
    steam_root.join(FLAG_FILE)
}

pub fn is_present(steam_root: &Path) -> bool {
    flag_path(steam_root).exists()
}

/// Creates the flag file if it's missing.
pub fn ensure(steam_root: &Path) -> io::Result<FlagChange> {
    let path = flag_path(steam_root);
    if path.exists() {
        return Ok(FlagChange::AlreadyPresent);
    }
    fs::write(&path, b"")?;
    Ok(FlagChange::Created)
}

/// Deletes the flag file. Returns whether it existed.
pub fn remove(steam_root: &Path) -> io::Result<bool> {
    match fs::remove_file(flag_path(steam_root)) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}
