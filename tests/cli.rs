//! install / uninstall / status against temporary folders, a fake Steam and a fake systemctl.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{FakeRunner, FakeSteam, window};
use steam_update_all::cli::{self, Command, Context, UsageError};
use steam_update_all::debug_flag;
use steam_update_all::devtools::Error;
use steam_update_all::paths::{Env, Os};
use steam_update_all::payload;
use steam_update_all::state;

#[test]
fn parses_commands() {
    let none: [&str; 0] = [];
    assert_eq!(cli::parse(&none), Ok(Command::Interactive));
    for (arg, cmd) in [
        ("run", Command::Run),
        ("install", Command::Install),
        ("uninstall", Command::Uninstall),
        ("status", Command::Status),
        ("help", Command::Help),
        ("--help", Command::Help),
        ("-h", Command::Help),
        ("version", Command::Version),
        ("--version", Command::Version),
        ("-V", Command::Version),
    ] {
        assert_eq!(cli::parse(&[arg]), Ok(cmd), "{arg}");
    }
    assert_eq!(
        cli::parse(&["nope"]),
        Err(UsageError("unknown command: nope".into()))
    );
    assert_eq!(
        cli::parse(&["install", "now"]),
        Err(UsageError("expected exactly one command".into()))
    );
    assert!(cli::HELP.contains("install") && cli::HELP.contains("uninstall"));
}

/// A fake home with a Steam folder and a "downloaded" copy of the helper.
struct World {
    _dir: tempfile::TempDir,
    home: PathBuf,
    steam: PathBuf,
    download: PathBuf,
}

impl World {
    fn new() -> World {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().to_path_buf();
        let steam = home.join(".local").join("share").join("Steam");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        let download = home.join("Downloads").join("steam-update-all");
        fs::create_dir_all(download.parent().unwrap()).unwrap();
        fs::write(&download, b"binary").unwrap();
        World {
            _dir: dir,
            home,
            steam,
            download,
        }
    }

    fn env(&self) -> Env {
        Env {
            home: Some(self.home.clone()),
            ..Default::default()
        }
    }

    fn config(&self) -> PathBuf {
        self.home.join(".config").join("steam-update-all")
    }

    fn installed(&self) -> PathBuf {
        self.home
            .join(".local")
            .join("share")
            .join("steam-update-all")
            .join("steam-update-all")
    }
}

fn is_steam(p: &Path) -> bool {
    p.join("steamapps").is_dir()
}

fn ctx<'a>(
    w: &World,
    steam: &'a FakeSteam,
    runner: &'a mut FakeRunner,
    exe: &Path,
) -> Context<'a, FakeSteam, FakeRunner> {
    Context {
        os: Os::Linux,
        env: w.env(),
        devtools: steam,
        runner,
        current_exe: exe.to_path_buf(),
        is_steam: &is_steam,
    }
}

#[test]
fn install_sets_everything_up() {
    let w = World::new();
    let steam = FakeSteam::down();
    let mut runner = FakeRunner::default();
    let out = cli::install(&mut ctx(&w, &steam, &mut runner, &w.download)).unwrap();

    assert_eq!(fs::read(w.installed()).unwrap(), b"binary");
    assert!(debug_flag::is_present(&w.steam));
    let saved = state::load(&w.config()).unwrap().unwrap();
    assert_eq!(saved.steam_root, w.steam);
    assert!(saved.created_flag);
    assert_eq!(saved.installed_exe, w.installed());
    assert_eq!(
        runner.calls[0],
        "systemctl --user stop steam-update-all.service"
    );
    assert!(
        runner
            .calls
            .iter()
            .any(|c| c.ends_with("restart steam-update-all.service"))
    );
    assert_eq!(out[0], "Steam Update All is installed and running.");
    assert!(out[1].starts_with("Restart Steam once"));
    assert!(out[2].contains("above \"Up Next\""));
    assert_eq!(out.len(), 3);
}

#[test]
fn install_keeps_someone_elses_flag_and_says_no_restart_needed() {
    let w = World::new();
    debug_flag::ensure(&w.steam).unwrap(); // e.g. Decky Loader's
    let steam = FakeSteam::down();
    let mut runner = FakeRunner::default();
    let out = cli::install(&mut ctx(&w, &steam, &mut runner, &w.download)).unwrap();
    assert!(!state::load(&w.config()).unwrap().unwrap().created_flag);
    assert_eq!(out.len(), 2);
    assert!(!out.iter().any(|l| l.contains("Restart Steam")));
}

