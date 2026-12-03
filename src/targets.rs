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
