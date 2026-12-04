//! Runs the real program. It gets a temporary home folder and a closed debug port, so it
//! can't reach a real Steam or change anything outside the temporary folder.
//!
//! On Windows, Steam's location comes from the registry, so on a developer's own PC the
//! program could find a real Steam. The Windows runs therefore only happen on throwaway CI
//! machines (`STEAM_UPDATE_ALL_CI=1`).

use std::net::TcpListener;
use std::process::{Command, Output};

/// Refuses to start the program while a real Steam debug port is reachable. The program is
/// always pointed at another port, but mutation testing deliberately breaks code (for
/// example the port override); this makes sure even a broken copy can't reach a real Steam.
/// `tools/check.sh` runs the tests in an isolated network where port 8080 doesn't exist.
fn assert_no_real_steam() {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], 8080));
    assert!(
        std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(200)).is_err(),
        "a real Steam debug port is open on 127.0.0.1:8080; run the tests with tools/check.sh \
         (isolated network) or close Steam first"
    );
}

/// A clean environment, keeping only what coverage measurement needs.
fn command() -> Command {
    command_for(std::path::Path::new(env!("CARGO_BIN_EXE_steam-update-all")))
}

/// Like [`command`], for a given copy of the program.
fn command_for(program: &std::path::Path) -> Command {
    assert_no_real_steam();
    let mut c = Command::new(program);
    c.env_clear();
    c.env("STEAM_UPDATE_ALL_NO_DIALOGS", "1");
    for key in [
        "LLVM_PROFILE_FILE",
        "CARGO_LLVM_COV_TARGET_DIR",
        "SystemRoot",
    ] {
        if let Some(v) = std::env::var_os(key) {
            c.env(key, v);
        }
    }
    c
}

fn closed_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn run(args: &[&str]) -> (Output, tempfile::TempDir) {
    let home = tempfile::tempdir().unwrap();
    let out = command()
        .args(args)
        .env("HOME", home.path())
        .env("APPDATA", home.path().join("Roaming"))
        .env("LOCALAPPDATA", home.path().join("Local"))
        .env("STEAM_UPDATE_ALL_PORT", closed_port().to_string())
        .output()
        .unwrap();
    (out, home)
}

/// Whether it is safe to run the program on this machine (always on Linux/macOS).
fn safe_machine() -> bool {
    !cfg!(windows) || std::env::var_os("STEAM_UPDATE_ALL_CI").is_some()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn help_and_no_arguments_show_usage() {
    if !safe_machine() {
        return;
    }
    for args in [&["help"][..], &[]] {
        let (o, _h) = run(args);
        assert!(o.status.success());
        assert!(stdout(&o).contains("Usage: steam-update-all <command>"));
    }
}

#[test]
fn version_prints_the_package_version() {
    if !safe_machine() {
        return;
    }
    let (o, _h) = run(&["--version"]);
    assert!(o.status.success());
    assert_eq!(stdout(&o).trim(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn bad_command_fails_with_usage() {
    if !safe_machine() {
        return;
    }
    let (o, _h) = run(&["explode"]);
    assert!(!o.status.success());
    assert!(stderr(&o).starts_with("unknown command: explode"));
    assert!(stderr(&o).contains("Usage:"));
}

#[test]
fn status_in_an_empty_home() {
    if !safe_machine() {
        return;
    }
    let (o, _h) = run(&["status"]);
    assert!(o.status.success());
    let text = stdout(&o);
    assert!(text.contains("Steam folder:        not found"));
    assert!(text.contains("Installed:           no"));
    assert!(text.contains("Steam reachable:     no"));
}

#[test]
fn install_without_steam_fails_cleanly_and_changes_nothing() {
    if !safe_machine() {
        return;
    }
    let (o, home) = run(&["install"]);
    assert!(!o.status.success());
    assert_eq!(
        stderr(&o).trim(),
        "Couldn't find Steam. Is it installed for this user?"
    );
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
}

#[test]
fn status_without_a_home_folder_fails() {
    if !safe_machine() {
        return;
    }
    let out = command()
        .arg("status")
        .env("STEAM_UPDATE_ALL_PORT", closed_port().to_string())
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert_eq!(stderr(&out).trim(), "Couldn't find your settings folder.");
}

/// Full install and uninstall through the real program, with a fake `systemctl` first on
/// PATH (PATH holds nothing else), so no real service is ever touched.
#[cfg(unix)]
#[test]
fn install_then_uninstall_end_to_end_with_a_fake_systemctl() {
    use std::os::unix::fs::PermissionsExt;

    let home = tempfile::tempdir().unwrap();
    let steam = home.path().join(".local/share/Steam");
    std::fs::create_dir_all(steam.join("steamapps")).unwrap();
    let bin = home.path().join("fakebin");
    std::fs::create_dir(&bin).unwrap();
    let log = home.path().join("systemctl.log");
    let fake = bin.join("systemctl");
    std::fs::write(&fake, "#!/bin/sh\necho \"$@\" >> \"$FAKE_LOG\"\n").unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();

    let program = |arg: &str| {
        command()
            .arg(arg)
            .env("HOME", home.path())
            .env("PATH", &bin)
            .env("FAKE_LOG", &log)
            .env("STEAM_UPDATE_ALL_PORT", closed_port().to_string())
            .output()
            .unwrap()
    };

    let o = program("install");
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).starts_with("Steam Update All is installed and running."));
    assert!(steam.join(".cef-enable-remote-debugging").exists());
    let installed = home
        .path()
        .join(".local/share/steam-update-all/steam-update-all");
    assert!(installed.exists());
    let unit = home
        .path()
        .join(".config/systemd/user/steam-update-all.service");
    assert!(
        std::fs::read_to_string(&unit)
            .unwrap()
            .contains(&format!("ExecStart=\"{}\" run", installed.display()))
    );

    let o = program("uninstall");
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).starts_with("Steam Update All is uninstalled."));
    assert!(!steam.join(".cef-enable-remote-debugging").exists());
    assert!(!installed.exists());
    assert!(!unit.exists());

    let calls = std::fs::read_to_string(&log).unwrap();
    assert_eq!(
        calls.lines().collect::<Vec<_>>(),
        [
            "--user stop steam-update-all.service",
            "--user daemon-reload",
            "--user enable steam-update-all.service",
            "--user restart steam-update-all.service",
            "--user stop steam-update-all.service",
            "--user disable steam-update-all.service",
            "--user daemon-reload",
        ]
    );
}