#[test]
fn reinstall_remembers_that_we_created_the_flag() {
    let w = World::new();
    let steam = FakeSteam::down();
    cli::install(&mut ctx(
        &w,
        &steam,
        &mut FakeRunner::default(),
        &w.download,
    ))
    .unwrap();
    cli::install(&mut ctx(
        &w,
        &steam,
        &mut FakeRunner::default(),
        &w.download,
    ))
    .unwrap();
    assert!(state::load(&w.config()).unwrap().unwrap().created_flag);

    // ...but not if the saved state was for a different Steam folder.
    let mut s = state::load(&w.config()).unwrap().unwrap();
    s.steam_root = "/elsewhere".into();
    state::save(&w.config(), &s).unwrap();
    cli::install(&mut ctx(
        &w,
        &steam,
        &mut FakeRunner::default(),
        &w.download,
    ))
    .unwrap();
    assert!(!state::load(&w.config()).unwrap().unwrap().created_flag);
}

#[test]
fn install_from_the_installed_copy_does_not_copy_onto_itself() {
    let w = World::new();
    let steam = FakeSteam::down();
    cli::install(&mut ctx(
        &w,
        &steam,
        &mut FakeRunner::default(),
        &w.download,
    ))
    .unwrap();
    fs::write(w.installed(), b"installed").unwrap();
    let installed = w.installed();
    cli::install(&mut ctx(&w, &steam, &mut FakeRunner::default(), &installed)).unwrap();
    assert_eq!(fs::read(w.installed()).unwrap(), b"installed");
}

#[test]
fn install_explains_what_is_missing() {
    let w = World::new();
    let steam = FakeSteam::down();
    fs::remove_dir_all(w.steam.join("steamapps")).unwrap();
    let e = cli::install(&mut ctx(
        &w,
        &steam,
        &mut FakeRunner::default(),
        &w.download,
    ))
    .unwrap_err();
    assert_eq!(e.0, "Couldn't find Steam. Is it installed for this user?");
    assert_eq!(e.to_string(), e.0);

    let mut r = FakeRunner::default();

    let mut c = ctx(&w, &steam, &mut r, &w.download);
    c.is_steam = &|_| true;
    c.env = Env::default();
    c.env.xdg_data_home = Some(w.home.join("data"));
    let e = cli::install(&mut c).unwrap_err();
    assert_eq!(e.0, "Couldn't find your settings folder.");

    let mut r = FakeRunner::default();

    let mut c = ctx(&w, &steam, &mut r, &w.download);
    c.is_steam = &|_| true;
    c.env = Env::default();
    c.env.xdg_config_home = Some(w.home.join("cfg"));
    c.env.steam_registry_path = None;
    c.os = Os::Windows;
    c.env.appdata = Some(w.home.join("appdata"));
    let e = cli::install(&mut c).unwrap_err();
    assert_eq!(e.0, "Couldn't find a folder to install into.");
}

#[test]
fn install_reports_io_and_service_failures() {
    let w = World::new();
    let steam = FakeSteam::down();
    let missing = w.home.join("gone");
    let e = cli::install(&mut ctx(&w, &steam, &mut FakeRunner::default(), &missing)).unwrap_err();
    assert!(!e.0.is_empty());

    let mut runner = FakeRunner {
        fail_on: vec!["enable".into()],
        ..Default::default()
    };
    assert!(cli::install(&mut ctx(&w, &steam, &mut runner, &w.download)).is_err());

    fs::write(state::state_path(&w.config()), "{broken").unwrap();
    assert!(
        cli::install(&mut ctx(
            &w,
            &steam,
            &mut FakeRunner::default(),
            &w.download
        ))
        .is_err()
    );
}

#[test]
fn uninstall_undoes_exactly_what_install_did() {
    let w = World::new();
    let steam = FakeSteam::with_targets(vec![window("A", "Steam")]);
    steam.answer(Ok("removed"));
    cli::install(&mut ctx(
        &w,
        &FakeSteam::down(),
        &mut FakeRunner::default(),
        &w.download,
    ))
    .unwrap();
    let mut runner = FakeRunner::default();
    let out = cli::uninstall(&mut ctx(&w, &steam, &mut runner, &w.download)).unwrap();

    assert!(!debug_flag::is_present(&w.steam));
    assert!(!w.installed().exists());
    assert!(
        !w.installed().parent().unwrap().exists(),
        "empty program folder removed"
    );
    assert!(!w.config().exists(), "empty settings folder removed");
    assert!(w.download.exists());
    assert_eq!(state::load(&w.config()).unwrap(), None);
    assert!(runner.calls.iter().any(|c| c.contains("disable")));
    assert_eq!(steam.evaluated.borrow()[0].1, payload::REMOVE_EXPRESSION);
    assert_eq!(out[0], "Steam Update All is uninstalled.");
    assert!(out[1].starts_with("Removed Steam's debug flag"));
    assert_eq!(out.len(), 2);
}

