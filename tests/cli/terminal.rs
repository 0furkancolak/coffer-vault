//! Runs a command on a pseudo terminal, because passphrases are only read from one.

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

use std::process::ExitStatus;

pub struct Session {
    pub status: ExitStatus,
    /// Everything the terminal showed, including stderr.
    pub screen: String,
    pub stdout: String,
}
