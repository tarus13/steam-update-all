mod common;

use std::path::{Path, PathBuf};

use common::FakeRunner;
use steam_update_all::autostart::*;
use steam_update_all::paths::{Env, Os};

fn env_in(dir: &Path) -> Env {
    Env {
        home: Some(dir.to_path_buf()),
        ..Default::default()
    }
}

#[test]
fn systemd_unit_runs_the_helper_in_the_graphical_session() {
    let unit = systemd_unit(Path::new("/opt/x y/steam-update-all"));
    assert!(unit.contains("ExecStart=\"/opt/x y/steam-update-all\" run\n"));
    assert!(unit.contains("WantedBy=graphical-session.target"));
    assert!(unit.contains("PartOf=graphical-session.target"));
    assert!(unit.contains("Restart=on-failure"));
    // Exit code 75 (an upgrade replaced the program) is a planned restart, not a failure.
    assert!(unit.contains("\nSuccessExitStatus=75\n"));
    assert!(unit.contains("\nRestartForceExitStatus=75\n"));
    assert!(unit.starts_with("[Unit]\n"));
}

#[test]
fn names_and_paths() {
    assert_eq!(SERVICE_NAME, "steam-update-all.service");
    assert_eq!(RUN_VALUE, "SteamUpdateAll");
    assert_eq!(
        unit_path(&Env {
            home: Some("/h".into()),
            ..Default::default()
        }),
        Some(PathBuf::from(
            "/h/.config/systemd/user/steam-update-all.service"
        ))
    );
    assert_eq!(unit_path(&Env::default()), None);
    assert_eq!(
        run_command(Path::new("C:/A B/s.exe")),
        "\"C:/A B/s.exe\" run"
    );
}

#[test]
fn stop_never_fails() {
    let mut r = FakeRunner {
        fail_on: vec!["".into()],
        ..Default::default()
    };
    stop(Os::Linux, &mut r);
    stop(Os::Windows, &mut r);
    assert_eq!(r.calls[0], "systemctl --user stop steam-update-all.service");
    assert_eq!(
        r.calls[1],
        format!(
            "taskkill /F /IM steam-update-all.exe /FI PID ne {}",
            std::process::id()
        )
    );
}

#[test]
fn linux_install_writes_the_unit_and_starts_it() {
    let dir = tempfile::tempdir().unwrap();
    let env = env_in(dir.path());
    let mut r = FakeRunner::default();
    assert!(!is_installed(Os::Linux, &env));
    install(Os::Linux, &env, Path::new("/bin/sua"), &mut r).unwrap();
    let unit = unit_path(&env).unwrap();
    assert_eq!(
        std::fs::read_to_string(&unit).unwrap(),
        systemd_unit(Path::new("/bin/sua"))
    );
    assert!(is_installed(Os::Linux, &env));
    assert_eq!(
        r.calls,
        [
            "systemctl --user daemon-reload",
            "systemctl --user enable steam-update-all.service",
            "systemctl --user restart steam-update-all.service",
        ]
    );
}

#[test]
fn linux_install_reports_failures() {
    let dir = tempfile::tempdir().unwrap();
    let env = env_in(dir.path());
    for step in ["daemon-reload", "enable", "restart"] {
        let mut r = FakeRunner {
            fail_on: vec![step.into()],
            ..Default::default()
        };
        assert!(
            install(Os::Linux, &env, Path::new("/bin/sua"), &mut r).is_err(),
            "{step}"
        );
    }
    let mut r = FakeRunner::default();
    let err = install(Os::Linux, &Env::default(), Path::new("/x"), &mut r).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    assert!(r.calls.is_empty());
    // A file where the systemd folder should be.
    let blocked = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(blocked.path().join(".config")).unwrap();
    std::fs::write(blocked.path().join(".config/systemd"), "").unwrap();
    assert!(install(Os::Linux, &env_in(blocked.path()), Path::new("/x"), &mut r).is_err());
}

#[test]
fn linux_uninstall_stops_disables_and_removes() {
    let dir = tempfile::tempdir().unwrap();
    let env = env_in(dir.path());
    install(
        Os::Linux,
        &env,
        Path::new("/bin/sua"),
        &mut FakeRunner::default(),
    )
    .unwrap();
    let mut r = FakeRunner {
        fail_on: vec!["disable".into()],
        ..Default::default()
    };
    uninstall(Os::Linux, &env, &mut r).unwrap();
    assert!(!is_installed(Os::Linux, &env));
    assert_eq!(
        r.calls,
        [
            "systemctl --user stop steam-update-all.service",
            "systemctl --user disable steam-update-all.service",
            "systemctl --user daemon-reload",
        ]
    );
    // Already gone, or no home at all: still fine.
    uninstall(Os::Linux, &env, &mut FakeRunner::default()).unwrap();
    uninstall(Os::Linux, &Env::default(), &mut FakeRunner::default()).unwrap();
}

