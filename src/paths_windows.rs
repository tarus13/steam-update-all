//! Windows: where Steam's own registry entry says it is installed.

use std::path::PathBuf;

use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

/// `HKCU\Software\Valve\Steam\SteamPath`, if set and not empty.
pub fn registry_steam_path() -> Option<PathBuf> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Valve\\Steam")
        .ok()?;
    let path: String = key.get_value("SteamPath").ok()?;
    super::non_empty(Some(path.into()))
}
