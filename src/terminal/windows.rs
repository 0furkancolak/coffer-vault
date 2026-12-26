use std::fs::File;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicU32, Ordering};

use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Console::{
    ENABLE_PROCESSED_INPUT, FlushConsoleInputBuffer, GetConsoleMode, INPUT_RECORD, KEY_EVENT,
    ReadConsoleInputW, SetConsoleCtrlHandler, SetConsoleMode,
};
use windows_sys::Win32::System::Threading::WaitForSingleObject;

use super::Leftover;

const TERMINAL: &str = "CONIN$";
/// How long the terminal has to stay silent before a paste counts as finished.
const SILENCE_IN_MILLISECONDS: u32 = 100;
const EVENTS_PER_READ: usize = 128;

/// What `restore_before_the_end` has to put back.
static ORIGINAL_MODE: AtomicU32 = AtomicU32::new(0);

pub fn is_available() -> bool {
    open_terminal().is_ok()
}

fn open_terminal() -> io::Result<File> {
    File::options().read(true).write(true).open(TERMINAL)
}

/// Turns the echo off until it is dropped. A prompt that restores the settings it found then
/// leaves the echo off, so the rest of a paste cannot show up between the prompt and `discard_input`.
pub struct SilentTerminal {
    terminal: File,
    original: u32,
}

impl SilentTerminal {
    pub fn open() -> io::Result<Self> {
        let terminal = open_terminal()?;
        let mut original = 0;
        // SAFETY: the handle is open, and the mode is written to `original`.
        check(unsafe { GetConsoleMode(terminal.as_raw_handle(), &mut original) })?;
        ORIGINAL_MODE.store(original, Ordering::SeqCst);
        // SAFETY: the handler is a function that lives as long as the program.
        check(unsafe { SetConsoleCtrlHandler(Some(restore_before_the_end), 1) })?;
        let silent = Self { terminal, original };
        // SAFETY: the handle is open.
        check(unsafe { SetConsoleMode(silent.handle(), ENABLE_PROCESSED_INPUT) })?;
        Ok(silent)
    }

    /// Reads and forgets everything that is waiting. Line breaks alone do not count as text.
    pub fn discard_input(&mut self) -> io::Result<Leftover> {
        let mut leftover = Leftover::Nothing;
        while self.has_input()? {
            if self.read_events()?.iter().any(is_text) {
                leftover = Leftover::MoreText;
            }
        }
        Ok(leftover)
    }

    fn has_input(&self) -> io::Result<bool> {
        // SAFETY: the handle is open.
        match unsafe { WaitForSingleObject(self.handle(), SILENCE_IN_MILLISECONDS) } {
            WAIT_OBJECT_0 => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            _ => Err(io::Error::last_os_error()),
        }
    }

    fn read_events(&self) -> io::Result<Vec<INPUT_RECORD>> {
        let mut events = vec![INPUT_RECORD::default(); EVENTS_PER_READ];
        let mut count = 0;
        // SAFETY: the buffer has room for the given number of events.
        check(unsafe {
            ReadConsoleInputW(self.handle(), events.as_mut_ptr(), EVENTS_PER_READ as u32, &mut count)
        })?;
        events.truncate(count as usize);
        Ok(events)
    }

    fn handle(&self) -> HANDLE {
        self.terminal.as_raw_handle()
    }
}

impl Drop for SilentTerminal {
    fn drop(&mut self) {
        // There is no better reaction to a failure here than leaving the terminal as it is.
        // SAFETY: the handle is open, and the handler was added by `open`.
        unsafe {
            FlushConsoleInputBuffer(self.handle());
            SetConsoleMode(self.handle(), self.original);
            SetConsoleCtrlHandler(Some(restore_before_the_end), 0);
        }
    }
}

fn is_text(event: &INPUT_RECORD) -> bool {
    if u32::from(event.EventType) != KEY_EVENT {
        return false;
    }
    // SAFETY: the type says that this is a key event, and every value of the character is valid.
    let (is_pressed, character) =
        unsafe { (event.Event.KeyEvent.bKeyDown != 0, event.Event.KeyEvent.uChar.UnicodeChar) };
    is_pressed && ![0, u16::from(b'\r'), u16::from(b'\n')].contains(&character)
}

/// Windows calls this on a thread of its own when the user presses Ctrl+C. The default action
/// follows and ends the program, so nothing else would give the echo back to the shell.
unsafe extern "system" fn restore_before_the_end(_event: u32) -> i32 {
    const NOT_HANDLED: i32 = 0;
    if let Ok(terminal) = open_terminal() {
        // SAFETY: the handle is open.
        unsafe {
            FlushConsoleInputBuffer(terminal.as_raw_handle());
            SetConsoleMode(terminal.as_raw_handle(), ORIGINAL_MODE.load(Ordering::SeqCst));
        }
    }
    NOT_HANDLED
}

fn check(succeeded: i32) -> io::Result<()> {
    if succeeded == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
