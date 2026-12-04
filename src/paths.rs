//! Where Steam lives and where the helper keeps its own files.
//!
//! All functions take an [`Env`] so they can be tested without touching the real system.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Linux,
    Windows,
}

/// The OS this binary was built for.
pub const CURRENT_OS: Os = if cfg!(windows) {
    Os::Windows
} else {
    Os::Linux
};

/// The parts of the environment that decide paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    pub home: Option<PathBuf>,
    pub xdg_config_home: Option<PathBuf>,
    pub xdg_data_home: Option<PathBuf>,
    pub appdata: Option<PathBuf>,
    pub local_appdata: Option<PathBuf>,
    /// Windows: `HKCU\Software\Valve\Steam\SteamPath`.
    pub steam_registry_path: Option<PathBuf>,
}

fn non_empty(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.filter(|v| !v.is_empty()).map(PathBuf::from)
}

impl Env {
    /// Reads the real environment (and, on Windows, Steam's registry entry).
    pub fn from_system() -> Env {
        Env {
            home: non_empty(std::env::var_os("HOME")),
            xdg_config_home: non_empty(std::env::var_os("XDG_CONFIG_HOME")),
            xdg_data_home: non_empty(std::env::var_os("XDG_DATA_HOME")),
            appdata: non_empty(std::env::var_os("APPDATA")),
            local_appdata: non_empty(std::env::var_os("LOCALAPPDATA")),
            steam_registry_path: registry_steam_path(),
        }
    }

    pub fn config_home(&self) -> Option<PathBuf> {
        self.xdg_config_home
            .clone()
            .or_else(|| self.home.as_ref().map(|h| h.join(".config")))
    }

    pub fn data_home(&self) -> Option<PathBuf> {
        self.xdg_data_home
            .clone()
            .or_else(|| self.home.as_ref().map(|h| h.join(".local").join("share")))
    }
}

#[cfg(windows)]
#[path = "paths_windows.rs"]
mod windows;
#[cfg(windows)]
use windows::registry_steam_path;

#[cfg(not(windows))]
fn registry_steam_path() -> Option<PathBuf> {
    None
}

/// Places Steam is commonly installed, most likely first.
pub fn steam_root_candidates(os: Os, env: &Env) -> Vec<PathBuf> {
    let mut out = Vec::new();
    match os {
        Os::Linux => {
            if let Some(data) = env.data_home() {
                out.push(data.join("Steam"));
            }
            if let Some(home) = &env.home {
                out.push(home.join(".steam").join("steam"));
                out.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
            }
        }
        Os::Windows => {
            if let Some(p) = &env.steam_registry_path {
                out.push(p.clone());
            }
            out.push(PathBuf::from("C:\\Program Files (x86)\\Steam"));
        }
    }
    out
}

/// A folder counts as Steam's if it has a `steamapps` folder.
pub fn looks_like_steam(root: &Path) -> bool {
    root.join("steamapps").is_dir()
}

/// The first candidate that `is_steam` accepts.
pub fn find_steam_root(os: Os, env: &Env, is_steam: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    steam_root_candidates(os, env)
        .into_iter()
        .find(|p| is_steam(p))
}

/// Where the helper keeps its state file.
pub fn config_dir(os: Os, env: &Env) -> Option<PathBuf> {
    match os {
        Os::Linux => env.config_home().map(|c| c.join("steam-update-all")),
        Os::Windows => env.appdata.as_ref().map(|a| a.join("SteamUpdateAll")),
    }
}

/// Where `install` copies the helper program.
pub fn install_dir(os: Os, env: &Env) -> Option<PathBuf> {
    match os {
        Os::Linux => env.data_home().map(|d| d.join("steam-update-all")),
        Os::Windows => env
            .local_appdata
            .as_ref()
            .map(|l| l.join("Programs").join("SteamUpdateAll")),
    }
}

/// True for a copy installed by a Linux package (under /usr), as opposed to one that
/// `install` copied into the user's home folder.
pub fn is_system_copy(exe: &Path) -> bool {
    exe.starts_with("/usr")
}

/// Homebrew keeps each version in `<prefix>/Cellar/<name>/<version>/bin/<file>` and a
/// version-independent shortcut at `<prefix>/opt/<name>/bin/<file>`. For a program inside the
/// Cellar, returns that stable shortcut (so `brew upgrade` needs nothing else).
pub fn brew_stable_path(exe: &Path) -> Option<PathBuf> {
    let parts: Vec<_> = exe.components().collect();
    let cellar = parts.iter().position(|c| c.as_os_str() == "Cellar")?;
    if parts.len() != cellar + 5 || parts[cellar + 3].as_os_str() != "bin" {
        return None;
    }
    let prefix: PathBuf = parts[..cellar].iter().collect();
    Some(
        prefix
            .join("opt")
            .join(parts[cellar + 1])
            .join("bin")
            .join(parts[cellar + 4]),
    )
}

/// Where to run a copy that a package manager looks after (a Linux package, or Homebrew),
/// or None for a plain download that `install` should copy into the user's folder.
pub fn managed_run_path(exe: &Path) -> Option<PathBuf> {
    if is_system_copy(exe) {
        Some(exe.to_path_buf())
    } else {
        brew_stable_path(exe)
    }
}

/// True for a copy a package manager owns, which install/uninstall must never copy over or
/// delete: a Linux package's copy, or a Homebrew copy (also via its `opt` shortcut).
pub fn is_managed_copy(exe: &Path) -> bool {
    managed_run_path(exe).is_some()
        || std::fs::canonicalize(exe).is_ok_and(|real| brew_stable_path(&real).is_some())
}

pub fn exe_name(os: Os) -> &'static str {
    match os {
        Os::Linux => "steam-update-all",
        Os::Windows => "steam-update-all.exe",
    }
}
