//! `diff`: names of two sets of variables, and whether their values are equal.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Write};
use std::process::ExitCode;

use anyhow::{Context, Result};

use super::{DIFFERENCES_FOUND, Session};
use crate::dotenv::Document;
use crate::vault::{MAX_VAULT_BYTES, Vault};
use crate::{environment, keys, storage};

pub fn diff(session: &Session, other: &str) -> Result<ExitCode> {
    let vault = session.open_vault()?.document;
    let other = read_other(session, other)?;
    let lines = compare(&vault, &other);
    let mut output = io::stdout().lock();
    for (relation, name) in &lines {
        writeln!(output, "{relation} {name}")?;
    }
    let is_equal = lines.iter().all(|(relation, _)| *relation == SAME);
    Ok(if is_equal { ExitCode::SUCCESS } else { ExitCode::from(DIFFERENCES_FOUND) })
}

const SAME: &str = "same";

/// Uses the words of `check`: a missing name is not in the vault, an extra one is only there.
fn compare<'a>(vault: &'a Document, other: &'a Document) -> Vec<(&'static str, &'a str)> {
    let other_values = values_by_name(other);
    let vault_values = values_by_name(vault);
    let in_vault = vault.entries().iter().map(|entry| {
        let relation = match other_values.get(entry.name.as_str()) {
            Some(value) if *value == entry.value => SAME,
            Some(_) => "different",
            None => "extra",
        };
        (relation, entry.name.as_str())
    });
    let is_missing = |name: &&str| !vault_values.contains_key(name);
    let missing = other.entries().iter().map(|entry| entry.name.as_str()).filter(is_missing);
    in_vault.chain(missing.map(|name| ("missing", name))).collect()
}

fn values_by_name(document: &Document) -> HashMap<&str, &str> {
    document.entries().iter().map(|entry| (entry.name.as_str(), entry.value.as_str())).collect()
}

/// The path is left out of errors, as for every plaintext file.
fn read_other(session: &Session, name_or_path: &str) -> Result<Document> {
    let bytes = File::open(environment::vault_path_of(name_or_path))
        .map_err(anyhow::Error::from)
        .and_then(|file| storage::read_limited(file, MAX_VAULT_BYTES))
        .context("cannot read the other file")?;
    if keys::is_age_file(&bytes) {
        let vault = Vault::open(&bytes, session.identity()?).context("cannot open the other vault")?;
        return Ok(vault.document);
    }
    Document::parse_bytes(bytes).context("cannot parse the other file")
}
