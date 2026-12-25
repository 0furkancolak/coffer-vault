//! `list` and `envs`.

use std::fs;
use std::io::{self, Write};

use anyhow::{Context, Result};

use super::Session;
use crate::environment::{self, VaultFile};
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

/// Lists the vaults of the current directory without opening them.
pub fn environments() -> Result<()> {
    let mut vaults = Vec::new();
    for file in fs::read_dir(".").context("cannot read the current directory")? {
        vaults.extend(file?.file_name().to_str().and_then(environment::vault_file));
    }
    vaults.sort();
    let mut output = io::stdout().lock();
    for vault in vaults {
        match vault {
            VaultFile::Default => writeln!(output, "(default)")?,
            VaultFile::Named(name) => writeln!(output, "{name}")?,
        }
    }
    Ok(())
}
