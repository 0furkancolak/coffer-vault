//! Hidden input from the terminal.

use std::fs::File;

use age::secrecy::{ExposeSecret, SecretString};
use anyhow::{Context, Result, ensure};

use crate::terminal::{Leftover, SilentTerminal};

const TERMINAL: &str = "/dev/tty";

/// The prompt ends at the first line break. The other lines of a pasted value would then be run
/// by the shell as commands, so they are thrown away and the value is refused.
pub fn value(name: &str) -> Result<String> {
    let mut terminal = SilentTerminal::open().context("cannot read value")?;
    let value = rpassword::prompt_password(format!("Value for {name}: "));
    let leftover = terminal.discard_input().context("cannot read value")?;
    ensure!(
        leftover == Leftover::Nothing,
        "the value has more than one line, nothing was stored; use --from-file or a pipe for it"
    );
    value.context("cannot read value")
}

pub fn current_passphrase() -> Result<SecretString> {
    ask("Passphrase for private key: ")
}

/// Asks twice, because a typing mistake would lock the user out of every vault.
pub fn new_passphrase() -> Result<SecretString> {
    let passphrase = ask("New passphrase: ")?;
    ensure!(!passphrase.expose_secret().is_empty(), "the passphrase is empty");
    let repeated = ask("Repeat new passphrase: ")?;
    ensure!(passphrase.expose_secret() == repeated.expose_secret(), "the passphrases do not match");
    Ok(passphrase)
}

/// The terminal is used even if stdin is a pipe, so `echo value | coffer-vault set NAME` works.
fn ask(prompt: &str) -> Result<SecretString> {
    ensure!(File::open(TERMINAL).is_ok(), "a passphrase is needed, but there is no terminal to ask for it");
    let passphrase = rpassword::prompt_password(prompt).context("cannot read passphrase")?;
    Ok(passphrase.into())
}
