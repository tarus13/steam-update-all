//! Terminal output (Linux and other non-Windows systems).

use std::process::ExitCode;
use steam_update_all::cli::Choice;

pub fn show(text: &str) -> ExitCode {
    println!("{text}");
    ExitCode::SUCCESS
}

pub fn fail(text: &str) -> ExitCode {
    eprintln!("{text}");
    ExitCode::FAILURE
}

/// On Linux, running with no arguments just shows the help.
pub fn choose_interactive() -> Choice {
    Choice::NotInteractive
}
