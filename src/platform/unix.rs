use std::fs::{self, File, TryLockError};
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use tempfile::{Builder, NamedTempFile};

/// What the user can run when `is_private` says no.
pub const MAKE_PRIVATE: &str = "chmod 600";
const GROUP_AND_OTHERS: u32 = 0o077;

pub fn is_private(file: &File) -> io::Result<bool> {
    Ok(file.metadata()?.permissions().mode() & GROUP_AND_OTHERS == 0)
}

/// Creates a file with mode 0600.
pub fn create_temporary(builder: &Builder, directory: &Path) -> io::Result<NamedTempFile> {
    builder.tempfile_in(directory)
}

pub fn copy_permissions(from: &Path, to: &File) -> io::Result<()> {
    to.set_permissions(fs::metadata(from)?.permissions())
}

/// Puts the file in the place of another one in a single step.
pub fn replace(temporary: NamedTempFile, target: &Path) -> io::Result<()> {
    temporary.persist(target).map(drop).map_err(|failure| failure.error)
}

pub fn sync_directory(directory: &Path) -> io::Result<()> {
    File::open(directory)?.sync_all()
}

pub fn is_same_file(first: &Path, second: &Path) -> bool {
    match (fs::metadata(first), fs::metadata(second)) {
        (Ok(first), Ok(second)) => (first.dev(), first.ino()) == (second.dev(), second.ino()),
        _ => false,
    }
}

/// A lock on the directory itself. It ends when this is dropped.
pub struct DirectoryLock {
    directory: File,
}

impl DirectoryLock {
    pub fn prepare(directory: &Path) -> io::Result<Self> {
        Ok(Self { directory: File::open(directory)? })
    }

    pub fn try_lock(&mut self) -> Result<(), TryLockError> {
        self.directory.try_lock()
    }
}
