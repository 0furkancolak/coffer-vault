//! Keeps what was typed or pasted after a hidden prompt away from the screen and the shell.

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::{SilentTerminal, is_available};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{SilentTerminal, is_available};

#[derive(PartialEq, Eq)]
pub enum Leftover {
    Nothing,
    MoreText,
}
