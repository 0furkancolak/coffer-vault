//! `check`: which names an example file and the vault do not share.

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result};

use super::Session;
use crate::dotenv::{Document, Entry};
use crate::messages::tell;
use crate::source;

/// Separate from 1 (failure) and 2 (usage), so that a script can tell them apart.
const NAMES_DIFFER: u8 = 3;

pub fn check(session: &Session, example_path: &Path) -> Result<ExitCode> {
    let example = source::read(example_path).context("cannot read the example file")?;
    let example = Document::parse_bytes(example).context("cannot parse the example file")?;
    let vault = session.open_vault()?.document;

    let missing = names_only_in(&example, &vault);
    let extra = names_only_in(&vault, &example);
    let mut output = io::stdout().lock();
    for name in &missing {
        writeln!(output, "missing {name}")?;
    }
    for name in &extra {
        writeln!(output, "extra {name}")?;
    }
    if missing.is_empty() && extra.is_empty() {
        tell("The vault and the example file have the same names.");
        return Ok(ExitCode::SUCCESS);
    }
    tell(format_args!("{} names are missing from the vault, {} are extra.", missing.len(), extra.len()));
    Ok(ExitCode::from(NAMES_DIFFER))
}

fn names_only_in<'a>(document: &'a Document, other: &Document) -> Vec<&'a str> {
    let is_absent = |entry: &&Entry| other.entry(&entry.name).is_none();
    document.entries().iter().filter(is_absent).map(|entry| entry.name.as_str()).collect()
}
