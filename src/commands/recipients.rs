//! Who can open a vault.

use std::io::{self, Write};

use anyhow::{Result, ensure};

use super::Session;
use super::safety::{ensure_no_lost_recipients, ensure_recoverable};
use crate::keys::{self, PublicKey};
use crate::messages::tell;
use crate::storage::{self, Existing, LOCK_TIMEOUT};

pub fn list(session: &Session) -> Result<()> {
    let mut output = io::stdout().lock();
    for recipient in session.open_vault()?.recipients {
        writeln!(output, "{recipient}")?;
    }
    Ok(())
}

pub fn rekey(session: &Session, public_keys: &[String], drop_recipients: bool) -> Result<()> {
    let new = keys::parse_public_keys(public_keys)?;
    change(session, |current| {
        if !drop_recipients {
            ensure_no_lost_recipients(&current, &new)?;
        }
        Ok(new)
    })
}

pub fn add(session: &Session, public_keys: &[String]) -> Result<()> {
    let new = keys::parse_public_keys(public_keys)?;
    change(session, |mut recipients| {
        for (index, key) in new.into_iter().enumerate() {
            ensure!(!recipients.contains(&key), "key {} can already open the vault", index + 1);
            recipients.push(key);
        }
        Ok(recipients)
    })
}

pub fn remove(session: &Session, public_keys: &[String]) -> Result<()> {
    let unwanted = keys::parse_public_keys(public_keys)?;
    change(session, |mut recipients| {
        for (index, key) in unwanted.iter().enumerate() {
            ensure!(recipients.contains(key), "key {} is not a recipient of the vault", index + 1);
        }
        recipients.retain(|recipient| !unwanted.contains(recipient));
        Ok(recipients)
    })?;
    tell("Removed keys still open older copies of the vault. Change the secret values as well.");
    Ok(())
}

fn change(
    session: &Session,
    new_recipients: impl FnOnce(Vec<PublicKey>) -> Result<Vec<PublicKey>>,
) -> Result<()> {
    session.identity()?;
    let _lock = storage::lock_directory_of(&session.vault, LOCK_TIMEOUT)?;
    let mut vault = session.open_vault()?;
    let current = std::mem::take(&mut vault.recipients);
    let updated = vault.with_recipients(new_recipients(current)?);
    let ciphertext = updated.seal()?;
    ensure_recoverable(&ciphertext, &updated, session.identity()?)?;
    storage::write_atomically(&session.vault, &ciphertext, Existing::Replace)?;
    tell(format_args!("Encrypted {} for {} recipients.", session.vault.display(), updated.recipients.len()));
    Ok(())
}
