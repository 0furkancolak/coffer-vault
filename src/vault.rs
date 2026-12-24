//! The encrypted file. Its plaintext is a normal `.env` file whose first line is a comment with
//! the recipients. age does not reveal recipients, and an edit has to encrypt to all of them
//! again. Keeping the list inside the encrypted part hides it from people without a key.

#[cfg(test)]
mod tests;

use std::io::Write;

use age::pq::{Identity, Recipient};
use anyhow::{Context, Result, ensure};

use crate::dotenv::Document;
use crate::identity;

pub const MAX_PLAINTEXT_BYTES: u64 = 1024 * 1024;
/// Leaves room for the age header, which grows with every recipient.
pub const MAX_VAULT_BYTES: u64 = 4 * MAX_PLAINTEXT_BYTES;

const RECIPIENTS_PREFIX: &str = "# coffer-vault recipients: ";

pub struct Vault {
    pub recipients: Vec<Recipient>,
    pub document: Document,
}

impl Vault {
    pub fn seal(&self) -> Result<Vec<u8>> {
        let payload = self.payload();
        ensure!(payload.len() as u64 <= MAX_PLAINTEXT_BYTES, "vault would be larger than 1 MiB");

        let recipients = self.recipients.iter().map(|recipient| recipient as &dyn age::Recipient);
        let encryptor = age::Encryptor::with_recipients(recipients)?;
        let mut ciphertext = Vec::new();
        let mut writer = encryptor.wrap_output(&mut ciphertext)?;
        writer.write_all(payload.as_bytes())?;
        writer.finish()?;
        Ok(ciphertext)
    }

    pub fn open(ciphertext: &[u8], identity: &Identity) -> Result<Self> {
        let payload = age::decrypt(identity, ciphertext).context("cannot decrypt vault")?;
        let payload = String::from_utf8(payload).ok().context("vault content is not text")?;
        let (recipients, text) = split_payload(&payload)
            .context("vault has no recipient list, it was not made by coffer-vault")?;
        Ok(Self {
            recipients: identity::parse_recipients(&recipients)?,
            document: Document::parse(text.to_owned()).context("vault content is not a valid .env file")?,
        })
    }

    fn payload(&self) -> String {
        let recipients: Vec<String> = self.recipients.iter().map(ToString::to_string).collect();
        format!("{RECIPIENTS_PREFIX}{}\n{}", recipients.join(" "), self.document.text())
    }
}

/// Drops recipient lines from the top of a text that came out of a vault, so that encrypting it
/// again does not pile them up as comments.
pub fn without_recipient_lines(mut text: &str) -> &str {
    while text.starts_with(RECIPIENTS_PREFIX) {
        text = text.split_once('\n').map_or("", |(_, rest)| rest);
    }
    text
}

fn split_payload(payload: &str) -> Option<(Vec<String>, &str)> {
    let (first_line, text) = payload.split_once('\n')?;
    let recipients = first_line.strip_prefix(RECIPIENTS_PREFIX)?;
    Some((recipients.split_whitespace().map(str::to_owned).collect(), text))
}
