//! One function per subcommand.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use age::pq::{Identity, Recipient};
use anyhow::{Context, Result, ensure};

use crate::cli::{Arguments, Command, EncryptArguments};
use crate::dotenv::{self, Document};
use crate::identity;
use crate::launch::{self, LaunchError};
use crate::messages::tell;
use crate::source;
use crate::storage::{self, Existing, LOCK_TIMEOUT};
use crate::vault::{self, MAX_PLAINTEXT_BYTES, MAX_VAULT_BYTES, Vault};

const USE_FORCE: &str = "and was not changed; use --force to replace it";

pub fn execute(arguments: Arguments) -> Result<()> {
    let identity_path = arguments.identity.map_or_else(identity::default_path, Ok)?;
    let paths = Paths { vault: arguments.file, identity: identity_path };
    match arguments.command {
        Command::Init => init(&paths),
        Command::Encrypt(options) => encrypt(&paths, &options),
        Command::Set { name, empty } => set(&paths, &name, empty),
        Command::Rekey { recipients, drop_recipients } => rekey(&paths, &recipients, drop_recipients),
        Command::List => list(&paths),
        Command::Run { command } => run(&paths, &command),
    }
}

pub fn exit_code_for(error: &anyhow::Error) -> ExitCode {
    error.downcast_ref::<LaunchError>().map_or(ExitCode::FAILURE, |error| error.exit_code().into())
}

struct Paths {
    vault: PathBuf,
    identity: PathBuf,
}

impl Paths {
    fn open_vault(&self) -> Result<Vault> {
        let identity = identity::load(&self.identity)?;
        let ciphertext = File::open(&self.vault)
            .map_err(anyhow::Error::from)
            .and_then(|file| storage::read_limited(file, MAX_VAULT_BYTES))
            .with_context(|| format!("cannot read {}", self.vault.display()))?;
        Vault::open(&ciphertext, &identity).with_context(|| format!("cannot open {}", self.vault.display()))
    }
}

fn init(paths: &Paths) -> Result<()> {
    let recipient = identity::create(&paths.identity)?;
    tell(format_args!("Private key written to {}. Public key:", paths.identity.display()));
    writeln!(io::stdout(), "{recipient}")?;
    Ok(())
}

fn encrypt(paths: &Paths, options: &EncryptArguments) -> Result<()> {
    ensure!(options.force || !options.drop_recipients, "--drop-recipients can only be used with --force");
    ensure!(
        !source::is_same_file(&options.source, &paths.vault),
        "source and vault are the same file: {}",
        paths.vault.display()
    );
    if !options.keep_source {
        source::ensure_removable(&options.source)?;
    }

    // The source is read after the wait for the lock, so an edit made meanwhile is included.
    let _lock = storage::lock_directory_of(&paths.vault, LOCK_TIMEOUT)?;
    let plaintext = source::read(&options.source)?;
    let vault = Vault {
        recipients: chosen_recipients(paths, &options.recipients)?,
        document: parse_source(&plaintext)?,
    };
    if options.force && paths.vault.exists() {
        ensure_replaceable(paths, &vault, options.drop_recipients)?;
    }
    let ciphertext = vault.seal()?;
    if !options.keep_source {
        ensure_recoverable(&ciphertext, &vault, &identity::load(&paths.identity)?)?;
    }

    let existing = if options.force { Existing::Replace } else { Existing::Refuse { advice: USE_FORCE } };
    storage::write_atomically(&paths.vault, &ciphertext, existing)?;
    tell(format_args!(
        "Encrypted {} variables to {} for {} recipients.",
        vault.document.entries().len(),
        paths.vault.display(),
        vault.recipients.len()
    ));
    if !options.keep_source {
        source::remove_unchanged(&options.source, &plaintext)?;
        tell(format_args!("Deleted plaintext {}.", options.source.display()));
    }
    Ok(())
}

