//! Checks that run before something is replaced or deleted.

use std::collections::HashSet;

use age::pq::{Identity, Recipient};
use anyhow::{Context, Result, ensure};

use crate::vault::Vault;

pub fn ensure_no_lost_recipients(current: &[Recipient], new: &[Recipient]) -> Result<()> {
    let kept: HashSet<String> = new.iter().map(ToString::to_string).collect();
    let lost = current.iter().filter(|recipient| !kept.contains(&recipient.to_string())).count();
    ensure!(
        lost == 0,
        "{lost} current recipients would lose access; add them with --recipient or use --drop-recipients"
    );
    Ok(())
}

/// Plaintext is deleted, or a vault replaced, only if the user can read the result.
pub fn ensure_recoverable(ciphertext: &[u8], original: &Vault, identity: &Identity) -> Result<()> {
    let reopened = Vault::open(ciphertext, identity).context(
        "your own key could not open the new vault; add it with --recipient (encrypt also has --keep-source)",
    )?;
    ensure!(reopened.document.text() == original.document.text(), "vault content differs from the source");
    Ok(())
}
