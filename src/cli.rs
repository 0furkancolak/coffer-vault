use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Args, CommandFactory, Parser, Subcommand};
use clap_complete::Shell;

use crate::environment::EnvironmentName;
use crate::messages::tell;
use crate::random::Alphabet;

const PROGRAM_NAME: &str = "coffer-vault";
const USAGE_ERROR: u8 = 2;
const IDENTITY_VARIABLE: &str = "COFFER_VAULT_IDENTITY";
/// Only the usage line of `run` contains this.
const RUN_USAGE: &str = "-- <COMMAND>";

/// Keeps a .env file encrypted with age and hands its variables to a single process.
#[derive(Parser)]
#[command(version)]
pub struct Arguments {
    /// Encrypted vault file
    #[arg(short, long, global = true, default_value = ".env.age")]
    pub file: PathBuf,

    /// Use the vault of an environment, such as .env.prod.age for prod
    #[arg(long, global = true, value_name = "NAME", conflicts_with = "file",
        value_parser = EnvironmentName::parse)]
    pub env: Option<EnvironmentName>,

    /// Private key file [default: ~/.config/coffer-vault/identity.txt]
    #[arg(short, long, global = true, env = IDENTITY_VARIABLE)]
    pub identity: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Create a private key file and print its public key
    Init {
        /// Protect the private key file with a passphrase, asked on the terminal
        #[arg(long)]
        passphrase: bool,
    },
    /// Set or change the passphrase of an existing private key file
    Protect,
    /// Print the public key that belongs to the private key file
    PublicKey,
    /// Encrypt a .env file, then delete the plaintext original
    Encrypt(EncryptArguments),
    /// Add new and changed variables of a .env file to the vault, then delete the file
    Merge(MergeArguments),
    /// Add or change one variable; the value is read from a hidden prompt or from stdin
    Set(SetArguments),
    /// Store a random value without showing it
    Generate(GenerateArguments),
    /// Remove one variable
    Unset { name: String },
    /// Give one variable a new name; its value, place and comment stay
    Rename { old_name: String, new_name: String },
    /// Encrypt an existing vault to a new list of public keys
    Rekey {
        /// Public key that may open the vault; repeatable, include your own
        #[arg(short, long = "recipient", value_name = "PUBLIC_KEY", required = true)]
        recipients: Vec<String>,
        /// Allow keys missing from the new list to lose access
        #[arg(long)]
        drop_recipients: bool,
    },
    /// Print the public keys that can open the vault, one per line
    Recipients,
    /// Let more public keys open the vault
    AddRecipient {
        #[arg(value_name = "PUBLIC_KEY", required = true)]
        public_keys: Vec<String>,
    },
    /// Stop public keys from opening new versions of the vault
    RemoveRecipient {
        #[arg(value_name = "PUBLIC_KEY", required = true)]
        public_keys: Vec<String>,
    },
    /// Print variable names, never values
    List {
        /// Print JSON with the time of the last change in seconds since 1970
        #[arg(long)]
        json: bool,
    },
    /// Compare the names in the vault with an example file; exit code 3 means they differ
    Check {
        /// File in .env format; its values are ignored
        #[arg(default_value = ".env.example")]
        example: PathBuf,
    },
    /// Compare the vault with another vault or .env file: names, and whether values are equal
    ///
    /// Prints same, different, missing (only in the other file) or extra (only in the vault)
    /// before each name. Exit code 3 means there are differences.
    Diff {
        /// Name of an environment, or a path; ./NAME is the file with that name
        other: String,
    },
    /// Print the environments that have a vault in the current directory
    Envs,
    /// Search, set, rename and remove variables in a full-screen list that never shows values
    Browse,
    /// Look for common mistakes; exit code 3 means there are problems
    ///
    /// Checks the private key, the vault, whether git tracks or ignores the plaintext file, and
    /// files left by interrupted writes. Nothing is changed.
    Doctor,
    /// Print the names in a vault file, for use as a git diff driver
    Textconv { file: PathBuf },
    /// Print a completion script
    Completions { shell: Shell },
    /// Replace coffer-vault with a command that receives the variables
    Run(RunArguments),
}

