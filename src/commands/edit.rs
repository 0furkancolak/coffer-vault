//! Commands that change variables inside a vault.

use std::io::{self, IsTerminal};

use anyhow::{Context, Result, ensure};

use super::Session;
use crate::dotenv::{self, Document, Entry};
use crate::messages::tell;
use crate::storage::{self, Existing, LOCK_TIMEOUT};
use crate::vault::{MAX_PLAINTEXT_BYTES, Vault};

pub fn set(session: &Session, name: &str, empty: bool) -> Result<()> {
    // The text is not repeated: `set NAME=value` puts a secret here.
    ensure!(
        dotenv::is_valid_name(name),
        "invalid variable name; the value is read from stdin, not arguments"
    );
    session.identity()?;
    let value = if empty { String::new() } else { read_value(name)? };

    edit(session, |document| Ok(document.with_value(name, &value)?))?;
    tell(format_args!("Updated {name} in {}.", session.vault.display()));
    Ok(())
}

pub fn unset(session: &Session, name: &str) -> Result<()> {
    edit(session, |document| Ok(document.without(existing(document, name)?)?))?;
    tell(format_args!("Removed {name} from {}.", session.vault.display()));
    Ok(())
}

pub fn rename(session: &Session, old_name: &str, new_name: &str) -> Result<()> {
    ensure!(dotenv::is_valid_name(new_name), "the new name is an invalid variable name");
    edit(session, |document| {
        let entry = existing(document, old_name)?;
        ensure!(document.entry(new_name).is_none(), "a variable with the new name already exists");
        Ok(document.renamed(entry, new_name)?)
    })?;
    tell(format_args!("Renamed {old_name} to {new_name} in {}.", session.vault.display()));
    Ok(())
}

/// The name is not repeated, because it may be a value typed in the wrong place.
fn existing<'a>(document: &'a Document, name: &str) -> Result<&'a Entry> {
    document.entry(name).context("the vault has no such variable")
}

/// Replaces the document of the vault. The recipients stay the same.
fn edit(session: &Session, change: impl FnOnce(&Document) -> Result<Document>) -> Result<()> {
    session.identity()?;
    let _lock = storage::lock_directory_of(&session.vault, LOCK_TIMEOUT)?;
    let vault = session.open_vault()?;
    let updated = Vault { document: change(&vault.document)?, recipients: vault.recipients };
    storage::write_atomically(&session.vault, &updated.seal()?, Existing::Replace)
}

/// Empty input is an error, because a failed command in a pipe looks exactly like it.
fn read_value(name: &str) -> Result<String> {
    let value = if io::stdin().is_terminal() {
        rpassword::prompt_password(format!("Value for {name}: ")).context("cannot read value")?
    } else {
        read_piped_value()?
    };
    ensure!(!value.is_empty(), "no value was given; use --empty to store an empty value");
    Ok(value)
}

fn read_piped_value() -> Result<String> {
    let bytes =
        storage::read_limited(io::stdin(), MAX_PLAINTEXT_BYTES).context("cannot read value from stdin")?;
    let mut value = String::from_utf8(bytes).ok().context("value is not valid UTF-8")?;
    if value.ends_with('\n') {
        value.pop();
    }
    Ok(value)
}
