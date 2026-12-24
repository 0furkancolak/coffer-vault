//! Bounded reads, atomic writes and the lock that serialises edits.

#[cfg(test)]
mod tests;

use std::fs::{self, File, TryLockError};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use tempfile::NamedTempFile;

pub const LOCK_TIMEOUT: Duration = Duration::from_secs(10);
const LOCK_RETRY_INTERVAL: Duration = Duration::from_millis(50);

/// What to do when the target of a write is already there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Existing {
    Refuse,
    Replace,
}

pub fn read_limited(reader: impl Read, max_bytes: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(max_bytes + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= max_bytes, "larger than the limit of {max_bytes} bytes");
    Ok(bytes)
}

pub fn read_file_limited(path: &Path, max_bytes: u64) -> Result<Vec<u8>> {
    File::open(path)
        .map_err(anyhow::Error::from)
        .and_then(|file| read_limited(file, max_bytes))
        .with_context(|| format!("cannot read {}", path.display()))
}

/// Writes a temporary file next to the target and renames it, so the target is always either the
/// old or the new version. The result has mode 0600.
pub fn write_atomically(path: &Path, contents: &[u8], existing: Existing) -> Result<()> {
    let target = resolve_link(path);
    let directory = parent_directory(&target);
    write_temporary(directory, contents)
        .and_then(|temporary| move_into_place(temporary, &target, existing))
        .with_context(|| format!("cannot write {}", path.display()))?;
    File::open(directory)
        .and_then(|directory| directory.sync_all())
        .with_context(|| format!("{} was written but may not survive a power loss", path.display()))
}

fn write_temporary(directory: &Path, contents: &[u8]) -> Result<NamedTempFile> {
    let mut temporary =
        tempfile::Builder::new().prefix(".coffer-vault-").suffix(".tmp").tempfile_in(directory)?;
    temporary.write_all(contents)?;
    temporary.as_file().sync_all()?;
    Ok(temporary)
}

fn move_into_place(temporary: NamedTempFile, target: &Path, existing: Existing) -> Result<()> {
    match existing {
        Existing::Refuse => temporary.persist_noclobber(target)?,
        Existing::Replace => temporary.persist(target)?,
    };
    Ok(())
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

/// Holds the lock until the returned handle is dropped. The directory is locked because every
/// write replaces the vault file itself, and with it any lock on that file.
pub fn lock_directory_of(path: &Path, timeout: Duration) -> Result<File> {
    let target = resolve_link(path);
    let directory = parent_directory(&target);
    let handle = File::open(directory).with_context(|| format!("cannot open {}", directory.display()))?;
    let deadline = Instant::now() + timeout;
    loop {
        match handle.try_lock() {
            Ok(()) => return Ok(handle),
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
