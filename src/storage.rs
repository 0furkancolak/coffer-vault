//! Bounded reads, atomic writes and the lock that serialises edits.

#[cfg(test)]
mod tests;

use std::fs::{self, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail, ensure};
use tempfile::NamedTempFile;

use crate::platform::{self, DirectoryLock};

pub const LOCK_TIMEOUT: Duration = Duration::from_secs(10);
const TEMPORARY_PREFIX: &str = ".coffer-vault-";
const TEMPORARY_SUFFIX: &str = ".tmp";
const LOCK_RETRY_INTERVAL: Duration = Duration::from_millis(50);

/// What to do when the target of a write is already there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Existing {
    /// Fails with "it already exists" followed by the advice.
    Refuse { advice: &'static str },
    /// Keeps the permissions of the replaced file.
    Replace,
}

pub fn read_limited(reader: impl Read, max_bytes: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(max_bytes + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= max_bytes, "larger than the limit of {max_bytes} bytes");
    Ok(bytes)
}

/// Writes a temporary file next to the target and renames it, so the target is always either the
/// old or the new version. Only the owner can read a new file.
pub fn write_atomically(path: &Path, contents: &[u8], existing: Existing) -> Result<()> {
    let target = resolve_link(path);
    let directory = parent_directory(&target);
    write_temporary(directory, contents)
        .and_then(|temporary| move_into_place(temporary, &target, existing))
        .with_context(|| format!("cannot write {}", path.display()))?;
    platform::sync_directory(directory)
        .with_context(|| format!("{} was written but may not survive a power loss", path.display()))
}

fn write_temporary(directory: &Path, contents: &[u8]) -> Result<NamedTempFile> {
    let mut names = tempfile::Builder::new();
    names.prefix(TEMPORARY_PREFIX).suffix(TEMPORARY_SUFFIX);
    let mut temporary = platform::create_temporary(&names, directory)?;
    temporary.write_all(contents)?;
    temporary.as_file().sync_all()?;
    Ok(temporary)
}

/// Whether this program made the file and was stopped before it could rename it.
pub fn is_temporary(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    name.starts_with(TEMPORARY_PREFIX) && name.ends_with(TEMPORARY_SUFFIX)
}

fn move_into_place(temporary: NamedTempFile, target: &Path, existing: Existing) -> Result<()> {
    match existing {
        Existing::Refuse { advice } => {
            temporary.persist_noclobber(target).map_err(|failure| {
                if failure.error.kind() == io::ErrorKind::AlreadyExists {
                    anyhow!("it already exists {advice}")
                } else {
                    failure.error.into()
                }
            })?;
        }
        Existing::Replace => {
            copy_permissions(target, &temporary)?;
            platform::replace(temporary, target)?;
        }
    }
    Ok(())
}

/// Keeps a vault that others may read, such as one in a git checkout, readable after an edit.
fn copy_permissions(target: &Path, temporary: &NamedTempFile) -> io::Result<()> {
    match platform::copy_permissions(target, temporary.as_file()) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        outcome => outcome,
    }
}

/// Renaming over a symbolic link would replace the link instead of the file behind it.
fn resolve_link(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

pub fn parent_directory(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

/// Holds the lock until the returned value is dropped. The directory is locked because every
/// write replaces the vault file itself, and with it any lock on that file.
pub fn lock_directory_of(path: &Path, timeout: Duration) -> Result<DirectoryLock> {
    let target = resolve_link(path);
    let directory = parent_directory(&target);
    let mut lock =
        DirectoryLock::prepare(directory).with_context(|| format!("cannot open {}", directory.display()))?;
    let deadline = Instant::now() + timeout;
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => thread::sleep(LOCK_RETRY_INTERVAL),
            Err(TryLockError::WouldBlock) => {
                bail!("another process kept {} locked for {timeout:?}", directory.display())
            }
            Err(TryLockError::Error(error)) => {
                return Err(error).with_context(|| format!("cannot lock {}", directory.display()));
            }
        }
    }
}
