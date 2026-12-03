//! Starting the helper automatically at login.
//!
//! Linux: a systemd user service. Windows: the per-user "Run" registry key.
//! Neither needs administrator rights.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::paths::{Env, Os};

pub const SERVICE_NAME: &str = "steam-update-all.service";
/// Windows: value name under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub const RUN_VALUE: &str = "SteamUpdateAll";

/// Runs external programs (systemctl, taskkill). Mocked in tests.
pub trait Runner {
    fn run(&mut self, program: &str, args: &[&str]) -> io::Result<()>;
}

/// Runs programs for real, failing if they exit unsuccessfully.
pub struct SystemRunner;

impl Runner for SystemRunner {
    fn run(&mut self, program: &str, args: &[&str]) -> io::Result<()> {
        let status = Command::new(program).args(args).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("{program} {} failed: {status}", args.join(" "))))
        }
    }
}

/// The systemd user unit that runs `exe run`.
pub fn systemd_unit(exe: &Path) -> String {
    format!(
        "[Unit]\n\
         Description=Steam Update All (adds an Update All button to Steam's Downloads page)\n\
         After=graphical-session.target\n\
         PartOf=graphical-session.target\n\
         \n\
         [Service]\n\
         ExecStart=\"{}\" run\n\
         Restart=on-failure\n\
         RestartSec=10\n\
         Nice=10\n\
         \n\
         [Install]\n\
         WantedBy=graphical-session.target\n",
        exe.display()
    )
}

pub fn unit_path(env: &Env) -> Option<PathBuf> {
    env.config_home()
        .map(|c| c.join("systemd").join("user").join(SERVICE_NAME))
}

/// The command line stored in Windows' Run key.
pub fn run_command(exe: &Path) -> String {
    format!("\"{}\" run", exe.display())
}

fn missing_home() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "no home/config folder found")
}

/// Stops a running helper (before replacing or removing it). Never fails.
pub fn stop(os: Os, runner: &mut impl Runner) {
    match os {
        Os::Linux => {
            let _ = runner.run("systemctl", &["--user", "stop", SERVICE_NAME]);
        }
        Os::Windows => {
            let pid = format!("PID ne {}", std::process::id());
            let _ = runner.run(
                "taskkill",
                &["/F", "/IM", crate::paths::exe_name(os), "/FI", &pid],
            );
        }
    }
}

/// Registers `exe` to start at login and starts it now.
pub fn install(os: Os, env: &Env, exe: &Path, runner: &mut impl Runner) -> io::Result<()> {
    match os {
        Os::Linux => {
            let unit = unit_path(env).ok_or_else(missing_home)?;
            if let Some(dir) = unit.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(&unit, systemd_unit(exe))?;
            runner.run("systemctl", &["--user", "daemon-reload"])?;
            runner.run("systemctl", &["--user", "enable", SERVICE_NAME])?;
            runner.run("systemctl", &["--user", "restart", SERVICE_NAME])
        }
        Os::Windows => windows::install(exe),
    }
}

/// Undoes [`install`]: stops the helper and removes the login entry.
pub fn uninstall(os: Os, env: &Env, runner: &mut impl Runner) -> io::Result<()> {
    stop(os, runner);
    match os {
        Os::Linux => {
            let _ = runner.run("systemctl", &["--user", "disable", SERVICE_NAME]);
            if let Some(unit) = unit_path(env) {
                match fs::remove_file(unit) {
                    Ok(()) => {}
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
            }
            runner.run("systemctl", &["--user", "daemon-reload"])
        }
        Os::Windows => windows::uninstall(),
    }
}

/// Whether the login entry exists.
pub fn is_installed(os: Os, env: &Env) -> bool {
    match os {
        Os::Linux => unit_path(env).is_some_and(|u| u.exists()),
        Os::Windows => windows::is_installed(),
    }
}

#[cfg(windows)]
mod windows {
    use super::{RUN_VALUE, run_command};
    use std::io;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn install(exe: &Path) -> io::Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
        key.set_value(RUN_VALUE, &run_command(exe))?;
        Command::new(exe)
            .arg("run")
            .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
    }

    pub fn uninstall() -> io::Result<()> {
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)?;
        match key.delete_value(RUN_VALUE) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }

    pub fn is_installed() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN_KEY, KEY_READ)
            .and_then(|k| k.get_value::<String, _>(RUN_VALUE))
            .is_ok()
    }
}

#[cfg(not(windows))]
mod windows {
    //! Stand-ins so the Linux build compiles; never called on Linux.
    use std::io;
    use std::path::Path;

    fn unsupported() -> io::Error {
        io::Error::new(io::ErrorKind::Unsupported, "Windows autostart on a non-Windows build")
    }

    pub fn install(_exe: &Path) -> io::Result<()> {
        Err(unsupported())
    }

    pub fn uninstall() -> io::Result<()> {
        Err(unsupported())
    }

    pub fn is_installed() -> bool {
        false
    }
}
