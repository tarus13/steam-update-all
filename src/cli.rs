//! The commands: install, uninstall, status, run.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::autostart::{self, Runner};
use crate::debug_flag::{self, FlagChange};
use crate::devtools::DevTools;
use crate::paths::{self, Env, Os};
use crate::payload;
use crate::state::{self, State};
use crate::targets::{background_contexts, main_windows};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Run,
    Install,
    Uninstall,
    Status,
    Help,
    Version,
    /// Started with no arguments (e.g. double-clicked on Windows).
    Interactive,
}

/// The answer when the program is started with no arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// The user picked something to do.
    Run(Command),
    /// The user said no: just exit.
    Declined,
    /// No way to ask (terminal, or dialogs turned off): show the usage help.
    NotInteractive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageError(pub String);

/// Reads the command line (without the program name).
pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Command, UsageError> {
    match args {
        [] => Ok(Command::Interactive),
        [one] => match one.as_ref() {
            "run" => Ok(Command::Run),
            "install" => Ok(Command::Install),
            "uninstall" => Ok(Command::Uninstall),
            "status" => Ok(Command::Status),
            "help" | "--help" | "-h" => Ok(Command::Help),
            "version" | "--version" | "-V" => Ok(Command::Version),
            other => Err(UsageError(format!("unknown command: {other}"))),
        },
        _ => Err(UsageError("expected exactly one command".to_owned())),
    }
}

/// Question when started with no arguments and not yet installed (dialogs).
pub const ASK_INSTALL: &str = "Add an \"Update All\" button to Steam's Downloads page?\n\n\
It runs in the background for your user only.";
/// Question when started with no arguments and already installed (dialogs).
pub const ASK_UNINSTALL: &str = "Steam Update All is installed.\n\nUninstall it?";

pub const HELP: &str = "\
Steam Update All: an \"Update All\" button on Steam's Downloads page.

Usage: steam-update-all <command>

  install    set it up for this user and start it
  uninstall  remove everything install did
  status     show what is installed and whether Steam can be reached
  run        the background helper itself (started automatically)
";

#[derive(Debug)]
pub struct CommandError(pub String);

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<io::Error> for CommandError {
    fn from(e: io::Error) -> Self {
        CommandError(e.to_string())
    }
}

/// Everything the commands touch, so tests can swap in fakes.
pub struct Context<'a, D: DevTools, R: Runner> {
    pub os: Os,
    pub env: Env,
    pub devtools: &'a D,
    pub runner: &'a mut R,
    pub current_exe: PathBuf,
    pub is_steam: &'a dyn Fn(&Path) -> bool,
}

