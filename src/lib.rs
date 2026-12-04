//! Steam Update All: puts an "Update All" button on Steam's Downloads page.
//!
//! The helper never touches Steam's files (apart from Steam's documented debug-flag file,
//! and only if the user installs) and never talks to anything but Steam on this computer.

pub mod autostart;
pub mod cli;
pub mod debug_flag;
pub mod devtools;
#[cfg(unix)]
pub mod dialogs;
pub mod injector;
pub mod paths;
pub mod payload;
pub mod state;
pub mod targets;
pub mod upkeep;
