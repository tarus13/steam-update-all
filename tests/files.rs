//! Steam's debug flag and the helper's state file, on temporary folders.

use steam_update_all::debug_flag::{self, FlagChange};
use steam_update_all::state::{self, State};

#[test]
fn flag_is_created_once_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert_eq!(debug_flag::FLAG_FILE, ".cef-enable-remote-debugging");
    assert_eq!(
        debug_flag::flag_path(root),
        root.join(".cef-enable-remote-debugging")
    );
    assert!(!debug_flag::is_present(root));
    assert_eq!(debug_flag::ensure(root).unwrap(), FlagChange::Created);
    assert!(debug_flag::is_present(root));
    assert_eq!(std::fs::read(debug_flag::flag_path(root)).unwrap(), b"");
    assert_eq!(
        debug_flag::ensure(root).unwrap(),
        FlagChange::AlreadyPresent
    );
    assert!(debug_flag::remove(root).unwrap());
    assert!(!debug_flag::is_present(root));
    assert!(!debug_flag::remove(root).unwrap());
}

#[test]
fn flag_errors_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no-such-steam");
    assert!(debug_flag::ensure(&missing).is_err());
    // A folder where the flag file should be can't be removed as a file.
    std::fs::create_dir(debug_flag::flag_path(dir.path())).unwrap();
    assert!(debug_flag::remove(dir.path()).is_err());
}

fn sample() -> State {
    State {
        steam_root: "/home/u/.local/share/Steam".into(),
        created_flag: true,
        installed_exe: "/home/u/.local/share/steam-update-all/steam-update-all".into(),
    }
}

#[test]
fn state_round_trips_and_deletes() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = dir.path().join("cfg");
    assert_eq!(state::state_path(&cfg), cfg.join("state.json"));
    assert_eq!(state::load(&cfg).unwrap(), None);
    state::save(&cfg, &sample()).unwrap();
    assert_eq!(state::load(&cfg).unwrap(), Some(sample()));
    state::delete(&cfg).unwrap();
    assert_eq!(state::load(&cfg).unwrap(), None);
    state::delete(&cfg).unwrap();
}

#[test]
fn state_errors_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("state.json"), "{not json").unwrap();
    let err = state::load(dir.path()).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);

    std::fs::remove_file(dir.path().join("state.json")).unwrap();
    std::fs::create_dir(dir.path().join("state.json")).unwrap();
    assert!(state::load(dir.path()).is_err());
    assert!(state::delete(dir.path()).is_err());

    let file = dir.path().join("a-file");
    std::fs::write(&file, "").unwrap();
    assert!(state::save(&file, &sample()).is_err());
}
