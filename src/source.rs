//! The plaintext file given to `encrypt`: reading it and deleting it safely.
//!
//! An error about a path that does not exist leaves the path out, because it may be a secret
//! typed in the wrong place (`encrypt TOKEN=hunter2`).

#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use anyhow::{Context, Result, ensure};

use crate::storage;
use crate::vault::MAX_PLAINTEXT_BYTES;

pub fn read(path: &Path) -> Result<Vec<u8>> {
    let file = File::open(path).context("cannot open the source file")?;
    storage::read_limited(file, MAX_PLAINTEXT_BYTES).context("cannot read the source file")
}

pub fn is_same_file(first: &Path, second: &Path) -> bool {
    match (fs::metadata(first), fs::metadata(second)) {
        (Ok(first), Ok(second)) => (first.dev(), first.ino()) == (second.dev(), second.ino()),
        _ => false,
    }
}

/// Deleting a link would leave the plaintext behind it, and a pipe or device must not be deleted.
pub fn ensure_removable(path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path).context("cannot open the source file")?;
    ensure!(
        metadata.is_file(),
        "{} is not a regular file and will not be deleted, use --keep-source",
        path.display()
    );
    Ok(())
}

/// Deletes the file only if it still holds what was encrypted.
pub fn remove_unchanged(path: &Path, encrypted: &[u8]) -> Result<()> {
    let current = read(path).context("the vault was written but the plaintext was not deleted")?;
    ensure!(
        current == encrypted,
        "{} changed during encryption and was not deleted; the vault holds the earlier version, \
         run encrypt --force to include the change",
        path.display()
    );
    fs::remove_file(path).with_context(|| format!("cannot delete plaintext {}", path.display()))
}
