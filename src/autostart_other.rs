//! Stand-ins so non-Windows builds compile; never called there.
use std::io;
use std::path::Path;

fn unsupported() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "Windows autostart on a non-Windows build",
    )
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

pub fn move_running_exe_away(_exe: &Path) -> io::Result<()> {
    Err(unsupported())
}