/// The whole source is parsed first, so that errors carry its own line numbers.
fn parse_source(plaintext: &[u8]) -> Result<Document> {
    let document = Document::parse_bytes(plaintext.to_vec()).context("cannot parse the source file")?;
    Ok(Document::parse(vault::without_recipient_lines(document.text()).to_owned())?)
}

fn chosen_recipients(paths: &Paths, public_keys: &[String]) -> Result<Vec<Recipient>> {
    if public_keys.is_empty() {
        return Ok(vec![identity::load(&paths.identity)?.to_public()]);
    }
    identity::parse_recipients(public_keys)
}

/// An empty source is usually the output of a failed command, not a wish to erase the vault.
fn ensure_replaceable(paths: &Paths, new: &Vault, drop_recipients: bool) -> Result<()> {
    ensure!(!new.document.entries().is_empty(), "source has no variables and will not replace a vault");
    if drop_recipients {
        return Ok(());
    }
    let current = paths
        .open_vault()
        .context("cannot check who would lose access, use --drop-recipients to replace the vault anyway")?;
    ensure_no_lost_recipients(&current.recipients, &new.recipients)
}

fn ensure_no_lost_recipients(current: &[Recipient], new: &[Recipient]) -> Result<()> {
    let kept: HashSet<String> = new.iter().map(ToString::to_string).collect();
    let lost = current.iter().filter(|recipient| !kept.contains(&recipient.to_string())).count();
    ensure!(
        lost == 0,
        "{lost} current recipients would lose access; add them with --recipient or use --drop-recipients"
    );
    Ok(())
}

/// Plaintext is deleted, or a vault replaced, only if the user can read the result.
fn ensure_recoverable(ciphertext: &[u8], original: &Vault, identity: &Identity) -> Result<()> {
    let reopened = Vault::open(ciphertext, identity).context(
        "your own key could not open the new vault; add it with --recipient (encrypt also has --keep-source)",
    )?;
    ensure!(reopened.document.text() == original.document.text(), "vault content differs from the source");
    Ok(())
}

fn rekey(paths: &Paths, public_keys: &[String], drop_recipients: bool) -> Result<()> {
    let recipients = identity::parse_recipients(public_keys)?;
    let _lock = storage::lock_directory_of(&paths.vault, LOCK_TIMEOUT)?;
    let current = paths.open_vault()?;
    if !drop_recipients {
        ensure_no_lost_recipients(&current.recipients, &recipients)?;
    }
    let updated = Vault { recipients, document: current.document };
    let ciphertext = updated.seal()?;
    ensure_recoverable(&ciphertext, &updated, &identity::load(&paths.identity)?)?;
    storage::write_atomically(&paths.vault, &ciphertext, Existing::Replace)?;
    tell(format_args!("Encrypted {} for {} recipients.", paths.vault.display(), updated.recipients.len()));
    Ok(())
}

fn set(paths: &Paths, name: &str, empty: bool) -> Result<()> {
    // The text is not repeated: `set NAME=value` puts a secret here.
    ensure!(
        dotenv::is_valid_name(name),
        "invalid variable name; the value is read from stdin, not arguments"
    );
    let value = if empty { String::new() } else { read_value(name)? };

    let _lock = storage::lock_directory_of(&paths.vault, LOCK_TIMEOUT)?;
    let vault = paths.open_vault()?;
    let updated = Vault { document: vault.document.with_value(name, &value)?, recipients: vault.recipients };
    storage::write_atomically(&paths.vault, &updated.seal()?, Existing::Replace)?;
    tell(format_args!("Updated {name} in {}.", paths.vault.display()));
    Ok(())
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

fn list(paths: &Paths) -> Result<()> {
    let vault = paths.open_vault()?;
    let mut output = io::stdout().lock();
    for entry in vault.document.entries() {
        writeln!(output, "{}", entry.name)?;
    }
    Ok(())
}

fn run(paths: &Paths, command: &[OsString]) -> Result<()> {
    let (program, arguments) = command.split_first().context("no command given")?;
    let vault = paths.open_vault()?;
    Err(launch::replace_process(program, arguments, vault.document.entries()).into())
}