#[derive(Args)]
pub struct SetArguments {
    pub name: String,

    /// One more variable to ask for; repeatable, all are stored together
    #[arg(long, value_name = "NAME")]
    pub also: Vec<String>,

    /// Store an empty value without reading any input
    #[arg(long)]
    pub empty: bool,

    /// Read the value from a file, which may have many lines; the file is not deleted
    #[arg(long, value_name = "PATH", conflicts_with_all = ["empty", "also"])]
    pub from_file: Option<PathBuf>,
}

#[derive(Args)]
pub struct GenerateArguments {
    pub name: String,

    /// Number of characters, from 8 to 1024
    #[arg(long, default_value_t = 32, value_parser = clap::value_parser!(u16).range(8..=1024))]
    pub length: u16,

    #[arg(long, value_enum, default_value_t = Alphabet::Alphanumeric)]
    pub alphabet: Alphabet,

    /// Replace a value that is already there
    #[arg(long)]
    pub replace: bool,
}

#[derive(Args)]
pub struct RunArguments {
    /// Pass only these variables, separated by commas
    #[arg(long, value_name = "NAMES", value_delimiter = ',')]
    pub only: Option<Vec<String>>,

    /// Do not start the command unless these variables have a value, separated by commas
    #[arg(long, value_name = "NAMES", value_delimiter = ',')]
    pub require: Vec<String>,

    /// Add the variables of another vault, given as environment or path; repeatable, later ones win
    #[arg(long, value_name = "VAULT")]
    pub overlay: Vec<String>,

    #[arg(last = true, required = true)]
    pub command: Vec<OsString>,
}

#[derive(Args)]
pub struct EncryptArguments {
    /// Plaintext file to encrypt [default: .env, or .env.NAME with --env NAME]
    pub source: Option<PathBuf>,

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
    #[arg(long)]
    pub drop_recipients: bool,
}

#[derive(Args)]
pub struct MergeArguments {
    /// Plaintext file to merge; its comments are not copied
    pub source: PathBuf,

    /// Do not delete the plaintext file
    #[arg(long)]
    pub keep_source: bool,
}

pub fn parse() -> std::result::Result<Arguments, ExitCode> {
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

pub fn print_completions(shell: Shell) -> Result<()> {
    let mut script = Vec::new();
    clap_complete::generate(shell, &mut Arguments::command(), PROGRAM_NAME, &mut script);
    io::stdout().write_all(&script)?;
    Ok(())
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
/// (`coffer-vault set TOKEN hunter2`). Only text that comes from the definitions above is shown.
fn report_usage_error(error: &clap::Error) {
    tell(format_args!("coffer-vault: {}", error.kind()));
    if let Some(names) = names_of_arguments_at_fault(error) {
        tell(format_args!("Check: {names}"));
    }
    if is_about_run(error) {
        tell("Hint: put -- before the command, as in 'coffer-vault run -- ls'.");
    }
    tell("See 'coffer-vault --help'.");
}

/// For other kinds of error clap reports the typed text here instead of a defined name.
fn names_of_arguments_at_fault(error: &clap::Error) -> Option<String> {
    let has_defined_names = matches!(
        error.kind(),
        ErrorKind::MissingRequiredArgument
            | ErrorKind::InvalidValue
            | ErrorKind::ValueValidation
            | ErrorKind::ArgumentConflict
    );
    if !has_defined_names {
        return None;
    }
    let names = match error.get(ContextKind::InvalidArg)? {
        ContextValue::String(name) => name.clone(),
        ContextValue::Strings(names) => names.join(", "),
        _ => return None,
    };
    if names.starts_with("--identity") {
        return Some(format!("{names} or the variable {IDENTITY_VARIABLE}"));
    }
    Some(names)
}

fn is_about_run(error: &clap::Error) -> bool {
    match error.get(ContextKind::Usage) {
        Some(ContextValue::StyledStr(usage)) => usage.to_string().contains(RUN_USAGE),
        _ => false,
    }
}
