use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::process::Command;

use super::LaunchError;

/// Turns this process into the command, so signals, exit status and terminal need no forwarding
/// and no parent holding the values stays behind. Returns only if the command cannot start.
pub fn replace_process(
    program: &OsString,
    arguments: &[OsString],
    variables: BTreeMap<String, String>,
) -> LaunchError {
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
