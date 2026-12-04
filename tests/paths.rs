use std::path::{Path, PathBuf};

use steam_update_all::paths::*;

fn linux_env() -> Env {
    Env {
        home: Some("/home/u".into()),
        ..Default::default()
    }
}

#[test]
fn linux_candidates_cover_native_symlink_and_flatpak() {
    assert_eq!(
        steam_root_candidates(Os::Linux, &linux_env()),
        vec![
            PathBuf::from("/home/u/.local/share/Steam"),
            PathBuf::from("/home/u/.steam/steam"),
            PathBuf::from("/home/u/.var/app/com.valvesoftware.Steam/.local/share/Steam"),
        ]
    );
    let xdg = Env {
        xdg_data_home: Some("/data".into()),
        ..linux_env()
    };
    assert_eq!(
        steam_root_candidates(Os::Linux, &xdg)[0],
        PathBuf::from("/data/Steam")
    );
    assert!(steam_root_candidates(Os::Linux, &Env::default()).is_empty());
}

#[test]
fn windows_candidates_prefer_the_registry() {
    let env = Env {
        steam_registry_path: Some("D:/Games/Steam".into()),
        ..Default::default()
    };
    assert_eq!(
        steam_root_candidates(Os::Windows, &env),
        vec![
            PathBuf::from("D:/Games/Steam"),
            PathBuf::from("C:\\Program Files (x86)\\Steam")
        ]
    );
    assert_eq!(
        steam_root_candidates(Os::Windows, &Env::default()),
        vec![PathBuf::from("C:\\Program Files (x86)\\Steam")]
    );
}

#[test]
fn finds_the_first_folder_that_is_steam() {
    let env = linux_env();
    let found = find_steam_root(Os::Linux, &env, |p| p.ends_with(".steam/steam"));
    assert_eq!(found, Some(PathBuf::from("/home/u/.steam/steam")));
    assert_eq!(find_steam_root(Os::Linux, &env, |_| false), None);
    assert_eq!(
        find_steam_root(Os::Linux, &env, |_| true),
        Some(PathBuf::from("/home/u/.local/share/Steam"))
    );
}

#[test]
fn a_steam_folder_has_steamapps() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!looks_like_steam(dir.path()));
    std::fs::write(dir.path().join("steamapps"), "").unwrap();
    assert!(
        !looks_like_steam(dir.path()),
        "a file named steamapps is not enough"
    );
    std::fs::remove_file(dir.path().join("steamapps")).unwrap();
    std::fs::create_dir(dir.path().join("steamapps")).unwrap();
    assert!(looks_like_steam(dir.path()));
    assert!(!looks_like_steam(Path::new("/definitely/not/here")));
}

#[test]
fn own_folders_per_platform() {
    let env = Env {
        home: Some("/home/u".into()),
        appdata: Some("C:/Users/u/AppData/Roaming".into()),
        local_appdata: Some("C:/Users/u/AppData/Local".into()),
        ..Default::default()
    };
    assert_eq!(
        config_dir(Os::Linux, &env),
        Some("/home/u/.config/steam-update-all".into())
    );
    assert_eq!(
        install_dir(Os::Linux, &env),
        Some("/home/u/.local/share/steam-update-all".into())
    );
    assert_eq!(
        config_dir(Os::Windows, &env),
        Some(PathBuf::from("C:/Users/u/AppData/Roaming").join("SteamUpdateAll"))
    );
    assert_eq!(
        install_dir(Os::Windows, &env),
        Some(
            PathBuf::from("C:/Users/u/AppData/Local")
                .join("Programs")
                .join("SteamUpdateAll")
        )
    );
    let xdg = Env {
        xdg_config_home: Some("/cfg".into()),
        ..env.clone()
    };
    assert_eq!(
        config_dir(Os::Linux, &xdg),
        Some("/cfg/steam-update-all".into())
    );
    assert_eq!(config_dir(Os::Linux, &Env::default()), None);
    assert_eq!(install_dir(Os::Linux, &Env::default()), None);
    assert_eq!(config_dir(Os::Windows, &Env::default()), None);
    assert_eq!(install_dir(Os::Windows, &Env::default()), None);
}

#[test]
fn exe_names() {
    assert_eq!(exe_name(Os::Linux), "steam-update-all");
    assert_eq!(exe_name(Os::Windows), "steam-update-all.exe");
    assert_eq!(
        CURRENT_OS,
        if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    );
}

