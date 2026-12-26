//! `encrypt`: from a plaintext file to a vault.

use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::Session;
use super::safety::{ensure_no_lost_recipients, ensure_recoverable};
use crate::cli::EncryptArguments;
use crate::dotenv::Document;
use crate::keys::PublicKey;
use crate::messages::tell;
use crate::storage::{self, Existing, LOCK_TIMEOUT};
use crate::vault::{self, Vault};
use crate::{keys, platform, source};

const USE_FORCE: &str = "and was not changed; use --force to replace it";

pub fn encrypt(session: &Session, options: &EncryptArguments) -> Result<()> {
    ensure!(options.force || !options.drop_recipients, "--drop-recipients can only be used with --force");
    let source = options.source.as_ref().unwrap_or(&session.plaintext);
    ensure_usable_source(session, source, options.keep_source)?;
    if needs_own_key(session, options) {
        session.identity()?;
    }

    // The source is read after the wait for the lock, so an edit made meanwhile is included.
    let _lock = storage::lock_directory_of(&session.vault, LOCK_TIMEOUT)?;
    let plaintext = read_source(source)?;
    let new = Vault::new(chosen_recipients(session, &options.recipients)?, parse_source(&plaintext)?);
    let vault = if options.force && session.vault.exists() {
        replacement(session, new, options.drop_recipients)?
    } else {
        new
    };
    let ciphertext = vault.seal()?;
    if !options.keep_source {
        ensure_recoverable(&ciphertext, &vault, session.identity()?)?;
    }

    let existing = if options.force { Existing::Replace } else { Existing::Refuse { advice: USE_FORCE } };
    storage::write_atomically(&session.vault, &ciphertext, existing)?;
    tell(format_args!(
        "Encrypted {} variables to {} for {} recipients.",
        vault.document.entries().len(),
        session.vault.display(),
        vault.recipients.len()
    ));
    if !options.keep_source {
        delete_source(source, &plaintext)?;
    }
    Ok(())
}

pub fn ensure_usable_source(session: &Session, source: &Path, keep_source: bool) -> Result<()> {
    ensure!(
        !platform::is_same_file(source, &session.vault),
        "source and vault are the same file: {}",
        session.vault.display()
    );
    if keep_source { Ok(()) } else { source::ensure_removable(source) }
}

pub fn read_source(source: &Path) -> Result<Vec<u8>> {
    source::read(source).context("cannot open the source file")
}

pub fn delete_source(source: &Path, plaintext: &[u8]) -> Result<()> {
    source::remove_unchanged(source, plaintext)?;
    tell(format_args!("Deleted plaintext {}.", source.display()));
    Ok(())
}

/// Known before the lock is taken, because loading a key may wait for the user.
fn needs_own_key(session: &Session, options: &EncryptArguments) -> bool {
    let checks_current_vault = options.force && !options.drop_recipients && session.vault.exists();
    options.recipients.is_empty() || !options.keep_source || checks_current_vault
}

/// The whole source is parsed first, so that errors carry its own line numbers.
pub fn parse_source(plaintext: &[u8]) -> Result<Document> {
    let document = Document::parse_bytes(plaintext.to_vec()).context("cannot parse the source file")?;
    Ok(Document::parse(vault::without_header_lines(document.text()).to_owned())?)
}

fn chosen_recipients(session: &Session, public_keys: &[String]) -> Result<Vec<PublicKey>> {
    if public_keys.is_empty() {
        return Ok(vec![session.identity()?.to_public()?]);
    }
    keys::parse_public_keys(public_keys)
}

/// Checks the vault that is about to be replaced, and keeps the change times of equal values.
fn replacement(session: &Session, new: Vault, drop_recipients: bool) -> Result<Vault> {
    // An empty source is usually the output of a failed command, not a wish to erase the vault.
    ensure!(!new.document.entries().is_empty(), "source has no variables and will not replace a vault");
    if drop_recipients {
        return Ok(new);
    }
    let current = session
        .open_vault()
        .context("cannot check who would lose access, use --drop-recipients to replace the vault anyway")?;
    ensure_no_lost_recipients(&current.recipients, &new.recipients)?;
    Ok(current.with_document(new.document).with_recipients(new.recipients))
}
