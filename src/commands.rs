//! Dispatches subcommands. The larger ones have their own module.

mod browse;
mod check;
mod diff;
mod doctor;
mod edit;
mod encrypt;
mod keys;
mod list;
mod merge;
mod recipients;
mod run;
mod safety;

use std::cell::OnceCell;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};

use crate::cli::{self, Arguments, Command};
use crate::environment::{self, EnvironmentName};
use crate::identity::{self, Protection};
use crate::keys::PrivateKey;
use crate::launch::LaunchError;
use crate::storage;
use crate::vault::{MAX_VAULT_BYTES, Vault};

/// Exit code of a comparison that worked and found differences. It is separate from 1 (failure)
/// and 2 (usage), so that a script can tell them apart.
const DIFFERENCES_FOUND: u8 = 3;

pub fn execute(arguments: Arguments) -> Result<ExitCode> {
    let session = Session {
        vault: arguments.env.as_ref().map_or(arguments.file, EnvironmentName::vault_path),
        plaintext: environment::plaintext_path(arguments.env.as_ref()),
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
        Command::Set(options) => edit::set(&session, &options),
        Command::Generate(options) => edit::generate(&session, &options),
        Command::Envs => list::environments(),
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
        Command::Diff { other } => return diff::diff(&session, &other),
        Command::Browse => browse::browse(&session),
        Command::Doctor => return doctor::doctor(&session),
        Command::Textconv { file } => list::textconv(&session, &file),
        Command::Completions { shell } => cli::print_completions(shell),
        Command::Run(options) => run::run(&session, &options),
    }?;
    Ok(ExitCode::SUCCESS)
}

pub fn exit_code_for(error: &anyhow::Error) -> ExitCode {
    error.downcast_ref::<LaunchError>().map_or(ExitCode::FAILURE, |error| error.exit_code().into())
}

struct Session {
    vault: PathBuf,
    /// Where the plaintext of this vault would be.
    plaintext: PathBuf,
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
        self.open_vault_at(&self.vault)
    }

    fn open_vault_at(&self, path: &Path) -> Result<Vault> {
        let identity = self.identity()?;
        let ciphertext = File::open(path)
            .map_err(anyhow::Error::from)
            .and_then(|file| storage::read_limited(file, MAX_VAULT_BYTES))
            .with_context(|| format!("cannot read {}", path.display()))?;
        Vault::open(&ciphertext, identity).with_context(|| format!("cannot open {}", path.display()))
    }
}