/// `status` against a fake Steam debug port (one main window): proves the program talks to
/// the port it was given, and to nothing else.
#[test]
fn status_uses_the_given_debug_port() {
    if !safe_machine() {
        return;
    }
    use std::io::{BufRead, BufReader, Write};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let server = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut stream = loop {
            match listener.accept() {
                Ok((s, _)) => break s,
                Err(_) if std::time::Instant::now() < deadline => {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                Err(e) => panic!("the program never connected to the given port: {e}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap() > 2 {
            line.clear();
        }
        let body = r#"[{"id":"A","title":"Steam","type":"page","webSocketDebuggerUrl":"ws://127.0.0.1:1/devtools/page/A"}]"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    let home = tempfile::tempdir().unwrap();
    let o = command()
        .arg("status")
        .env("HOME", home.path())
        .env("APPDATA", home.path().join("Roaming"))
        .env("STEAM_UPDATE_ALL_PORT", port.to_string())
        .output()
        .unwrap();
    server.join().unwrap();
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).contains("Steam reachable:     yes"));
    assert!(stdout(&o).contains("Steam main windows:  1"));
}

/// Explicit commands never open desktop dialogs, even without a terminal (scripts):
/// a fake kdialog first on PATH records any attempt.
#[cfg(unix)]
#[test]
fn explicit_commands_print_instead_of_opening_dialogs() {
    if !safe_machine() {
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let log = home.path().join("dialogs.log");
    let fake = bin.join("kdialog");
    std::fs::write(&fake, "#!/bin/sh\necho \"$@\" >> \"$FAKE_LOG\"\n").unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    for args in [&["--version"][..], &["status"], &["help"]] {
        let o = command()
            .env_remove("STEAM_UPDATE_ALL_NO_DIALOGS")
            .args(args)
            .env("HOME", home.path())
            .env("PATH", &bin)
            .env("FAKE_LOG", &log)
            .env("STEAM_UPDATE_ALL_PORT", closed_port().to_string())
            .output()
            .unwrap();
        assert!(o.status.success(), "{args:?}: {}", stderr(&o));
        assert!(!stdout(&o).is_empty(), "{args:?} printed nothing");
    }
    assert!(
        !log.exists(),
        "a dialog was opened: {:?}",
        std::fs::read_to_string(&log)
    );
}

/// Started with no arguments and no terminal (the app menu): asks with a dialog.
#[cfg(unix)]
#[test]
fn menu_start_asks_with_a_dialog() {
    if !safe_machine() {
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let log = home.path().join("dialogs.log");
    // Answers "No" to the question.
    let fake = bin.join("kdialog");
    std::fs::write(&fake, "#!/bin/sh\necho \"$@\" >> \"$FAKE_LOG\"\nexit 1\n").unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let o = command()
        .env_remove("STEAM_UPDATE_ALL_NO_DIALOGS")
        .env("HOME", home.path())
        .env("PATH", &bin)
        .env("FAKE_LOG", &log)
        .env("STEAM_UPDATE_ALL_PORT", closed_port().to_string())
        .output()
        .unwrap();
    assert!(o.status.success());
    let asked = std::fs::read_to_string(&log).unwrap();
    assert!(
        asked.contains("--yesno Add an \"Update All\" button"),
        "{asked}"
    );
    assert_eq!(
        asked.matches("--title").count(),
        1,
        "said No: nothing else happens"
    );
    assert!(!asked.contains("--msgbox") && !asked.contains("--error"));
}

/// When an upgrade replaces the running program's file, the background helper exits with the
/// restart code so the service manager starts the new version.
#[cfg(target_os = "linux")]
#[test]
fn background_helper_hands_over_after_an_upgrade() {
    if !safe_machine() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let copy = home.path().join("steam-update-all");
    std::fs::copy(env!("CARGO_BIN_EXE_steam-update-all"), &copy).unwrap();
    // Starting a just-copied program can briefly fail with "Text file busy" while other
    // tests run in parallel (a Linux quirk); try again for a moment.
    let port = closed_port().to_string();
    let mut tries = 0;
    let mut child = loop {
        match command_for(&copy)
            .arg("run")
            .env("HOME", home.path())
            .env("STEAM_UPDATE_ALL_PORT", &port)
            .stdout(std::process::Stdio::piped())
            .spawn()
        {
            Ok(c) => break c,
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 50 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => panic!("could not start the copy: {e}"),
        }
    };
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert!(
        child.try_wait().unwrap().is_none(),
        "the helper keeps running"
    );
    std::fs::remove_file(&copy).unwrap(); // what an upgrade does to the old file
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the helper did not notice the upgrade"
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    assert_eq!(status.code(), Some(75));
    let mut out = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take().unwrap(), &mut out).unwrap();
    assert!(out.contains("restarting into the new version"), "{out}");
}
