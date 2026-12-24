//! The private key file and public keys.

mod lock;
#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use age::pq::{Identity, Recipient};
use age::secrecy::ExposeSecret;
use anyhow::{Context, Result, anyhow, bail, ensure};

use crate::prompt;
use crate::storage::{self, Existing};

const DEFAULT_LOCATION: &str = ".config/coffer-vault/identity.txt";
const KEY_KEPT: &str = "and was not changed; it holds your current private key";
const MAX_IDENTITY_FILE_BYTES: u64 = 64 * 1024;
const GROUP_AND_OTHERS: u32 = 0o077;

pub fn default_path() -> Result<PathBuf> {
    let home = std::env::home_dir().context("home directory is unknown, use --identity")?;
    Ok(home.join(DEFAULT_LOCATION))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    None,
    Passphrase,
}

/// Writes a new private key and returns its public key. An existing file is never replaced,
/// because losing a key means losing every vault encrypted to it.
pub fn create(path: &Path, protection: Protection) -> Result<Recipient> {
    let identity = Identity::generate();
    let recipient = identity.to_public();
    let text = format!("# public key: {recipient}\n{}\n", identity.to_string().expose_secret());
    let contents = match protection {
        Protection::None => text.into_bytes(),
        Protection::Passphrase => lock::lock(text.as_bytes(), &prompt::new_passphrase()?)?,
    };

    let directory = storage::parent_directory(path);
    fs::create_dir_all(directory).with_context(|| format!("cannot create {}", directory.display()))?;
    storage::write_atomically(path, &contents, Existing::Refuse { advice: KEY_KEPT })?;
    Ok(recipient)
}

/// Sets or changes the passphrase of an existing private key.
pub fn protect(path: &Path) -> Result<()> {
    let text = read_unlocked(path)?;
    parse_file(path, &text)?;
    let locked = lock::lock(&text, &prompt::new_passphrase()?)?;
    storage::write_atomically(path, &locked, Existing::Replace)
}

pub fn load(path: &Path) -> Result<Identity> {
    parse_file(path, &read_unlocked(path)?)
}

/// Asks for the passphrase if the file has one.
fn read_unlocked(path: &Path) -> Result<Vec<u8>> {
    let contents = read_private_file(path)?;
    if !lock::is_locked(&contents) {
        return Ok(contents);
    }
    lock::unlock(&contents, &prompt::current_passphrase()?)
        .with_context(|| format!("private key {} is not usable", path.display()))
}

fn read_private_file(path: &Path) -> Result<Vec<u8>> {
    let file = File::open(path)
        .with_context(|| format!("cannot open private key {} (see 'coffer-vault init')", path.display()))?;
    let mode = file.metadata()?.permissions().mode();
    ensure!(
        mode & GROUP_AND_OTHERS == 0,
        "private key {} is accessible to other users, run: chmod 600",
        path.display()
    );
    storage::read_limited(file, MAX_IDENTITY_FILE_BYTES)
        .with_context(|| format!("cannot read private key {}", path.display()))
}

fn parse_file(path: &Path, text: &[u8]) -> Result<Identity> {
    parse_identity(text).with_context(|| format!("private key {} is not usable", path.display()))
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
