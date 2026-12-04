//! Keeps in place what `install` set up, while the background helper runs.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::{debug_flag, paths, state};

/// How often the helper checks.
pub const EVERY: Duration = Duration::from_secs(60);

/// Puts Steam's debug-flag file back if it went missing (a Steam update could remove it).
/// Does nothing unless Steam Update All is installed and the Steam folder still exists.
/// Returns a message when it restored the file.
pub fn restore_flag(config_dir: &Path) -> io::Result<Option<String>> {
    let Some(mut saved) = state::load(config_dir)? else {
        return Ok(None);
    };
    if debug_flag::is_present(&saved.steam_root) || !paths::looks_like_steam(&saved.steam_root) {
        return Ok(None);
    }
    debug_flag::ensure(&saved.steam_root)?;
    if !saved.created_flag {
        // It's ours now, so uninstall should remove it.
        saved.created_flag = true;
        state::save(config_dir, &saved)?;
    }
    Ok(Some(format!(
        "Steam's debug flag was missing; put it back in {}. It takes effect the next time Steam starts.",
        saved.steam_root.display()
    )))
}

/// Runs [`restore_flag`] at most once every `every`.
pub struct Upkeep {
    config_dir: Option<PathBuf>,
    every: Duration,
    last: Option<Instant>,
}

impl Upkeep {
    pub fn new(config_dir: Option<PathBuf>, every: Duration) -> Self {
        Upkeep {
            config_dir,
            every,
            last: None,
        }
    }

    /// Checks if due. Returns a line for the log, if anything happened.
    pub fn tick(&mut self, now: Instant) -> Option<String> {
        let dir = self.config_dir.as_deref()?;
        if self
            .last
            .is_some_and(|last| now.duration_since(last) < self.every)
        {
            return None;
        }
        self.last = Some(now);
        match restore_flag(dir) {
            Ok(message) => message,
            Err(e) => Some(format!("could not restore Steam's debug flag: {e}")),
        }
    }
}

/// Exit code that tells the service manager to start the program again (systemd's
/// `Restart=on-failure`), used after an upgrade replaced the program file.
pub const RESTART_EXIT: u8 = 75;

/// Linux shows a running program whose file was replaced (a package or Homebrew upgrade) as
/// "<path> (deleted)".
pub fn is_replaced_link(target: &str) -> bool {
    target.ends_with(" (deleted)")
}

/// True when this running program's file has been replaced by an upgrade, so the new version
/// should take over. Always false where this can't be told (Windows: upgrades stop the
/// helper themselves).
pub fn program_was_replaced() -> bool {
    std::fs::read_link("/proc/self/exe").is_ok_and(|p| is_replaced_link(&p.to_string_lossy()))
}