#[test]
fn linux_uninstall_reports_failures() {
    let dir = tempfile::tempdir().unwrap();
    let env = env_in(dir.path());
    let mut r = FakeRunner {
        fail_on: vec!["daemon-reload".into()],
        ..Default::default()
    };
    assert!(uninstall(Os::Linux, &env, &mut r).is_err());
    // The unit path is a folder: can't remove it as a file.
    std::fs::create_dir_all(unit_path(&env).unwrap()).unwrap();
    assert!(uninstall(Os::Linux, &env, &mut FakeRunner::default()).is_err());
}

#[cfg(unix)]
#[test]
fn system_runner_reports_exit_status() {
    let mut r = SystemRunner;
    r.run("true", &[]).unwrap();
    let err = r.run("false", &["x"]).unwrap_err();
    assert!(err.to_string().contains("false x failed"));
    let err = r.run("sh", &["-c", "echo oops >&2; exit 3"]).unwrap_err();
    assert!(err.to_string().ends_with(": oops"), "{err}");
    assert!(r.run("/definitely/not/a/program", &[]).is_err());
}

#[cfg(not(windows))]
#[test]
fn windows_autostart_is_refused_on_other_systems() {
    let env = Env::default();
    let mut r = FakeRunner::default();
    let e = install(Os::Windows, &env, Path::new("x"), &mut r).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::Unsupported);
    let e = uninstall(Os::Windows, &env, &mut r).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::Unsupported);
    assert!(!is_installed(Os::Windows, &env));
}

/// The Windows tests below share the real per-user registry, so they take turns.
#[cfg(windows)]
static REGISTRY: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Writes the real per-user Run key, so only on throwaway CI machines.
#[cfg(windows)]
#[test]
fn windows_run_key_round_trip() {
    if std::env::var_os("STEAM_UPDATE_ALL_CI").is_none() {
        return;
    }
    let _turn = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let env = Env::default();
    let mut r = FakeRunner::default();
    // A harmless program to "start": where.exe exits immediately.
    let exe = PathBuf::from(std::env::var("SystemRoot").unwrap())
        .join("System32")
        .join("where.exe");
    install(Os::Windows, &env, &exe, &mut r).unwrap();
    assert!(is_installed(Os::Windows, &env));
    let value: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .unwrap()
        .get_value(RUN_VALUE)
        .unwrap();
    assert_eq!(value, run_command(&exe));
    uninstall(Os::Windows, &env, &mut r).unwrap();
    assert!(!is_installed(Os::Windows, &env));
    uninstall(Os::Windows, &env, &mut r).unwrap();
}

#[test]
fn installed_apps_entry() {
    let exe = Path::new("C:/Users/u/AppData/Local/Programs/SteamUpdateAll/steam-update-all.exe");
    let entry = apps_entry(exe, 1_308_160);
    let get = |name: &str| {
        entry
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.clone())
    };
    let text = |s: &str| Some(AppValue::Text(s.to_owned()));
    assert_eq!(get("DisplayName"), text("Steam Update All"));
    assert_eq!(get("DisplayVersion"), text(env!("CARGO_PKG_VERSION")));
    assert_eq!(get("Publisher"), text("tarus13"));
    assert_eq!(get("DisplayIcon"), text(&exe.display().to_string()));
    assert_eq!(
        get("InstallLocation"),
        text(&exe.parent().unwrap().display().to_string())
    );
    assert_eq!(
        get("UninstallString"),
        text(&format!("\"{}\" uninstall", exe.display()))
    );
    assert_eq!(
        get("URLInfoAbout"),
        text("https://github.com/tarus13/steam-update-all")
    );
    assert_eq!(get("NoModify"), Some(AppValue::Number(1)));
    assert_eq!(get("NoRepair"), Some(AppValue::Number(1)));
    assert_eq!(get("EstimatedSize"), Some(AppValue::Number(1278)));
    assert_eq!(entry.len(), 10);
    assert_eq!(APP_KEY, "SteamUpdateAll");
    // Sizes round up to whole KB, and absurd sizes are capped.
    let size = |bytes| {
        apps_entry(exe, bytes)
            .into_iter()
            .find(|(n, _)| *n == "EstimatedSize")
            .map(|(_, v)| v)
    };
    assert_eq!(size(1), Some(AppValue::Number(1)));
    assert_eq!(size(0), Some(AppValue::Number(0)));
    assert_eq!(size(u64::MAX), Some(AppValue::Number(u32::MAX)));
    assert_eq!(
        apps_entry(Path::new("bare.exe"), 0)
            .into_iter()
            .find(|(n, _)| *n == "InstallLocation")
            .map(|(_, v)| v),
        Some(AppValue::Text(String::new()))
    );
}

