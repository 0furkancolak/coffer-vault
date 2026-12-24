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
pub fn replace_process(program: &OsString, arguments: &[OsString], variables: &[&Entry]) -> LaunchError {
    let variables = variables.iter().map(|entry| (&entry.name, &entry.value));
    let error = Command::new(program).args(arguments).envs(variables).exec();
    ignore_broken_pipes();
    LaunchError(error)
}

/// `exec` restores the default SIGPIPE action for the command. If the command cannot start, that
/// would kill this process while it reports the error, and the exit code would be lost.
fn ignore_broken_pipes() {
    // SAFETY: SIG_IGN installs no handler, and no other thread is running.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
}
