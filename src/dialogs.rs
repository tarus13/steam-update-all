//! Linux desktop dialogs, used when the program is started from the app menu (no terminal).
//! Unix only (Windows uses its own message boxes).
//! KDE's `kdialog` is preferred; GNOME's `zenity` is the fallback.

use std::ffi::OsStr;
use std::path::Path;

pub const TITLE: &str = "Steam Update All";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Kdialog,
    Zenity,
}

impl Tool {
    pub fn program(self) -> &'static str {
        match self {
            Tool::Kdialog => "kdialog",
            Tool::Zenity => "zenity",
        }
    }
}

/// The dialog tool to use, given a way to tell whether a program is installed.
pub fn pick(installed: impl Fn(&str) -> bool) -> Option<Tool> {
    [Tool::Kdialog, Tool::Zenity]
        .into_iter()
        .find(|t| installed(t.program()))
}

/// Whether `program` is an executable file in one of the `PATH` folders.
pub fn on_path(program: &str, path: Option<&OsStr>) -> bool {
    path.is_some_and(|p| std::env::split_paths(p).any(|dir| is_executable(&dir.join(program))))
}

fn is_executable(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    file.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Arguments for a message box (`error` picks the error style).
pub fn message_args(tool: Tool, text: &str, error: bool) -> Vec<String> {
    let args: Vec<&str> = match (tool, error) {
        (Tool::Kdialog, false) => vec!["--title", TITLE, "--msgbox", text],
        (Tool::Kdialog, true) => vec!["--title", TITLE, "--error", text],
        (Tool::Zenity, false) => vec!["--info", "--title", TITLE, "--text", text],
        (Tool::Zenity, true) => vec!["--error", "--title", TITLE, "--text", text],
    };
    args.into_iter().map(str::to_owned).collect()
}

/// Arguments for a Yes/No question; the tool exits with 0 for Yes.
pub fn question_args(tool: Tool, text: &str) -> Vec<String> {
    let args: Vec<&str> = match tool {
        Tool::Kdialog => vec!["--title", TITLE, "--yesno", text],
        Tool::Zenity => vec!["--question", "--title", TITLE, "--text", text],
    };
    args.into_iter().map(str::to_owned).collect()
}
