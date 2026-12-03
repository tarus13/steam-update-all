//! What `install` did, so `uninstall` can undo exactly that and nothing more.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const STATE_FILE: &str = "state.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub steam_root: PathBuf,
    /// True only if we created Steam's debug-flag file (so uninstall may remove it).
    pub created_flag: bool,
    pub installed_exe: PathBuf,
}

pub fn state_path(config_dir: &Path) -> PathBuf {
    config_dir.join(STATE_FILE)
}

pub fn load(config_dir: &Path) -> io::Result<Option<State>> {
    match fs::read_to_string(state_path(config_dir)) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn save(config_dir: &Path, state: &State) -> io::Result<()> {
    fs::create_dir_all(config_dir)?;
    let text = serde_json::to_string_pretty(state).map_err(io::Error::other)?;
    fs::write(state_path(config_dir), text)
}

pub fn delete(config_dir: &Path) -> io::Result<()> {
    match fs::remove_file(state_path(config_dir)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}
