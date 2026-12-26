mod access;
mod clearing;

use std::fs::{self, File, TryLockError};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use tempfile::{Builder, NamedTempFile};
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, GENERIC_READ, GENERIC_WRITE,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_DELETE_ON_CLOSE};

pub use access::{copy_permissions, is_private};
pub use clearing::ClearingAllocator;

/// What the user can run when `is_private` says no.
pub const MAKE_PRIVATE: &str = r#"icacls FILE /inheritance:r /grant:r "%USERNAME%:F" in the Command Prompt"#;
const LOCK_NAME: &str = ".coffer-vault.lock";
const SHARED_WITH_NOBODY: u32 = 0;

/// Creates a file that only the current user can open.
pub fn create_temporary(builder: &Builder, directory: &Path) -> io::Result<NamedTempFile> {
    builder.make_in(directory, access::create_private_file)
}

/// Puts the file in the place of another one in a single step. Unlike `persist`, the standard
/// library also manages that while another process, such as `list`, reads the old file.
pub fn replace(temporary: NamedTempFile, target: &Path) -> io::Result<()> {
    fs::rename(temporary.into_temp_path(), target)
}

pub fn sync_directory(directory: &Path) -> io::Result<()> {
    // Windows opens a directory only with this flag, and flushes it only with write access.
    let mut options = File::options();
    options.access_mode(GENERIC_READ | GENERIC_WRITE).custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
    options.open(directory)?.sync_all()
}

pub fn is_same_file(first: &Path, second: &Path) -> bool {
    same_file::is_same_file(first, second).unwrap_or(false)
}

/// Windows cannot lock a directory, so a file that nobody else can open stands for it. The system
/// deletes the file with its last handle, even if the program is killed.
pub struct DirectoryLock {
    path: PathBuf,
    held: Option<File>,
}

impl DirectoryLock {
    pub fn prepare(directory: &Path) -> io::Result<Self> {
        directory.metadata()?;
        Ok(Self { path: directory.join(LOCK_NAME), held: None })
    }

    pub fn try_lock(&mut self) -> Result<(), TryLockError> {
        let mut options = File::options();
        options.write(true).create(true).truncate(false);
        options.share_mode(SHARED_WITH_NOBODY).custom_flags(FILE_FLAG_DELETE_ON_CLOSE);
        match options.open(&self.path) {
            Ok(file) => {
                self.held = Some(file);
                Ok(())
            }
            Err(error) if self.is_busy(&error) => Err(TryLockError::WouldBlock),
            Err(error) => Err(TryLockError::Error(error)),
        }
    }

    /// For a moment after its last handle was closed, a file is still there but refuses access.
    fn is_busy(&self, error: &io::Error) -> bool {
        let code = error.raw_os_error().map(i32::cast_unsigned);
        let is_vanishing = code == Some(ERROR_ACCESS_DENIED) && self.path.symlink_metadata().is_err();
        code == Some(ERROR_SHARING_VIOLATION) || is_vanishing
    }
}

#[cfg(test)]
mod tests;
