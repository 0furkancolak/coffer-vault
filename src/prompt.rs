//! Hidden input from the terminal.

use std::fs::File;
use std::io;

use age::secrecy::{ExposeSecret, SecretString};
use anyhow::{Context, Result, ensure};

use crate::terminal::{DelayedInterrupt, Leftover, SilentTerminal};

const TERMINAL: &str = "/dev/tty";

pub fn value(name: &str) -> Result<String> {
    let (value, leftover) = read_line(&format!("Value for {name}: ")).context("cannot read value")?;
    ensure!(
        leftover == Leftover::Nothing,
        "the value has more than one line, nothing was stored; use --from-file or a pipe for it"
    );
    Ok(value)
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
    let (passphrase, leftover) = read_line(prompt).context("cannot read passphrase")?;
    ensure!(leftover == Leftover::Nothing, "the passphrase has more than one line");
    Ok(passphrase.into())
}

/// The prompt ends at the first line break. The other lines of a pasted text would then be run
/// by the shell as commands, so they are thrown away here and only reported.
fn read_line(prompt: &str) -> io::Result<(String, Leftover)> {
    // Dropped after the terminal, so an interrupt takes effect once the echo is back.
    let _interrupt = DelayedInterrupt::start()?;
    let mut terminal = SilentTerminal::open()?;
    let line = rpassword::prompt_password(prompt);
    let leftover = terminal.discard_input()?;
    Ok((line?, leftover))
}
