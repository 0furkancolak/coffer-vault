//! Public and private age keys of both kinds.

#[cfg(test)]
mod tests;

use std::fmt;

use age::cli_common::{StdinGuard, read_recipients};
use age::secrecy::{ExposeSecret, SecretString};
use age::{pq, x25519};
use anyhow::{Context, Result, anyhow, ensure};

const AGE_FILE_START: &[u8] = b"age-encryption.org/v1\n";
const HYBRID_PREFIX: &str = "age1pq1";
const CLASSIC_PREFIX: &str = "age1";
const CLASSIC_LENGTH: usize = 62;
const HYBRID_PRIVATE_PREFIX: &str = "AGE-SECRET-KEY-PQ-1";

pub fn is_age_file(contents: &[u8]) -> bool {
    contents.starts_with(AGE_FILE_START)
}

/// age refuses to mix the two kinds in one file, because one classic recipient would take away
/// the protection against quantum computers from all the others.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Hybrid,
    Classic,
}

pub struct PublicKey {
    text: String,
    kind: Kind,
    recipient: Box<dyn age::Recipient + Send>,
}

impl PublicKey {
    /// Errors do not repeat the text, in case a private key was passed by mistake.
    pub fn parse(text: &str) -> Result<Self> {
        let text = text.trim();
        let (kind, recipient) = if text.starts_with(HYBRID_PREFIX) {
            let recipient: pq::Recipient = text.parse().map_err(|reason| anyhow!("{reason}"))?;
            (Kind::Hybrid, Box::new(recipient) as Box<dyn age::Recipient + Send>)
        } else {
            (Kind::Classic, parse_classic(text)?)
        };
        Ok(Self { text: text.to_owned(), kind, recipient })
    }

    pub fn as_recipient(&self) -> &dyn age::Recipient {
        self.recipient.as_ref()
    }
}

/// Goes through the entry point that the library keeps for recipients that already exist.
fn parse_classic(text: &str) -> Result<Box<dyn age::Recipient + Send>> {
    ensure!(text.starts_with(CLASSIC_PREFIX) && text.len() == CLASSIC_LENGTH, "it is not an age1 key");
    let mut no_stdin = StdinGuard::new(false);
    let recipients = read_recipients(vec![text.to_owned()], vec![], vec![], None, &mut no_stdin);
    recipients.ok().and_then(|mut recipients| recipients.pop()).context("invalid classic age1 key")
}

impl PartialEq for PublicKey {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl fmt::Display for PublicKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

pub fn parse_public_keys(texts: &[String]) -> Result<Vec<PublicKey>> {
    let parse = |(index, text): (usize, &String)| {
        PublicKey::parse(text).with_context(|| format!("recipient {} is not an age public key", index + 1))
    };
    texts.iter().enumerate().map(parse).collect()
}

pub fn ensure_same_kind(keys: &[PublicKey]) -> Result<()> {
    ensure!(
        keys.windows(2).all(|pair| pair[0].kind == pair[1].kind),
        "classic age1 keys and post-quantum age1pq keys cannot be mixed in one vault"
    );
    Ok(())
}

/// It has no `Debug` so that a private key cannot be printed by accident.
pub enum PrivateKey {
    Hybrid(pq::Identity),
    Classic(x25519::Identity),
}

impl PrivateKey {
    /// New keys are always post-quantum. Classic ones are only read.
    pub fn generate() -> Self {
        Self::Hybrid(pq::Identity::generate())
    }

    pub fn parse(text: &str) -> Result<Self> {
        let parsed = if text.starts_with(HYBRID_PRIVATE_PREFIX) {
            text.parse().map(Self::Hybrid)
        } else {
            text.parse().map(Self::Classic)
        };
        parsed.map_err(|reason| anyhow!("not an AGE-SECRET-KEY: {reason}"))
    }

    pub fn to_public(&self) -> Result<PublicKey> {
        match self {
            Self::Hybrid(identity) => PublicKey::parse(&identity.to_public().to_string()),
            Self::Classic(identity) => PublicKey::parse(&identity.to_public().to_string()),
        }
    }

    /// The text for the private key file.
    pub fn to_file_text(&self) -> Result<SecretString> {
        let secret = match self {
            Self::Hybrid(identity) => identity.to_string(),
            Self::Classic(identity) => identity.to_string(),
        };
        Ok(format!("# public key: {}\n{}\n", self.to_public()?, secret.expose_secret()).into())
    }

    pub fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>, age::DecryptError> {
        match self {
            Self::Hybrid(identity) => age::decrypt(identity, ciphertext),
            Self::Classic(identity) => age::decrypt(identity, ciphertext),
        }
    }
}
