//! Dispatches subcommands. The larger ones have their own module.

mod check;
mod edit;
mod encrypt;
mod keys;
mod list;
mod merge;
mod recipients;
mod safety;

use std::cell::OnceCell;
use std::ffi::OsString;
use std::fs::File;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};

use crate::cli::{Arguments, Command};
use crate::dotenv::{Document, Entry};
use crate::identity::{self, Protection};
use crate::keys::PrivateKey;
use crate::launch::{self, LaunchError};
use crate::storage;
use crate::vault::{MAX_VAULT_BYTES, Vault};

pub fn execute(arguments: Arguments) -> Result<ExitCode> {
    let session = Session {
        vault: arguments.file,
        identity_path: arguments.identity.map_or_else(identity::default_path, Ok)?,
        identity: OnceCell::new(),
    };
    match arguments.command {
        Command::Init { passphrase } => {
            let protection = if passphrase { Protection::Passphrase } else { Protection::None };
            keys::init(&session, protection)
        }
        Command::Protect => keys::protect(&session),
        Command::PublicKey => keys::public_key(&session),
        Command::Encrypt(options) => encrypt::encrypt(&session, &options),
        Command::Merge(options) => merge::merge(&session, &options),
        Command::Set { name, empty } => edit::set(&session, &name, empty),
        Command::Unset { name } => edit::unset(&session, &name),
        Command::Rename { old_name, new_name } => edit::rename(&session, &old_name, &new_name),
        Command::Rekey { recipients, drop_recipients } => {
            recipients::rekey(&session, &recipients, drop_recipients)
        }
        Command::Recipients => recipients::list(&session),
        Command::AddRecipient { public_keys } => recipients::add(&session, &public_keys),
        Command::RemoveRecipient { public_keys } => recipients::remove(&session, &public_keys),
        Command::List { json } => {
            let format = if json { list::Format::Json } else { list::Format::Lines };
            list::list(&session, format)
        }
        Command::Check { example } => return check::check(&session, &example),
        Command::Run { only, command } => run(&session, only.as_deref(), &command),
    }?;
    Ok(ExitCode::SUCCESS)
}

pub fn exit_code_for(error: &anyhow::Error) -> ExitCode {
    error.downcast_ref::<LaunchError>().map_or(ExitCode::FAILURE, |error| error.exit_code().into())
}

struct Session {
    vault: PathBuf,
    identity_path: PathBuf,
    identity: OnceCell<PrivateKey>,
}

impl Session {
    /// Loads the user's key on first use. Commands that take the lock call this before it, so
    /// that a wait for the user never blocks other processes.
    fn identity(&self) -> Result<&PrivateKey> {
        if let Some(identity) = self.identity.get() {
            return Ok(identity);
        }
        let identity = identity::load(&self.identity_path)?;
        Ok(self.identity.get_or_init(|| identity))
    }

    fn open_vault(&self) -> Result<Vault> {
        let identity = self.identity()?;
        let ciphertext = File::open(&self.vault)
            .map_err(anyhow::Error::from)
            .and_then(|file| storage::read_limited(file, MAX_VAULT_BYTES))
            .with_context(|| format!("cannot read {}", self.vault.display()))?;
        Vault::open(&ciphertext, identity).with_context(|| format!("cannot open {}", self.vault.display()))
    }
}

fn run(session: &Session, only: Option<&[String]>, command: &[OsString]) -> Result<()> {
    let (program, arguments) = command.split_first().context("no command given")?;
    let vault = session.open_vault()?;
    let variables = match only {
        Some(names) => select(&vault.document, names)?,
        None => vault.document.entries().iter().collect(),
    };
    Err(launch::replace_process(program, arguments, &variables).into())
}

/// An unknown name is an error, so that a typing mistake does not start a half-configured command.
fn select<'a>(document: &'a Document, names: &[String]) -> Result<Vec<&'a Entry>> {
    let find = |(index, name): (usize, &String)| {
        document.entry(name).with_context(|| format!("name {} of --only is not in the vault", index + 1))
    };
    names.iter().enumerate().map(find).collect()
}