#[cfg(not(windows))]
#[test]
fn moving_a_running_program_is_windows_only() {
    let e = move_running_exe_away(Path::new("x")).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::Unsupported);
}

/// Writes the real per-user registry, so only on throwaway CI machines.
#[cfg(windows)]
#[test]
fn windows_installed_apps_entry_round_trip() {
    if std::env::var_os("STEAM_UPDATE_ALL_CI").is_none() {
        return;
    }
    let _turn = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let dir = tempfile::tempdir().unwrap();
    // A harmless program to "start": a copy of where.exe, which exits immediately.
    let exe = dir.path().join("steam-update-all.exe");
    std::fs::copy(
        PathBuf::from(std::env::var("SystemRoot").unwrap())
            .join("System32")
            .join("where.exe"),
        &exe,
    )
    .unwrap();
    let env = Env::default();
    let mut r = FakeRunner::default();
    install(Os::Windows, &env, &exe, &mut r).unwrap();
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SteamUpdateAll")
        .unwrap();
    let name: String = key.get_value("DisplayName").unwrap();
    let uninstall_cmd: String = key.get_value("UninstallString").unwrap();
    let size: u32 = key.get_value("EstimatedSize").unwrap();
    let no_modify: u32 = key.get_value("NoModify").unwrap();
    assert_eq!(name, "Steam Update All");
    assert_eq!(uninstall_cmd, format!("\"{}\" uninstall", exe.display()));
    assert!(size > 0);
    assert_eq!(no_modify, 1);
    uninstall(Os::Windows, &env, &mut r).unwrap();
    assert!(
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SteamUpdateAll")
            .is_err()
    );
    assert!(!is_installed(Os::Windows, &env));
}

#[cfg(windows)]
#[test]
fn windows_moves_a_program_out_of_the_way() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("steam-update-all.exe");
    std::fs::write(&exe, b"x").unwrap();
    move_running_exe_away(&exe).unwrap();
    assert!(!exe.exists());
    let moved = std::env::temp_dir().join(format!(
        "steam-update-all-removed-{}.exe",
        std::process::id()
    ));
    assert!(moved.exists());
    std::fs::remove_file(moved).unwrap();
}

#[test]
fn linux_package_copy_uses_the_packaged_service() {
    let dir = tempfile::tempdir().unwrap();
    let env = env_in(dir.path());
    // A leftover home-folder service from an earlier non-package install.
    install(
        Os::Linux,
        &env,
        Path::new("/home/x/.local/share/steam-update-all/steam-update-all"),
        &mut FakeRunner::default(),
    )
    .unwrap();
    let unit = unit_path(&env).unwrap();
    assert!(unit.exists());
    let mut r = FakeRunner::default();
    install(
        Os::Linux,
        &env,
        Path::new("/usr/bin/steam-update-all"),
        &mut r,
    )
    .unwrap();
    assert!(!unit.exists());
    assert_eq!(
        r.calls,
        [
            "systemctl --user daemon-reload",
            "systemctl --user enable steam-update-all.service",
            "systemctl --user restart steam-update-all.service",
        ]
    );
    // Already gone: fine.
    install(
        Os::Linux,
        &env,
        Path::new("/usr/bin/steam-update-all"),
        &mut FakeRunner::default(),
    )
    .unwrap();
    // The unit path is a folder: reported.
    std::fs::create_dir_all(&unit).unwrap();
    assert!(
        install(
            Os::Linux,
            &env,
            Path::new("/usr/bin/steam-update-all"),
            &mut FakeRunner::default()
        )
        .is_err()
    );
}

#[test]
fn enabled_package_service_counts_as_installed() {
    let dir = tempfile::tempdir().unwrap();
    let env = env_in(dir.path());
    assert!(!is_installed(Os::Linux, &env));
    let wants = dir
        .path()
        .join(".config/systemd/user/graphical-session.target.wants");
    std::fs::create_dir_all(&wants).unwrap();
    std::fs::write(wants.join("steam-update-all.service"), "").unwrap();
    assert!(is_installed(Os::Linux, &env));
    assert!(!is_installed(Os::Linux, &Env::default()));
}

#[test]
fn packaged_service_file_matches_the_program() {
    // packaging/steam-update-all.service is what the Linux package installs system-wide.
    let shipped = include_str!("../packaging/steam-update-all.service");
    assert_eq!(
        shipped,
        systemd_unit(Path::new("/usr/bin/steam-update-all"))
    );
}
