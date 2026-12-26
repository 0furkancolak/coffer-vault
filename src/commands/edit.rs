//! Commands that change variables inside a vault.

use std::collections::HashSet;
use std::io::{self, IsTerminal};

use anyhow::{Context, Result, ensure};

use super::Session;
use crate::cli::{GenerateArguments, SetArguments};
use crate::dotenv::{self, Document, Entry};
use crate::messages::tell;
use crate::storage::{self, Existing, LOCK_TIMEOUT};
use crate::vault::MAX_PLAINTEXT_BYTES;
use crate::{prompt, random, source};

pub fn set(session: &Session, options: &SetArguments) -> Result<()> {
    let names: Vec<&str> = std::iter::once(&options.name).chain(&options.also).map(String::as_str).collect();
    ensure_usable_names(&names)?;
    session.identity()?;
    let values = read_values(&names, options)?;

    edit(session, |document| {
        let mut updated = document.with_value(names[0], &values[0])?;
        for (name, value) in names.iter().zip(&values).skip(1) {
            updated = updated.with_value(name, value)?;
        }
        Ok(updated)
    })?;
    tell(format_args!("Updated {} in {}.", names.join(", "), session.vault.display()));
    if let Some(path) = &options.from_file {
        tell(format_args!("{} still holds the value in plaintext.", path.display()));
    }
    Ok(())
}

/// The text is not repeated: `set NAME=value` puts a secret here.
fn ensure_usable_names(names: &[&str]) -> Result<()> {
    ensure!(
        names.iter().all(|name| dotenv::is_valid_name(name)),
        "invalid variable name; the value is read from stdin, not arguments"
    );
    let different: HashSet<&&str> = names.iter().collect();
    ensure!(different.len() == names.len(), "the same name was given twice");
    Ok(())
}

pub fn generate(session: &Session, options: &GenerateArguments) -> Result<()> {
    let name = &options.name;
    ensure!(dotenv::is_valid_name(name), "invalid variable name");
    let value = random::text(options.alphabet, options.length.into())?;
    edit(session, |document| {
        ensure!(
            options.replace || document.entry(name).is_none(),
            "{name} already has a value; use --replace to lose it"
        );
        Ok(document.with_value(name, &value)?)
    })?;
    tell(format_args!("Stored a random value for {name} in {}.", session.vault.display()));
    Ok(())
}

pub fn unset(session: &Session, name: &str) -> Result<()> {
    remove(session, name)?;
    tell(format_args!("Removed {name} from {}.", session.vault.display()));
    Ok(())
}

pub fn rename(session: &Session, old_name: &str, new_name: &str) -> Result<()> {
    change_name(session, old_name, new_name)?;
    tell(format_args!("Renamed {old_name} to {new_name} in {}.", session.vault.display()));
    Ok(())
}

pub fn store(session: &Session, name: &str, value: &str) -> Result<()> {
    edit(session, |document| Ok(document.with_value(name, value)?))
}

pub fn remove(session: &Session, name: &str) -> Result<()> {
    edit(session, |document| Ok(document.without(existing(document, name)?)?))
}

pub fn change_name(session: &Session, old_name: &str, new_name: &str) -> Result<()> {
    ensure!(dotenv::is_valid_name(new_name), "the new name is an invalid variable name");
    edit(session, |document| {
        let entry = existing(document, old_name)?;
        ensure!(document.entry(new_name).is_none(), "a variable with the new name already exists");
        Ok(document.renamed(entry, new_name)?)
    })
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
    let document = change(&vault.document)?;
    let updated = vault.with_document(document);
    storage::write_atomically(&session.vault, &updated.seal()?, Existing::Replace)
}

fn read_values(names: &[&str], options: &SetArguments) -> Result<Vec<String>> {
    if options.empty {
        return Ok(vec![String::new(); names.len()]);
    }
    if let Some(path) = &options.from_file {
        let bytes = source::read(path).context("cannot read the value file")?;
        return Ok(vec![to_value(bytes)?]);
    }
    if io::stdin().is_terminal() {
        return names.iter().map(|name| ensure_not_empty(prompt::value(name)?)).collect();
    }
    ensure!(names.len() == 1, "several values are only read from a terminal, set them one by one");
    let bytes =
        storage::read_limited(io::stdin(), MAX_PLAINTEXT_BYTES).context("cannot read value from stdin")?;
    Ok(vec![to_value(bytes)?])
}

/// One final line break is dropped, because commands and editors add it.
fn to_value(bytes: Vec<u8>) -> Result<String> {
    let mut value = String::from_utf8(bytes).ok().context("value is not valid UTF-8")?;
    if value.ends_with('\n') {
        value.pop();
        // The programs of Windows end a line with both characters.
        if cfg!(windows) && value.ends_with('\r') {
            value.pop();
        }
    }
    ensure_not_empty(value)
}

/// Empty input is an error, because a failed command in a pipe looks exactly like it.
fn ensure_not_empty(value: String) -> Result<String> {
    ensure!(!value.is_empty(), "no value was given; use --empty to store an empty value");
    Ok(value)
}
