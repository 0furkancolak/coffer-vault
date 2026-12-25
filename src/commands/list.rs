//! `list`: names, and when their values changed.

use std::io::{self, Write};

use anyhow::Result;

use super::Session;
use crate::vault::Vault;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Lines,
    Json,
}

pub fn list(session: &Session, format: Format) -> Result<()> {
    let vault = session.open_vault()?;
    let mut output = io::stdout().lock();
    match format {
        Format::Lines => {
            for entry in vault.document.entries() {
                writeln!(output, "{}", entry.name)?;
            }
        }
        Format::Json => writeln!(output, "{}", to_json(&vault))?,
    }
    Ok(())
}

/// Names only have letters, digits and underscores, so nothing needs escaping.
fn to_json(vault: &Vault) -> String {
    let items: Vec<String> = vault
        .document
        .entries()
        .iter()
        .map(|entry| {
            let changed_at = vault.changed_at(&entry.name).map_or("null".to_owned(), |time| time.to_string());
            format!(r#"{{"name":"{}","changed_at":{changed_at}}}"#, entry.name)
        })
        .collect();
    format!("[{}]", items.join(","))
}