#[test]
fn uninstall_leaves_a_flag_it_did_not_create() {
    let w = World::new();
    debug_flag::ensure(&w.steam).unwrap();
    let down = FakeSteam::down();
    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    let out = cli::uninstall(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    assert!(debug_flag::is_present(&w.steam));
    assert!(out[1].starts_with("Left Steam's debug flag in place"));

    // Nothing to say when the flag is gone anyway.
    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    debug_flag::remove(&w.steam).unwrap();
    let out = cli::uninstall(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    assert_eq!(out.len(), 1);
}

#[test]
fn uninstall_without_install_is_harmless() {
    let w = World::new();
    debug_flag::ensure(&w.steam).unwrap();
    let down = FakeSteam::down();
    let out = cli::uninstall(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    assert_eq!(out, ["Steam Update All is uninstalled."]);
    assert!(
        debug_flag::is_present(&w.steam),
        "never remove a flag we didn't create"
    );
}

#[test]
fn uninstall_from_the_installed_copy() {
    let w = World::new();
    let down = FakeSteam::down();
    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    let installed = w.installed();
    let out = cli::uninstall(&mut ctx(&w, &down, &mut FakeRunner::default(), &installed)).unwrap();
    assert!(!installed.exists(), "Linux can delete the running program");
    assert!(!out.iter().any(|l| l.starts_with("You can now delete")));
}

#[test]
fn uninstall_reports_failures() {
    let w = World::new();
    let down = FakeSteam::down();
    let mut runner = FakeRunner {
        fail_on: vec!["daemon-reload".into()],
        ..Default::default()
    };
    assert!(cli::uninstall(&mut ctx(&w, &down, &mut runner, &w.download)).is_err());

    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    fs::remove_file(w.installed()).unwrap();
    fs::create_dir(w.installed()).unwrap();
    assert!(cli::uninstall(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).is_err());

    let w = World::new();
    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    debug_flag::remove(&w.steam).unwrap();
    fs::create_dir(debug_flag::flag_path(&w.steam)).unwrap();
    assert!(cli::uninstall(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).is_err());

    let mut r = FakeRunner::default();

    let mut c = ctx(&w, &down, &mut r, &w.download);
    c.env = Env::default();
    assert!(cli::uninstall(&mut c).is_err());

    let w = World::new();
    let mut r = FakeRunner::default();
    let mut c = ctx(&w, &down, &mut r, &w.download);
    c.env.xdg_data_home = None;
    c.env.home = None;
    c.env.xdg_config_home = Some(w.home.join("cfg"));
    assert_eq!(
        cli::uninstall(&mut c).unwrap_err().0,
        "Couldn't find a folder to install into."
    );
}

#[test]
fn removing_live_buttons_counts_windows_that_had_one() {
    let steam = FakeSteam::with_targets(vec![
        window("A", "Steam"),
        window("B", "Steam"),
        window("C", "Steam"),
        window("D", "Other"),
        window("S", "SharedJSContext"),
    ]);
    steam.answer(Ok("removed"));
    steam.answer(Ok("removed"));
    steam.answer(Ok("absent"));
    steam.answer(Ok("removed"));
    assert_eq!(cli::remove_live_buttons(&steam), 3);
    assert_eq!(steam.eval_count(), 4);
    assert!(steam.evaluated.borrow()[3].0.ends_with("/S"));
    let failing = FakeSteam::with_targets(vec![window("A", "Steam")]);
    failing.answer(Err(Error::Unreachable("x".into())));
    assert_eq!(cli::remove_live_buttons(&failing), 0);
    assert_eq!(cli::remove_live_buttons(&FakeSteam::down()), 0);
}

#[test]
fn status_reports_the_setup() {
    let w = World::new();
    let steam = FakeSteam::with_targets(vec![window("A", "Steam"), window("B", "Other")]);
    let lines = cli::status(&mut ctx(
        &w,
        &steam,
        &mut FakeRunner::default(),
        &w.download,
    ))
    .unwrap();
    assert_eq!(
        lines[0],
        format!("Steam folder:        {}", w.steam.display())
    );
    assert_eq!(lines[1], "Steam debug flag:    no");
    assert_eq!(lines[2], "Installed:           no");
    assert_eq!(lines[3], "Starts at login:     no");
    assert_eq!(lines[4], "Steam reachable:     yes");
    assert_eq!(lines[5], "Steam main windows:  1");
    assert_eq!(
        lines[6],
        format!(
            "Button version:      {}",
            payload::version_of(payload::BUTTON_JS)
        )
    );

    cli::install(&mut ctx(
        &w,
        &FakeSteam::down(),
        &mut FakeRunner::default(),
        &w.download,
    ))
    .unwrap();
    let down = FakeSteam::down();
    let lines = cli::status(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    assert_eq!(lines[1], "Steam debug flag:    yes");
    assert_eq!(lines[2], "Installed:           yes");
    assert_eq!(lines[3], "Starts at login:     yes");
    assert_eq!(lines[4], "Steam reachable:     no");
    assert_eq!(lines[5], "Steam main windows:  0");

    fs::remove_dir_all(w.steam.join("steamapps")).unwrap();
    let lines = cli::status(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    assert_eq!(lines[0], "Steam folder:        not found");
    assert_eq!(lines[1], "Steam debug flag:    no");

    let mut r = FakeRunner::default();

    let mut c = ctx(&w, &down, &mut r, &w.download);
    c.env = Env::default();
    assert!(cli::status(&mut c).is_err());
}

#[test]
fn removing_the_installed_copy() {
    let w = World::new();
    let other = w.home.join("other");
    fs::write(&other, b"x").unwrap();
    // Some other copy: deleted, quietly.
    assert_eq!(
        cli::remove_installed_copy(Os::Linux, &w.download, &other).unwrap(),
        None
    );
    assert!(!other.exists());
    // Already gone: fine.
    assert_eq!(
        cli::remove_installed_copy(Os::Linux, &w.download, &other).unwrap(),
        None
    );
    // It's the running program on Windows: moved out of the way (only a Windows build can do
    // that; elsewhere the user is told where it is and it stays).
    let me = &w.download;
    let answer = cli::remove_installed_copy(Os::Windows, me, me).unwrap();
    if cfg!(windows) {
        assert_eq!(answer, None);
        assert!(!me.exists());
        let moved = std::env::temp_dir().join(format!(
            "steam-update-all-removed-{}.exe",
            std::process::id()
        ));
        fs::rename(&moved, me).unwrap();
    } else {
        assert_eq!(
            answer,
            Some(format!("You can now delete {}.", me.display()))
        );
        assert!(me.exists());
    }
    // On Linux the running program can simply be deleted.
    assert_eq!(cli::remove_installed_copy(Os::Linux, me, me).unwrap(), None);
    assert!(!me.exists());
    // A folder in the way: reported.
    let dir = w.home.join("a-folder");
    fs::create_dir(&dir).unwrap();
    assert!(cli::remove_installed_copy(Os::Linux, &w.home.join("x"), &dir).is_err());
}

#[test]
fn uninstall_keeps_folders_that_still_hold_other_files() {
    let w = World::new();
    let down = FakeSteam::down();
    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    let note = w.installed().parent().unwrap().join("someone-elses-file");
    fs::write(&note, b"x").unwrap();
    fs::write(w.config().join("also-theirs"), b"x").unwrap();
    cli::uninstall(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    assert!(note.exists());
    assert!(w.config().join("also-theirs").exists());
}

/// A copy installed by a Linux package lives under /usr: install uses it as it is.
#[test]
fn install_from_a_package_uses_the_system_copy_and_its_service() {
    let w = World::new();
    let down = FakeSteam::down();
    let system = PathBuf::from("/usr/bin/steam-update-all");
    let mut runner = FakeRunner::default();
    let out = cli::install(&mut ctx(&w, &down, &mut runner, &system)).unwrap();
    assert_eq!(out[0], "Steam Update All is installed and running.");
    assert!(
        !w.installed().exists(),
        "nothing copied into the home folder"
    );
    let saved = state::load(&w.config()).unwrap().unwrap();
    assert_eq!(saved.installed_exe, system);
    assert!(
        !w.home
            .join(".config/systemd/user/steam-update-all.service")
            .exists(),
        "the package's service is used, not a copy in the home folder"
    );
    assert!(
        runner
            .calls
            .iter()
            .any(|c| c.ends_with("enable steam-update-all.service"))
    );
}

#[test]
fn switching_to_the_package_removes_the_home_copy() {
    let w = World::new();
    let down = FakeSteam::down();
    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    assert!(w.installed().exists());
    let unit = w.home.join(".config/systemd/user/steam-update-all.service");
    assert!(unit.exists());
    let system = PathBuf::from("/usr/bin/steam-update-all");
    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &system)).unwrap();
    assert!(!w.installed().exists(), "old home copy removed");
    assert!(
        !w.installed().parent().unwrap().exists(),
        "its empty folder too"
    );
    assert!(
        !unit.exists(),
        "old service removed so the package's one is used"
    );
    assert!(
        state::load(&w.config()).unwrap().unwrap().created_flag,
        "flag ownership kept"
    );
    // Installing again from the package: nothing else to switch.
    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &system)).unwrap();
}

#[test]
fn uninstall_leaves_the_package_copy_to_the_package_manager() {
    let w = World::new();
    let down = FakeSteam::down();
    let system = PathBuf::from("/usr/bin/steam-update-all");
    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &system)).unwrap();
    let out = cli::uninstall(&mut ctx(&w, &down, &mut FakeRunner::default(), &system)).unwrap();
    assert_eq!(out[0], "Steam Update All is uninstalled.");
    assert_eq!(state::load(&w.config()).unwrap(), None);
    assert_eq!(
        cli::remove_installed_copy(Os::Linux, &w.download, &system).unwrap(),
        None
    );
}

