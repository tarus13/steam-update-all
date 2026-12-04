//! Steam's debug-port window list (`/json`) and picking Steam's main window from it.

use serde::Deserialize;

/// One entry of the `/json` list.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Target {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(rename = "webSocketDebuggerUrl", default)]
    pub ws_url: Option<String>,
}

/// Title of Steam's main window (the one with the Library and Downloads pages).
pub const MAIN_WINDOW_TITLE: &str = "Steam";

pub fn parse(json: &str) -> Result<Vec<Target>, serde_json::Error> {
    serde_json::from_str(json)
}

/// Steam main windows we can connect to.
pub fn main_windows(targets: &[Target]) -> Vec<&Target> {
    targets
        .iter()
        .filter(|t| t.kind == "page" && t.title == MAIN_WINDOW_TITLE && t.ws_url.is_some())
        .collect()
}

/// Title of Steam's background context, where its interface code (and Big Picture) runs.
pub const BACKGROUND_TITLE: &str = "SharedJSContext";

/// Which of Steam's windows a script goes into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// The desktop main window (the plain desktop button).
    MainWindow,
    /// Steam's background context (the Big Picture button).
    Background,
}

/// Steam's background contexts we can connect to (normally exactly one).
pub fn background_contexts(targets: &[Target]) -> Vec<&Target> {
    targets
        .iter()
        .filter(|t| t.kind == "page" && t.title == BACKGROUND_TITLE && t.ws_url.is_some())
        .collect()
}

/// The windows of `kind`.
pub fn of_kind(targets: &[Target], kind: Kind) -> Vec<&Target> {
    match kind {
        Kind::MainWindow => main_windows(targets),
        Kind::Background => background_contexts(targets),
    }
}
