//! The Linux desktop dialog arguments and tool lookup (no dialogs are shown).
#![cfg(unix)]

use std::ffi::OsString;

use steam_update_all::dialogs::*;

#[test]
fn prefers_kde_then_gnome() {
    assert_eq!(
        pick(|p| p == "kdialog" || p == "zenity"),
        Some(Tool::Kdialog)
    );
    assert_eq!(pick(|p| p == "zenity"), Some(Tool::Zenity));
    assert_eq!(pick(|_| false), None);
    assert_eq!(Tool::Kdialog.program(), "kdialog");
    assert_eq!(Tool::Zenity.program(), "zenity");
    assert_eq!(TITLE, "Steam Update All");
}

#[test]
fn message_and_question_arguments() {
    assert_eq!(
        message_args(Tool::Kdialog, "hi", false),
        ["--title", TITLE, "--msgbox", "hi"]
    );
    assert_eq!(
        message_args(Tool::Kdialog, "bad", true),
        ["--title", TITLE, "--error", "bad"]
    );
    assert_eq!(
        message_args(Tool::Zenity, "hi", false),
        ["--info", "--title", TITLE, "--text", "hi"]
    );
    assert_eq!(
        message_args(Tool::Zenity, "bad", true),
        ["--error", "--title", TITLE, "--text", "bad"]
    );
    assert_eq!(
        question_args(Tool::Kdialog, "ok?"),
        ["--title", TITLE, "--yesno", "ok?"]
    );
    assert_eq!(
        question_args(Tool::Zenity, "ok?"),
        ["--question", "--title", TITLE, "--text", "ok?"]
    );
}

#[test]
fn finds_executables_on_the_path() {
    use std::os::unix::fs::PermissionsExt;
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let tool = b.path().join("kdialog");
    std::fs::write(&tool, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    let plain = b.path().join("zenity");
    std::fs::write(&plain, "not executable").unwrap();
    std::fs::set_permissions(&plain, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::create_dir(a.path().join("dir-not-file")).unwrap();
    let path = std::env::join_paths([a.path(), b.path()]).unwrap();
    assert!(on_path("kdialog", Some(&path)));
    assert!(!on_path("zenity", Some(&path)), "not executable");
    assert!(
        !on_path("dir-not-file", Some(&path)),
        "a folder is not a program"
    );
    assert!(!on_path("missing", Some(&path)));
    assert!(!on_path("kdialog", None));
    assert!(!on_path("kdialog", Some(&OsString::new())));
}
