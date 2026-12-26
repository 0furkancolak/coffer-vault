use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

pub use std::os::unix::fs::symlink;

const ACCESS_BITS: u32 = 0o777;

pub fn permissions_of(path: &Path) -> String {
    format!("{:o}", fs::metadata(path).unwrap().permissions().mode() & ACCESS_BITS)
}

pub fn assert_private(path: &Path) {
    assert_eq!(permissions_of(path), "600");
}

pub fn make_private(path: &Path) {
    fs::set_permissions(path, Permissions::from_mode(0o600)).unwrap();
}

pub fn share_with_everybody(path: &Path) {
    fs::set_permissions(path, Permissions::from_mode(0o644)).unwrap();
}

/// Holds the lock that every command which changes the vault waits for.
pub fn lock_directory(directory: &Path) -> File {
    let lock = File::open(directory).unwrap();
    lock.lock().unwrap();
    lock
}
