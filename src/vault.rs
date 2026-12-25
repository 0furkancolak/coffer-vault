//! The encrypted file. Its plaintext is a normal `.env` file whose first line is a comment with
//! the recipients, and whose second line may be a comment with change times. age does not reveal
//! recipients, and an edit has to encrypt to all of them again. Keeping the list inside the
//! encrypted part hides it from people without a key.

mod change_times;
#[cfg(test)]
mod tests;

use std::io::Write;

use anyhow::{Context, Result, ensure};

use self::change_times::ChangeTimes;
use crate::dotenv::Document;
use crate::keys::{self, PrivateKey, PublicKey};

pub const MAX_PLAINTEXT_BYTES: u64 = 1024 * 1024;
/// Leaves room for the age header, which grows with every recipient.
pub const MAX_VAULT_BYTES: u64 = 4 * MAX_PLAINTEXT_BYTES;

const RECIPIENTS_PREFIX: &str = "# coffer-vault recipients: ";

pub struct Vault {
    pub recipients: Vec<PublicKey>,
    pub document: Document,
    change_times: ChangeTimes,
}

impl Vault {
    pub fn new(recipients: Vec<PublicKey>, document: Document) -> Self {
        let nothing = Document::empty();
        let change_times = ChangeTimes::default().after_change(&nothing, &document);
        Self { recipients, document, change_times }
    }

    pub fn with_document(self, document: Document) -> Self {
        let change_times = self.change_times.after_change(&self.document, &document);
        Self { recipients: self.recipients, document, change_times }
    }

    pub fn with_recipients(self, recipients: Vec<PublicKey>) -> Self {
        Self { recipients, ..self }
    }

    /// Seconds since 1970, if the value changed since times are kept.
    pub fn changed_at(&self, name: &str) -> Option<u64> {
        self.change_times.of(name)
    }

    pub fn seal(&self) -> Result<Vec<u8>> {
        ensure!(!self.recipients.is_empty(), "a vault needs at least one recipient");
        keys::ensure_same_kind(&self.recipients)?;
        let payload = self.payload();
        ensure!(payload.len() as u64 <= MAX_PLAINTEXT_BYTES, "vault would be larger than 1 MiB");

        let encryptor = age::Encryptor::with_recipients(self.recipients.iter().map(PublicKey::as_recipient))?;
        let mut ciphertext = Vec::new();
        let mut writer = encryptor.wrap_output(&mut ciphertext)?;
        writer.write_all(payload.as_bytes())?;
        writer.finish()?;
        Ok(ciphertext)
    }

    pub fn open(ciphertext: &[u8], key: &PrivateKey) -> Result<Self> {
        let payload = key.decrypt(ciphertext).context("cannot decrypt vault")?;
        let payload = String::from_utf8(payload).ok().context("vault content is not text")?;
        let (recipients, rest) = split_recipients(&payload)
            .context("vault has no recipient list, it was not made by coffer-vault")?;
        let (change_times, text) = split_change_times(rest);
        Ok(Self {
            recipients: keys::parse_public_keys(&recipients)?,
            document: Document::parse(text.to_owned()).context("vault content is not a valid .env file")?,
            change_times,
        })
    }

    fn payload(&self) -> String {
        let recipients: Vec<String> = self.recipients.iter().map(ToString::to_string).collect();
        let change_times = self.change_times.to_line();
        format!("{RECIPIENTS_PREFIX}{}\n{change_times}{}", recipients.join(" "), self.document.text())
    }
}

/// Drops the lines that this program adds from the top of a text that came out of a vault, so
/// that encrypting it again does not pile them up as comments.
pub fn without_header_lines(mut text: &str) -> &str {
    while text.starts_with(RECIPIENTS_PREFIX) || text.starts_with(change_times::PREFIX) {
        text = text.split_once('\n').map_or("", |(_, rest)| rest);
    }
    text
}

fn split_recipients(payload: &str) -> Option<(Vec<String>, &str)> {
    let (first_line, rest) = payload.split_once('\n')?;
    let recipients = first_line.strip_prefix(RECIPIENTS_PREFIX)?;
    Some((recipients.split_whitespace().map(str::to_owned).collect(), rest))
}

fn split_change_times(text: &str) -> (ChangeTimes, &str) {
    let parse = || {
        let (first_line, rest) = text.split_once('\n')?;
        Some((ChangeTimes::from_line(first_line)?, rest))
    };
    parse().unwrap_or((ChangeTimes::default(), text))
}
