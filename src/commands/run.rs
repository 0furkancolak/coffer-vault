//! `run`: which variables a command receives.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};

use super::Session;
use crate::cli::RunArguments;
use crate::dotenv::Document;
use crate::{environment, launch};

type Variables = BTreeMap<String, String>;

/// Takes the session, so that the private key is gone while the command runs.
pub fn run(session: Session, options: &RunArguments) -> Result<()> {
    let (program, arguments) = options.command.split_first().context("no command given")?;
    let mut variables = to_variables(session.open_vault()?.document);
    for overlay in &options.overlay {
        let vault = session.open_vault_at(&environment::vault_path_of(overlay))?;
        variables.extend(to_variables(vault.document));
    }
    if let Some(names) = &options.only {
        variables = select(variables, names)?;
    }
    ensure_present(&variables, &options.require)?;
    drop(session);
    Err(launch::replace_process(program, arguments, variables).into())
}

fn to_variables(document: Document) -> Variables {
    document.into_entries().into_iter().map(|entry| (entry.name, entry.value)).collect()
}

/// An unknown name is an error, so that a typing mistake does not start a half-configured command.
fn select(variables: Variables, names: &[String]) -> Result<Variables> {
    let find = |(index, name): (usize, &String)| {
        let (name, value) = variables
            .get_key_value(name)
            .with_context(|| format!("name {} of --only is not in the vault", index + 1))?;
        Ok((name.clone(), value.clone()))
    };
    names.iter().enumerate().map(find).collect()
}

/// Gives positions instead of names, as every message about text from the command line.
fn ensure_present(variables: &Variables, required: &[String]) -> Result<()> {
    let is_absent = |name: &str| variables.get(name).is_none_or(String::is_empty);
    let absent: Vec<String> = required
        .iter()
        .enumerate()
        .filter(|(_, name)| is_absent(name))
        .map(|(index, _)| (index + 1).to_string())
        .collect();
    ensure!(absent.is_empty(), "these names of --require are missing or empty: {}", absent.join(", "));
    Ok(())
}
