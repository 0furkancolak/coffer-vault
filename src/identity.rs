//! The private key file and public keys.

#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use age::pq::{Identity, Recipient};
use age::secrecy::ExposeSecret;
use anyhow::{Context, Result, anyhow, bail, ensure};

use crate::storage::{self, Existing};

const DEFAULT_LOCATION: &str = ".config/coffer-vault/identity.txt";
const KEY_KEPT: &str = "and was not changed; it holds your current private key";
const MAX_IDENTITY_FILE_BYTES: u64 = 64 * 1024;
const GROUP_AND_OTHERS: u32 = 0o077;

pub fn default_path() -> Result<PathBuf> {
    let home = std::env::home_dir().context("home directory is unknown, use --identity")?;
    Ok(home.join(DEFAULT_LOCATION))
}

/// Writes a new private key and returns its public key. An existing file is never replaced,
/// because losing a key means losing every vault encrypted to it.
pub fn create(path: &Path) -> Result<Recipient> {
    let identity = Identity::generate();
    let recipient = identity.to_public();
    let contents = format!("# public key: {recipient}\n{}\n", identity.to_string().expose_secret());

    let directory = storage::parent_directory(path);
    fs::create_dir_all(directory).with_context(|| format!("cannot create {}", directory.display()))?;
    storage::write_atomically(path, contents.as_bytes(), Existing::Refuse { advice: KEY_KEPT })?;
    Ok(recipient)
}

pub fn load(path: &Path) -> Result<Identity> {
    let file = File::open(path)
        .with_context(|| format!("cannot open private key {} (see 'coffer-vault init')", path.display()))?;
    let mode = file.metadata()?.permissions().mode();
    ensure!(
        mode & GROUP_AND_OTHERS == 0,
        "private key {} is accessible to other users, run: chmod 600",
        path.display()
    );
    let bytes = storage::read_limited(file, MAX_IDENTITY_FILE_BYTES)
        .with_context(|| format!("cannot read private key {}", path.display()))?;
    parse_identity(&bytes).with_context(|| format!("private key {} is not usable", path.display()))
}

/// Errors give the position and not the text, in case a private key was passed by mistake.
pub fn parse_recipients(public_keys: &[String]) -> Result<Vec<Recipient>> {
    public_keys
        .iter()
        .enumerate()
        .map(|(index, key)| {
            key.trim()
                .parse()
                .map_err(|reason| anyhow!("recipient {} is not an age1pq public key: {reason}", index + 1))
        })
        .collect()
}

fn parse_identity(bytes: &[u8]) -> Result<Identity> {
    let text = std::str::from_utf8(bytes).context("not a text file")?;
    let mut keys = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#'));
    match (keys.next(), keys.next()) {
        (Some(key), None) => key.parse().map_err(|reason| anyhow!("not an AGE-SECRET-KEY-PQ key: {reason}")),
        (None, _) => bail!("it contains no key"),
        (Some(_), Some(_)) => bail!("it contains more than one key"),
    }
}
