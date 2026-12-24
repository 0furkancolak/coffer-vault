//! One function per subcommand.

use std::ffi::OsString;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use age::pq::Identity;
use anyhow::{Context, Result, ensure};

use crate::cli::{Arguments, Command, EncryptArguments};
use crate::dotenv::{self, Document};
use crate::identity;
use crate::launch::{self, LaunchError};
use crate::storage::{self, Existing, LOCK_TIMEOUT};
use crate::vault::{MAX_PLAINTEXT_BYTES, MAX_VAULT_BYTES, Vault};

pub fn execute(arguments: Arguments) -> Result<()> {
    let identity_path = arguments.identity.map_or_else(identity::default_path, Ok)?;
    let paths = Paths { vault: arguments.file, identity: identity_path };
    match arguments.command {
        Command::Init => init(&paths),
        Command::Encrypt(options) => encrypt(&paths, &options),
        Command::Set { name } => set(&paths, &name),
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
        let ciphertext = storage::read_file_limited(&self.vault, MAX_VAULT_BYTES)?;
        Vault::open(&ciphertext, &identity).with_context(|| format!("cannot open {}", self.vault.display()))
    }
}

fn init(paths: &Paths) -> Result<()> {
    let recipient = identity::create(&paths.identity)?;
    eprintln!("Private key written to {}. Public key:", paths.identity.display());
    writeln!(io::stdout(), "{recipient}")?;
    Ok(())
}

fn encrypt(paths: &Paths, options: &EncryptArguments) -> Result<()> {
    ensure!(
        !is_same_file(&options.source, &paths.vault),
        "source and vault are the same file: {}",
        paths.vault.display()
    );
    if !options.keep_source {
        ensure_removable(&options.source)?;
    }
    let vault = build_vault(paths, options)?;
    let ciphertext = vault.seal()?;
    if !options.keep_source {
        ensure_recoverable(&ciphertext, &vault, &identity::load(&paths.identity)?)?;
    }

    let existing = if options.force { Existing::Replace } else { Existing::Refuse };
    let _lock = storage::lock_directory_of(&paths.vault, LOCK_TIMEOUT)?;
    storage::write_atomically(&paths.vault, &ciphertext, existing)?;
    eprintln!(
        "Encrypted {} variables to {} for {} recipients.",
        vault.document.entries().len(),
        paths.vault.display(),
        vault.recipients.len()
    );
    if !options.keep_source {
        fs::remove_file(&options.source)
            .with_context(|| format!("cannot delete plaintext {}", options.source.display()))?;
        eprintln!("Deleted plaintext {}.", options.source.display());
    }
    Ok(())
}

fn build_vault(paths: &Paths, options: &EncryptArguments) -> Result<Vault> {
    let plaintext = storage::read_file_limited(&options.source, MAX_PLAINTEXT_BYTES)?;
    let document = Document::parse_bytes(plaintext)
        .with_context(|| format!("cannot parse {}", options.source.display()))?;
    let recipients = if options.recipients.is_empty() {
        vec![identity::load(&paths.identity)?.to_public()]
    } else {
        identity::parse_recipients(&options.recipients)?
    };
    Ok(Vault { recipients, document })
}

fn is_same_file(first: &Path, second: &Path) -> bool {
    match (fs::metadata(first), fs::metadata(second)) {
        (Ok(first), Ok(second)) => (first.dev(), first.ino()) == (second.dev(), second.ino()),
        _ => false,
    }
}

/// Deleting a link would leave the plaintext behind it, and a pipe or device must not be deleted.
fn ensure_removable(source: &Path) -> Result<()> {
    let metadata =
        fs::symlink_metadata(source).with_context(|| format!("cannot read {}", source.display()))?;
    ensure!(
        metadata.is_file(),
        "{} is not a regular file and will not be deleted, use --keep-source",
        source.display()
    );
    Ok(())
}

/// The original is deleted only if the user can get exactly the same text back from the vault.
fn ensure_recoverable(ciphertext: &[u8], original: &Vault, identity: &Identity) -> Result<()> {
    let reopened = Vault::open(ciphertext, identity)
        .context("your own key could not open the vault; add it with --recipient or use --keep-source")?;
    ensure!(reopened.document.text() == original.document.text(), "vault content differs from the source");
    Ok(())
}

fn set(paths: &Paths, name: &str) -> Result<()> {
    // The text is not repeated: `set NAME=value` puts a secret here.
    ensure!(
        dotenv::is_valid_name(name),
        "invalid variable name; the value is read from stdin, not arguments"
    );
    let value = read_value(name)?;

    let _lock = storage::lock_directory_of(&paths.vault, LOCK_TIMEOUT)?;
    let vault = paths.open_vault()?;
    let updated = Vault { document: vault.document.with_value(name, &value)?, recipients: vault.recipients };
    storage::write_atomically(&paths.vault, &updated.seal()?, Existing::Replace)?;
    eprintln!("Updated {name} in {}.", paths.vault.display());
    Ok(())
}

fn read_value(name: &str) -> Result<String> {
    if io::stdin().is_terminal() {
        return rpassword::prompt_password(format!("Value for {name}: ")).context("cannot read value");
    }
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
