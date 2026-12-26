//! Starting the command that receives the variables.

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::replace_process;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::replace_process;

use std::io;

const CANNOT_EXECUTE: u8 = 126;
const NOT_FOUND: u8 = 127;

#[derive(Debug)]
pub struct LaunchError(io::Error);

impl LaunchError {
    /// The codes a shell uses for the same failures.
    pub fn exit_code(&self) -> u8 {
        if self.0.kind() == io::ErrorKind::NotFound { NOT_FOUND } else { CANNOT_EXECUTE }
    }
}

impl std::fmt::Display for LaunchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "cannot start command: {}", self.0)
    }
}

impl std::error::Error for LaunchError {}
