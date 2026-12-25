//! Read-only questions to the git command.

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// `None` means that git is not installed.
fn ask(arguments: &[&OsStr]) -> Option<Output> {
    let mut command = Command::new("git");
    // A repository can name a program here, which git would start.
    command.args(["-c", "core.fsmonitor=false"]).args(arguments);
    command.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()
}

pub fn is_in_work_tree() -> bool {
    let arguments = ["rev-parse", "--is-inside-work-tree"].map(OsStr::new);
    ask(&arguments).is_some_and(|output| output.stdout.starts_with(b"true"))
}

/// Tracked files of the current directory that match one of the patterns.
pub fn tracked_files(patterns: &[&str]) -> Vec<String> {
    let mut arguments = ["ls-files", "-z", "--"].map(OsStr::new).to_vec();
    arguments.extend(patterns.iter().map(OsStr::new));
    let Some(output) = ask(&arguments) else { return Vec::new() };
    let names = output.stdout.split(|&byte| byte == 0).filter(|name| !name.is_empty());
    names.map(|name| String::from_utf8_lossy(name).into_owned()).collect()
}

/// Whether an ignore rule covers the path, even if the file is tracked or absent.
pub fn is_ignored(path: &Path) -> bool {
    let options = ["check-ignore", "--quiet", "--no-index", "--"].map(OsStr::new);
    ask(&[&options[..], &[path.as_os_str()]].concat()).is_some_and(|output| output.status.success())
}

pub fn is_in_history(path: &Path) -> bool {
    let options = ["log", "--all", "--max-count=1", "--format=%h", "--"].map(OsStr::new);
    ask(&[&options[..], &[path.as_os_str()]].concat()).is_some_and(|output| !output.stdout.is_empty())
}
