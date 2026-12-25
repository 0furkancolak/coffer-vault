use std::fmt::Display;
use std::io::{self, Write};

/// Writes a message for the user to stderr. A failure is ignored: `eprintln!` would panic and
/// stop the work halfway, for example between writing a vault and deleting its plaintext.
pub fn tell(message: impl Display) {
    let _ = writeln!(io::stderr(), "{message}");
}
