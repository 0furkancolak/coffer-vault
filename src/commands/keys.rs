//! The user's own key.

use std::io::{self, Write};

use anyhow::Result;

use super::Session;
use crate::identity::{self, Protection};
use crate::messages::tell;

pub fn init(session: &Session, protection: Protection) -> Result<()> {
    let recipient = identity::create(&session.identity_path, protection)?;
    tell(format_args!("Private key written to {}. Public key:", session.identity_path.display()));
    writeln!(io::stdout(), "{recipient}")?;
    Ok(())
}

pub fn protect(session: &Session) -> Result<()> {
    identity::protect(&session.identity_path)?;
    tell(format_args!("Private key {} is protected with a passphrase.", session.identity_path.display()));
    Ok(())
}

pub fn public_key(session: &Session) -> Result<()> {
    writeln!(io::stdout(), "{}", session.identity()?.to_public()?)?;
    Ok(())
}
