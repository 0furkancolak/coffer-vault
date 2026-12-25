//! Random values from the operating system.

#[cfg(test)]
mod tests;

use anyhow::{Result, anyhow};
use clap::ValueEnum;

#[derive(Clone, Copy, ValueEnum)]
pub enum Alphabet {
    /// Letters and digits
    Alphanumeric,
    /// 0-9 and a-f
    Hex,
    /// Letters, digits, - and _
    UrlSafe,
    /// Letters, digits and punctuation
    Symbols,
}

impl Alphabet {
    fn characters(self) -> Vec<u8> {
        let is_member = |byte: &u8| match self {
            Self::Alphanumeric => byte.is_ascii_alphanumeric(),
            Self::Hex => byte.is_ascii_digit() || (b'a'..=b'f').contains(byte),
            Self::UrlSafe => byte.is_ascii_alphanumeric() || b"-_".contains(byte),
            Self::Symbols => byte.is_ascii_graphic(),
        };
        (0..=u8::MAX).filter(is_member).collect()
    }
}

pub fn text(alphabet: Alphabet, length: usize) -> Result<String> {
    let characters = alphabet.characters();
    // Bytes past the last full round of the alphabet would favour its first characters.
    let usable_bytes = 256 - 256 % characters.len();
    let mut text = String::with_capacity(length);
    let mut buffer = [0; 64];
    while text.len() < length {
        getrandom::fill(&mut buffer).map_err(|error| anyhow!("no random numbers available: {error}"))?;
        let usable = buffer.iter().map(|&byte| usize::from(byte)).filter(|&byte| byte < usable_bytes);
        let missing = length - text.len();
        text.extend(usable.take(missing).map(|byte| char::from(characters[byte % characters.len()])));
    }
    Ok(text)
}