impl<D: DevTools, R: Runner> Context<'_, D, R> {
    fn config_dir(&self) -> Result<PathBuf, CommandError> {
        paths::config_dir(self.os, &self.env)
            .ok_or_else(|| CommandError("Couldn't find your settings folder.".to_owned()))
    }

    fn steam_root(&self) -> Result<PathBuf, CommandError> {
        paths::find_steam_root(self.os, &self.env, self.is_steam).ok_or_else(|| {
            CommandError("Couldn't find Steam. Is it installed for this user?".to_owned())
        })
    }

    fn installed_exe(&self) -> Result<PathBuf, CommandError> {
        paths::install_dir(self.os, &self.env)
            .map(|d| d.join(paths::exe_name(self.os)))
            .ok_or_else(|| CommandError("Couldn't find a folder to install into.".to_owned()))
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Puts the program where it runs from and returns that path. A copy installed by a package
/// manager (a Linux package, or Homebrew via its stable `opt` shortcut) stays where it is and
/// replaces an earlier copy in the home folder; otherwise the running program is copied into
/// the user's program folder.
fn place_program<D: DevTools, R: Runner>(
    ctx: &Context<D, R>,
    previous: Option<&State>,
) -> Result<PathBuf, CommandError> {
    if ctx.os == Os::Linux
        && let Some(exe) = paths::managed_run_path(&ctx.current_exe)
    {
        if let Some(old) = previous.map(|p| &p.installed_exe)
            && *old != exe
        {
            remove_installed_copy(ctx.os, &ctx.current_exe, old)?;
            if let Some(dir) = old.parent() {
                let _ = fs::remove_dir(dir);
            }
        }
        return Ok(exe);
    }
    let exe = ctx.installed_exe()?;
    if !same_file(&ctx.current_exe, &exe) {
        if let Some(dir) = exe.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::copy(&ctx.current_exe, &exe)?;
    }
    Ok(exe)
}

/// Sets everything up. Returns messages for the user.
pub fn install<D: DevTools, R: Runner>(
    ctx: &mut Context<D, R>,
) -> Result<Vec<String>, CommandError> {
    let root = ctx.steam_root()?;
    let config = ctx.config_dir()?;
    let previous = state::load(&config)?;
    autostart::stop(ctx.os, ctx.runner);
    let exe = place_program(ctx, previous.as_ref())?;

    let change = debug_flag::ensure(&root)?;
    let created_before = previous.is_some_and(|p| p.created_flag && p.steam_root == root);
    state::save(
        &config,
        &State {
            steam_root: root.clone(),
            created_flag: change == FlagChange::Created || created_before,
            installed_exe: exe.clone(),
        },
    )?;
    autostart::install(ctx.os, &ctx.env, &exe, ctx.runner)?;

    let mut out = vec!["Steam Update All is installed and running.".to_owned()];
    if change == FlagChange::Created {
        out.push(
            "Restart Steam once (Steam menu > Exit, then open Steam again) so the button can appear."
                .to_owned(),
        );
    }
    out.push("The Update All button is on Steam's Downloads page, above \"Up Next\".".to_owned());
    Ok(out)
}

/// Removes the buttons from Steam's open windows and background context. Returns how many
/// had one.
pub fn remove_live_buttons(devtools: &impl DevTools) -> usize {
    let Ok(targets) = devtools.list_targets() else {
        return 0;
    };
    main_windows(&targets)
        .into_iter()
        .chain(background_contexts(&targets))
        .filter_map(|t| t.ws_url.as_deref())
        .filter(|ws| devtools.evaluate(ws, payload::REMOVE_EXPRESSION).as_deref() == Ok("removed"))
        .count()
}

/// Removes Steam's debug flag only if install created it. Returns a message, if any.
fn undo_flag(saved: Option<&State>) -> io::Result<Option<String>> {
    let Some(s) = saved else {
        return Ok(None);
    };
    if s.created_flag {
        debug_flag::remove(&s.steam_root)?;
        return Ok(Some(
            "Removed Steam's debug flag; Steam closes its debug port the next time it starts."
                .to_owned(),
        ));
    }
    Ok(debug_flag::is_present(&s.steam_root).then(|| {
        "Left Steam's debug flag in place: it was there before (Decky Loader uses it too)."
            .to_owned()
    }))
}

/// Deletes the installed copy of the helper (unless it is the program running right now).
pub fn remove_installed_copy(os: Os, current_exe: &Path, exe: &Path) -> io::Result<Option<String>> {
    // A package manager's copy (pacman/pamac, Homebrew) is removed by that package manager.
    if paths::is_managed_copy(exe) {
        return Ok(None);
    }
    // Windows can't delete the running program (Linux can): move it out of the way instead.
    if os == Os::Windows && same_file(current_exe, exe) {
        return Ok(autostart::move_running_exe_away(exe)
            .err()
            .map(|_| format!("You can now delete {}.", exe.display())));
    }
    match fs::remove_file(exe) {
        Ok(()) => Ok(None),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Undoes [`install`]. Returns messages for the user.
pub fn uninstall<D: DevTools, R: Runner>(
    ctx: &mut Context<D, R>,
) -> Result<Vec<String>, CommandError> {
    let config = ctx.config_dir()?;
    let saved = state::load(&config)?;
    autostart::uninstall(ctx.os, &ctx.env, ctx.runner)?;
    remove_live_buttons(ctx.devtools);

    let mut out = vec!["Steam Update All is uninstalled.".to_owned()];
    out.extend(undo_flag(saved.as_ref())?);
    let exe = match saved {
        Some(s) => s.installed_exe,
        None => ctx.installed_exe()?,
    };
    out.extend(remove_installed_copy(ctx.os, &ctx.current_exe, &exe)?);
    state::delete(&config)?;
    // Remove our now-empty folders (remove_dir leaves a folder that still has files in it).
    let _ = fs::remove_dir(&config);
    if let Some(dir) = exe.parent() {
        let _ = fs::remove_dir(dir);
    }
    Ok(out)
}

fn yes_no(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// A short report of the current setup.
pub fn status<D: DevTools, R: Runner>(
    ctx: &mut Context<D, R>,
) -> Result<Vec<String>, CommandError> {
    let root = paths::find_steam_root(ctx.os, &ctx.env, ctx.is_steam);
    let config = ctx.config_dir()?;
    let saved = state::load(&config)?;
    let reachable = ctx.devtools.list_targets();
    let windows = reachable
        .as_ref()
        .map(|t| main_windows(t).len())
        .unwrap_or(0);
    Ok(vec![
        format!(
            "Steam folder:        {}",
            root.as_ref()
                .map_or("not found".to_owned(), |r| r.display().to_string())
        ),
        format!(
            "Steam debug flag:    {}",
            yes_no(root.as_deref().is_some_and(debug_flag::is_present))
        ),
        format!("Installed:           {}", yes_no(saved.is_some())),
        format!(
            "Starts at login:     {}",
            yes_no(autostart::is_installed(ctx.os, &ctx.env))
        ),
        format!("Steam reachable:     {}", yes_no(reachable.is_ok())),
        format!("Steam main windows:  {windows}"),
        format!(
            "Button version:      {}",
            payload::version_of(payload::BUTTON_JS)
        ),
    ])
}
