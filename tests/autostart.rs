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

/// Writes the real per-user Run key, so only on throwaway CI machines.
#[cfg(windows)]
#[test]
fn windows_run_key_round_trip() {
    if std::env::var_os("STEAM_UPDATE_ALL_CI").is_none() {
        return;
    }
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
