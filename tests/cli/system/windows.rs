use std::env;
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;

pub use std::os::windows::fs::symlink_file as symlink;

use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_DELETE_ON_CLOSE, FILE_SHARE_READ};

/// Everybody, whatever the language of the system is.
const EVERYBODY: &str = "*S-1-1-0";

fn icacls(path: &Path, arguments: &[&str]) -> String {
    let output = Command::new("icacls").arg(path).args(arguments).output().unwrap();
    assert!(output.status.success());
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn permissions_of(path: &Path) -> String {
    icacls(path, &[])
}

/// The only rule gives full access to the user who runs the tests.
pub fn assert_private(path: &Path) {
    let rules = permissions_of(path).to_lowercase();
    let user = env::var("USERNAME").unwrap().to_lowercase();
    assert_eq!(rules.matches(":(").count(), 1, "{rules}");
    assert!(rules.contains(&format!("\\{user}:(f)")), "{rules}");
}

pub fn make_private(path: &Path) {
    let rule = format!("{}:F", env::var("USERNAME").unwrap());
    icacls(path, &["/reset"]);
    icacls(path, &["/inheritance:r", "/grant:r", &rule]);
}

pub fn share_with_everybody(path: &Path) {
    icacls(path, &["/grant", &format!("{EVERYBODY}:R")]);
}

/// Holds the lock that every command which changes the vault waits for.
pub fn lock_directory(directory: &Path) -> File {
    let mut options = File::options();
    options.write(true).create(true).truncate(false).share_mode(0).custom_flags(FILE_FLAG_DELETE_ON_CLOSE);
    options.open(directory.join(".coffer-vault.lock")).unwrap()
}

/// While this is open, the file can be read but not replaced.
pub fn keep_from_being_replaced(path: &Path) -> File {
    File::options().read(true).share_mode(FILE_SHARE_READ).open(path).unwrap()
}
