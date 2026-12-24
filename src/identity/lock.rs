//! Passphrase protection of the private key file, in the format that `age -p` writes.

use age::scrypt;
use age::secrecy::SecretString;
use anyhow::{Context, Result, ensure};

const AGE_FILE_START: &[u8] = b"age-encryption.org/v1\n";
/// The default of the age command, about one second of work. The library would measure the
/// machine instead, and pick a weaker setting while it is busy.
const WORK_FACTOR: u8 = 18;
/// The limit of the age command. It bounds the time and memory a damaged file can ask for.
const MAX_WORK_FACTOR: u8 = 22;

pub fn is_locked(contents: &[u8]) -> bool {
    contents.starts_with(AGE_FILE_START)
}

/// The result is opened once before it is returned, because it may replace the only copy.
pub fn lock(plaintext: &[u8], passphrase: &SecretString) -> Result<Vec<u8>> {
    let mut recipient = scrypt::Recipient::new(passphrase.clone());
    recipient.set_work_factor(WORK_FACTOR);
    let locked = age::encrypt(&recipient, plaintext)?;
    ensure!(unlock(&locked, passphrase)? == plaintext, "the protected private key could not be verified");
    Ok(locked)
}

pub fn unlock(locked: &[u8], passphrase: &SecretString) -> Result<Vec<u8>> {
    let mut identity = scrypt::Identity::new(passphrase.clone());
    identity.set_max_work_factor(MAX_WORK_FACTOR);
    age::decrypt(&identity, locked).context("cannot unlock it, the passphrase may be wrong")
}