#[test]
fn dialog_questions() {
    assert!(cli::ASK_INSTALL.starts_with("Add an \"Update All\" button"));
    assert!(cli::ASK_INSTALL.ends_with("It runs in the background for your user only."));
    assert_eq!(
        cli::ASK_UNINSTALL,
        "Steam Update All is installed.\n\nUninstall it?"
    );
}

/// Homebrew: run from its stable opt shortcut, keep our own service file pointing there,
/// never copy or delete Homebrew's files. (Homebrew paths are Unix paths.)
#[cfg(unix)]
#[test]
fn install_from_homebrew_uses_its_stable_shortcut() {
    let w = World::new();
    let down = FakeSteam::down();
    // An earlier plain install, to be replaced.
    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    assert!(w.installed().exists());
    let cellar = PathBuf::from(
        "/home/linuxbrew/.linuxbrew/Cellar/steam-update-all/1.1/bin/steam-update-all",
    );
    let opt = PathBuf::from("/home/linuxbrew/.linuxbrew/opt/steam-update-all/bin/steam-update-all");
    let mut runner = FakeRunner::default();
    cli::install(&mut ctx(&w, &down, &mut runner, &cellar)).unwrap();
    assert!(!w.installed().exists(), "the home-folder copy is replaced");
    assert_eq!(
        state::load(&w.config()).unwrap().unwrap().installed_exe,
        opt
    );
    let unit =
        fs::read_to_string(w.home.join(".config/systemd/user/steam-update-all.service")).unwrap();
    assert!(unit.contains(&format!("ExecStart=\"{}\" run", opt.display())));
    let out = cli::uninstall(&mut ctx(&w, &down, &mut FakeRunner::default(), &cellar)).unwrap();
    assert_eq!(out[0], "Steam Update All is uninstalled.");
    assert_eq!(
        cli::remove_installed_copy(Os::Linux, &w.download, &opt).unwrap(),
        None,
        "Homebrew's files are left to brew uninstall"
    );
}

/// Installing a newer download replaces the installed copy (stopping the old helper first),
/// so only one copy, the newest, is ever installed.
#[test]
fn installing_a_newer_version_replaces_the_older_one() {
    let w = World::new();
    let down = FakeSteam::down();
    cli::install(&mut ctx(&w, &down, &mut FakeRunner::default(), &w.download)).unwrap();
    assert_eq!(fs::read(w.installed()).unwrap(), b"binary");
    fs::write(&w.download, b"newer binary").unwrap();
    let mut runner = FakeRunner::default();
    cli::install(&mut ctx(&w, &down, &mut runner, &w.download)).unwrap();
    assert_eq!(fs::read(w.installed()).unwrap(), b"newer binary");
    let folder: Vec<_> = fs::read_dir(w.installed().parent().unwrap())
        .unwrap()
        .collect();
    assert_eq!(folder.len(), 1, "no second copy left behind");
    assert_eq!(
        runner.calls[0],
        "systemctl --user stop steam-update-all.service"
    );
    assert!(
        runner
            .calls
            .last()
            .unwrap()
            .ends_with("restart steam-update-all.service")
    );
}
