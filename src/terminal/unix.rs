use std::fs::File;
use std::io::{self, Read};
use std::mem::MaybeUninit;
use std::os::fd::AsRawFd;

use super::Leftover;

const TERMINAL: &str = "/dev/tty";
/// How long the terminal has to stay silent before a paste counts as finished.
const SILENCE_IN_TENTHS_OF_A_SECOND: libc::cc_t = 1;

pub fn is_available() -> bool {
    File::open(TERMINAL).is_ok()
}

/// Turns the echo off until it is dropped. A prompt that restores the settings it found then
/// leaves the echo off, so the rest of a paste cannot show up between the prompt and `discard_input`.
pub struct SilentTerminal {
    terminal: File,
    original: libc::termios,
    /// Dropped after the terminal was restored, so an interrupt takes effect once the echo is back.
    _interrupt: DelayedInterrupt,
}

impl SilentTerminal {
    pub fn open() -> io::Result<Self> {
        let interrupt = DelayedInterrupt::start()?;
        let terminal = File::open(TERMINAL)?;
        let original = settings_of(&terminal)?;
        let mut silent = original;
        silent.c_lflag &= !(libc::ECHO | libc::ECHONL | libc::ICANON | libc::ISIG);
        silent.c_cc[libc::VMIN] = 0;
        silent.c_cc[libc::VTIME] = SILENCE_IN_TENTHS_OF_A_SECOND;
        apply(&terminal, libc::TCSANOW, &silent)?;
        Ok(Self { terminal, original, _interrupt: interrupt })
    }

    /// Reads and forgets everything that is waiting. Line breaks alone do not count as text.
    pub fn discard_input(&mut self) -> io::Result<Leftover> {
        let mut leftover = Leftover::Nothing;
        let mut buffer = [0; 1024];
        loop {
            let length = self.terminal.read(&mut buffer)?;
            if length == 0 {
                return Ok(leftover);
            }
            if buffer[..length].iter().any(|byte| !matches!(byte, b'\r' | b'\n')) {
                leftover = Leftover::MoreText;
            }
        }
    }
}

impl Drop for SilentTerminal {
    fn drop(&mut self) {
        // There is no better reaction to a failure here than leaving the terminal as it is.
        let _ = apply(&self.terminal, libc::TCSAFLUSH, &self.original);
    }
}

/// Holds back SIGINT until it is dropped. A prompt answers Ctrl+C by ending the process with that
/// signal, and `SilentTerminal` would then have no chance to restore the terminal.
struct DelayedInterrupt {
    original: libc::sigset_t,
}

impl DelayedInterrupt {
    fn start() -> io::Result<Self> {
        let mut interrupt = MaybeUninit::uninit();
        let mut original = MaybeUninit::uninit();
        // SAFETY: sigemptyset fills in the first set, pthread_sigmask the second if it returns zero.
        unsafe {
            libc::sigemptyset(interrupt.as_mut_ptr());
            libc::sigaddset(interrupt.as_mut_ptr(), libc::SIGINT);
            match libc::pthread_sigmask(libc::SIG_BLOCK, interrupt.as_ptr(), original.as_mut_ptr()) {
                0 => Ok(Self { original: original.assume_init() }),
                error => Err(io::Error::from_raw_os_error(error)),
            }
        }
    }
}

impl Drop for DelayedInterrupt {
    fn drop(&mut self) {
        // SAFETY: the set was filled in by `start`. A signal that arrived meanwhile takes effect here.
        unsafe {
            libc::pthread_sigmask(libc::SIG_SETMASK, &raw const self.original, std::ptr::null_mut());
        }
    }
}

fn settings_of(terminal: &File) -> io::Result<libc::termios> {
    let mut settings = MaybeUninit::uninit();
    // SAFETY: the pointer is valid for writes, and the settings are used only if they were filled in.
    unsafe {
        if libc::tcgetattr(terminal.as_raw_fd(), settings.as_mut_ptr()) == -1 {
            return Err(io::Error::last_os_error());
        }
        Ok(settings.assume_init())
    }
}

fn apply(terminal: &File, when: libc::c_int, settings: &libc::termios) -> io::Result<()> {
    // SAFETY: the pointer refers to complete settings that outlive the call.
    let result = unsafe { libc::tcsetattr(terminal.as_raw_fd(), when, settings) };
    if result == -1 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
