//! The user's own key, and who can open a vault.

use std::io::{self, Write};

use anyhow::Result;

use super::Session;
use super::safety::{ensure_no_lost_recipients, ensure_recoverable};
use crate::identity::{self, Protection};
use crate::messages::tell;
use crate::storage::{self, Existing, LOCK_TIMEOUT};
use crate::vault::Vault;

pub fn init(session: &Session, protection: Protection) -> Result<()> {
    let recipient = identity::create(&session.identity_path, protection)?;
    tell(format_args!("Private key written to {}. Public key:", session.identity_path.display()));
    writeln!(io::stdout(), "{recipient}")?;
    Ok(())
}

pub fn protect(session: &Session) -> Result<()> {
    identity::protect(&session.identity_path)?;
    tell(format_args!("Private key {} is protected with a passphrase.", session.identity_path.display()));
    Ok(())
}

pub fn public_key(session: &Session) -> Result<()> {
    writeln!(io::stdout(), "{}", session.identity()?.to_public())?;
    Ok(())
}

pub fn rekey(session: &Session, public_keys: &[String], drop_recipients: bool) -> Result<()> {
    let recipients = identity::parse_recipients(public_keys)?;
    session.identity()?;
    let _lock = storage::lock_directory_of(&session.vault, LOCK_TIMEOUT)?;
    let current = session.open_vault()?;
    if !drop_recipients {
        ensure_no_lost_recipients(&current.recipients, &recipients)?;
    }
    let updated = Vault { recipients, document: current.document };
    let ciphertext = updated.seal()?;
    ensure_recoverable(&ciphertext, &updated, session.identity()?)?;
    storage::write_atomically(&session.vault, &ciphertext, Existing::Replace)?;
    tell(format_args!("Encrypted {} for {} recipients.", session.vault.display(), updated.recipients.len()));
    Ok(())
}
