//! The helper putting Steam's debug flag back, on temporary folders.

use std::fs;
use std::time::{Duration, Instant};

use steam_update_all::debug_flag;
use steam_update_all::state::{self, State};
use steam_update_all::upkeep::{EVERY, Upkeep, restore_flag};

fn setup(created_flag: bool) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let steam = dir.path().join("Steam");
    fs::create_dir_all(steam.join("steamapps")).unwrap();
    let config = dir.path().join("config");
    state::save(
        &config,
        &State {
            steam_root: steam.clone(),
            created_flag,
            installed_exe: dir.path().join("exe"),
        },
    )
    .unwrap();
    (dir, steam, config)
}

#[test]
fn puts_a_missing_flag_back_and_takes_ownership() {
    let (_d, steam, config) = setup(false);
    let message = restore_flag(&config).unwrap().unwrap();
    assert!(message.starts_with("Steam's debug flag was missing; put it back in"));
    assert!(message.contains(&steam.display().to_string()));
    assert!(debug_flag::is_present(&steam));
    assert!(state::load(&config).unwrap().unwrap().created_flag);
    // Already there: nothing to do.
    assert_eq!(restore_flag(&config).unwrap(), None);
}

#[test]
fn keeps_ownership_as_it_was_when_already_ours() {
    let (_d, steam, config) = setup(true);
    assert!(restore_flag(&config).unwrap().is_some());
    assert!(debug_flag::is_present(&steam));
    assert!(state::load(&config).unwrap().unwrap().created_flag);
}

#[test]
fn does_nothing_when_not_installed_or_steam_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(restore_flag(dir.path()).unwrap(), None);
    let (_d, steam, config) = setup(false);
    fs::remove_dir_all(&steam).unwrap();
    assert_eq!(restore_flag(&config).unwrap(), None);
    assert!(!steam.exists(), "never recreates a removed Steam folder");
}

#[test]
fn reports_errors() {
    let (_d, steam, config) = setup(false);
    // An unreadable settings file is reported, and nothing is touched.
    fs::write(state::state_path(&config), "{broken").unwrap();
    assert!(restore_flag(&config).is_err());
    assert!(!debug_flag::is_present(&steam));
}

#[test]
fn checks_at_most_once_per_interval_and_logs_what_happened() {
    let (_d, steam, config) = setup(false);
    let mut up = Upkeep::new(Some(config.clone()), Duration::from_secs(60));
    let t0 = Instant::now();
    assert!(
        up.tick(t0)
            .unwrap()
            .starts_with("Steam's debug flag was missing")
    );
    debug_flag::remove(&steam).unwrap();
    assert_eq!(up.tick(t0 + Duration::from_secs(59)), None, "not due yet");
    assert!(!debug_flag::is_present(&steam));
    assert!(up.tick(t0 + Duration::from_secs(60)).is_some());
    assert!(debug_flag::is_present(&steam));
    assert_eq!(
        up.tick(t0 + Duration::from_secs(120)),
        None,
        "due, but nothing to do"
    );

    fs::write(state::state_path(&config), "{broken").unwrap();
    let line = up.tick(t0 + Duration::from_secs(180)).unwrap();
    assert!(line.starts_with("could not restore Steam's debug flag: "));
    assert_eq!(EVERY, Duration::from_secs(60));
}

#[test]
fn without_a_settings_folder_it_never_does_anything() {
    let mut up = Upkeep::new(None, Duration::ZERO);
    assert_eq!(up.tick(Instant::now()), None);
}

#[test]
fn notices_when_an_upgrade_replaced_the_program() {
    use steam_update_all::upkeep::{RESTART_EXIT, is_replaced_link, program_was_replaced};
    assert!(is_replaced_link("/usr/bin/steam-update-all (deleted)"));
    assert!(!is_replaced_link("/usr/bin/steam-update-all"));
    assert!(!is_replaced_link(
        "/usr/bin/steam-update-all (deleted) extra"
    ));
    // This test program itself has not been replaced.
    assert!(!program_was_replaced());
    assert_eq!(RESTART_EXIT, 75);
}
