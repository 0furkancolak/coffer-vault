//! Starting the command that receives the variables.

use std::ffi::OsString;
use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;

use crate::dotenv::Entry;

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

/// Turns this process into the command, so signals, exit status and terminal need no forwarding
/// and no parent holding the values stays behind. Returns only if the command cannot start.
pub fn replace_process(program: &OsString, arguments: &[OsString], variables: &[Entry]) -> LaunchError {
    let variables = variables.iter().map(|entry| (&entry.name, &entry.value));
    LaunchError(Command::new(program).args(arguments).envs(variables).exec())
}