#[test]
fn reads_the_real_environment() {
    let env = Env::from_system();
    assert_eq!(
        env.home,
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    );
    assert_eq!(
        env.xdg_config_home,
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    );
    assert_eq!(
        env.xdg_data_home,
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    );
    assert_eq!(
        env.appdata,
        std::env::var_os("APPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    );
    assert_eq!(
        env.local_appdata,
        std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    );
    if !cfg!(windows) {
        assert_eq!(env.steam_registry_path, None);
    }
}

/// Writes Steam's registry entry, so only on throwaway CI machines.
#[cfg(windows)]
#[test]
fn reads_steams_registry_entry() {
    if std::env::var_os("STEAM_UPDATE_ALL_CI").is_none() {
        return;
    }
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey("Software\\Valve\\Steam")
        .unwrap();
    key.set_value("SteamPath", &"C:/FakeSteam").unwrap();
    assert_eq!(
        Env::from_system().steam_registry_path,
        Some(PathBuf::from("C:/FakeSteam"))
    );
    key.set_value("SteamPath", &"").unwrap();
    assert_eq!(Env::from_system().steam_registry_path, None);
    key.delete_value("SteamPath").unwrap();
    assert_eq!(Env::from_system().steam_registry_path, None);
    RegKey::predef(HKEY_CURRENT_USER)
        .delete_subkey_all("Software\\Valve")
        .unwrap();
    assert_eq!(Env::from_system().steam_registry_path, None);
}

#[test]
fn package_copies_live_under_usr() {
    assert!(is_system_copy(Path::new("/usr/bin/steam-update-all")));
    assert!(is_system_copy(Path::new("/usr/local/bin/steam-update-all")));
    assert!(!is_system_copy(Path::new(
        "/home/u/.local/share/steam-update-all/steam-update-all"
    )));
    assert!(!is_system_copy(Path::new("/usrx/bin/steam-update-all")));
    assert!(!is_system_copy(Path::new("usr/bin/steam-update-all")));
}

#[test]
fn homebrew_copies_run_from_the_stable_opt_shortcut() {
    let cellar =
        Path::new("/home/linuxbrew/.linuxbrew/Cellar/steam-update-all/1.1/bin/steam-update-all");
    let opt = PathBuf::from("/home/linuxbrew/.linuxbrew/opt/steam-update-all/bin/steam-update-all");
    assert_eq!(brew_stable_path(cellar), Some(opt.clone()));
    assert_eq!(managed_run_path(cellar), Some(opt));
    // Not a Cellar program: wrong shape, no "bin", or no Cellar at all.
    assert_eq!(
        brew_stable_path(Path::new("/x/Cellar/name/1.0/steam-update-all")),
        None
    );
    assert_eq!(
        brew_stable_path(Path::new("/x/Cellar/name/1.0/sbin/steam-update-all")),
        None
    );
    assert_eq!(
        brew_stable_path(Path::new("/x/Cellar/name/1.0/bin/sub/steam-update-all")),
        None
    );
    assert_eq!(
        brew_stable_path(Path::new(
            "/home/u/.local/share/steam-update-all/steam-update-all"
        )),
        None
    );
    // A package's copy runs where it is; a plain download is not managed.
    let usr = Path::new("/usr/bin/steam-update-all");
    assert_eq!(managed_run_path(usr), Some(usr.to_path_buf()));
    assert_eq!(
        managed_run_path(Path::new("/home/u/Downloads/steam-update-all-1.0-linux")),
        None
    );
}

#[cfg(unix)]
#[test]
fn managed_copies_include_homebrews_opt_shortcut() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("Cellar/steam-update-all/1.1/bin");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("steam-update-all"), b"x").unwrap();
    std::fs::create_dir_all(dir.path().join("opt")).unwrap();
    std::os::unix::fs::symlink(
        dir.path().join("Cellar/steam-update-all/1.1"),
        dir.path().join("opt/steam-update-all"),
    )
    .unwrap();
    let shortcut = dir.path().join("opt/steam-update-all/bin/steam-update-all");
    assert!(
        is_managed_copy(&shortcut),
        "the opt shortcut resolves into the Cellar"
    );
    assert!(is_managed_copy(&real.join("steam-update-all")));
    assert!(is_managed_copy(Path::new("/usr/bin/steam-update-all")));
    let plain = dir.path().join("steam-update-all");
    std::fs::write(&plain, b"x").unwrap();
    assert!(!is_managed_copy(&plain));
    assert!(!is_managed_copy(&dir.path().join("missing")));
}
