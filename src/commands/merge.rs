//! `merge`: from a plaintext file into an existing vault.

use anyhow::{Result, ensure};

use super::Session;
use super::encrypt::{delete_source, ensure_usable_source, parse_source, read_source};
use super::safety::ensure_recoverable;
use crate::cli::MergeArguments;
use crate::dotenv::MergedNames;
use crate::messages::tell;
use crate::storage::{self, Existing, LOCK_TIMEOUT};
use crate::vault::Vault;

pub fn merge(session: &Session, options: &MergeArguments) -> Result<()> {
    ensure_usable_source(session, &options.source, options.keep_source)?;
    session.identity()?;

    // As in `encrypt`, the source is read after the wait for the lock.
    let _lock = storage::lock_directory_of(&session.vault, LOCK_TIMEOUT)?;
    let plaintext = read_source(&options.source)?;
    let source = parse_source(&plaintext)?;
    ensure!(!source.entries().is_empty(), "source has no variables, nothing was merged");

    let current = session.open_vault()?;
    let (document, names) = current.document.merged(&source)?;
    let updated = Vault { document, recipients: current.recipients };
    if names != MergedNames::default() {
        let ciphertext = updated.seal()?;
        ensure_recoverable(&ciphertext, &updated, session.identity()?)?;
        storage::write_atomically(&session.vault, &ciphertext, Existing::Replace)?;
    }
    report(session, &names);
    if !options.keep_source {
        delete_source(&options.source, &plaintext)?;
    }
    Ok(())
}

fn report(session: &Session, names: &MergedNames) {
    for name in &names.added {
        tell(format_args!("added {name}"));
    }
    for name in &names.changed {
        tell(format_args!("changed {name}"));
    }
    if *names == MergedNames::default() {
        tell(format_args!("There were no changes for {}.", session.vault.display()));
    } else {
        let (added, changed) = (names.added.len(), names.changed.len());
        tell(format_args!("Merged into {}: {added} added, {changed} changed.", session.vault.display()));
    }
}
