use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::error::ErrorKind;
use clap::{Args, Parser, Subcommand};

const USAGE_ERROR: u8 = 2;

/// Keeps a .env file encrypted with age and hands its variables to a single process.
#[derive(Parser)]
#[command(version)]
pub struct Arguments {
    /// Encrypted vault file
    #[arg(short, long, global = true, default_value = ".env.age")]
    pub file: PathBuf,

    /// Private key file [default: ~/.config/coffer-vault/identity.txt]
    #[arg(short, long, global = true, env = "COFFER_VAULT_IDENTITY")]
    pub identity: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Create a private key file and print its public key
    Init,
    /// Encrypt a .env file, then delete the plaintext original
    Encrypt(EncryptArguments),
    /// Add or change one variable; the value is read from a hidden prompt or from stdin
    Set {
        name: String,
        /// Store an empty value without reading any input
        #[arg(long)]
        empty: bool,
    },
    /// Encrypt an existing vault to a new list of public keys
    Rekey {
        /// Public key that may open the vault; repeatable, include your own
        #[arg(short, long = "recipient", value_name = "PUBLIC_KEY", required = true)]
        recipients: Vec<String>,
        /// Allow keys missing from the new list to lose access
        #[arg(long)]
        drop_recipients: bool,
    },
    /// Print variable names, never values
    List,
    /// Replace coffer-vault with a command that receives the variables
    Run {
        #[arg(last = true, required = true)]
        command: Vec<OsString>,
    },
}

#[derive(Args)]
pub struct EncryptArguments {
    /// Plaintext file to encrypt
    #[arg(default_value = ".env")]
    pub source: PathBuf,

    /// Public key that may open the vault; repeatable [default: your own key]
    #[arg(short, long = "recipient", value_name = "PUBLIC_KEY")]
    pub recipients: Vec<String>,

    /// Do not delete the plaintext original
    #[arg(long)]
    pub keep_source: bool,

    /// Replace an existing vault
    #[arg(long)]
    pub force: bool,

    /// With --force, allow recipients of the replaced vault to lose access
    #[arg(long, requires = "force")]
    pub drop_recipients: bool,
}

pub fn parse() -> Result<Arguments, ExitCode> {
    Arguments::try_parse().map_err(|error| {
        if is_help_text(&error) {
            // Nothing useful is left to do if the output is closed.
            let _ = error.print();
        } else {
            report_usage_error(&error);
        }
        if error.use_stderr() { ExitCode::from(USAGE_ERROR) } else { ExitCode::SUCCESS }
    })
}

fn is_help_text(error: &clap::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayVersion
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    )
}

/// Clap's own message repeats the offending argument, which may be a secret typed by mistake
/// (`coffer-vault set TOKEN hunter2`), so only the kind of problem is shown.
fn report_usage_error(error: &clap::Error) {
    eprintln!("coffer-vault: {}\nSee 'coffer-vault --help'.", error.kind());
}
