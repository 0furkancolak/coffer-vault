//! Runs a command on a pseudo terminal, because passphrases are only read from one.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(60);

pub struct Session {
    pub status: ExitStatus,
    /// Everything the terminal showed, including stderr.
    pub screen: String,
    pub stdout: String,
}

/// Answers each prompt in turn, then waits for the command to end.
pub fn run_on_terminal(command: Command, answers: &[(&str, &str)]) -> Session {
    let lines: Vec<(&str, String)> =
        answers.iter().map(|(prompt, answer)| (*prompt, format!("{answer}\n"))).collect();
    let steps: Vec<(&str, &str)> = lines.iter().map(|(prompt, line)| (*prompt, line.as_str())).collect();
    run(command, &steps, Stdout::Captured)
}

/// Runs a full-screen program: waits for each text and then sends the keys exactly as given.
pub fn press_keys(command: Command, steps: &[(&str, &str)]) -> Session {
    run(command, steps, Stdout::Terminal)
}

#[derive(PartialEq, Eq)]
enum Stdout {
    Terminal,
    Captured,
}

fn run(mut command: Command, steps: &[(&str, &str)], stdout_target: Stdout) -> Session {
    let (terminal, program_side) = open_terminal();
    let stdout = match stdout_target {
        Stdout::Terminal => program_side.try_clone().unwrap().into(),
        Stdout::Captured => Stdio::piped(),
    };
    command.stdin(program_side.try_clone().unwrap()).stderr(program_side).stdout(stdout);
    // SAFETY: only async-signal-safe calls run between fork and exec.
    unsafe {
        command.pre_exec(become_terminal_owner);
    }
    let mut child = command.spawn().unwrap();
    // Closes this process's copy of the program side, so that reading ends with the program.
    drop(command);

    let mut screen = Screen { terminal, text: String::new(), deadline: Instant::now() + PATIENCE };
    for (prompt, keys) in steps {
        screen.wait_for_prompt(prompt, &mut child);
        write!(screen.terminal, "{keys}").unwrap();
    }
    while screen.read_more(&mut child) {}

    let mut stdout = String::new();
    if let Some(mut captured) = child.stdout.take() {
        captured.read_to_string(&mut stdout).unwrap();
    }
    Session { status: child.wait().unwrap(), screen: screen.text, stdout }
}

/// Gives a command no terminal at all, even if the tests were started from one.
pub fn detach_from_terminal(command: &mut Command) {
    // SAFETY: setsid is async-signal-safe.
    unsafe {
        command.pre_exec(start_session);
    }
}

struct Screen {
    terminal: File,
    text: String,
    deadline: Instant,
}

impl Screen {
    /// An answer sent while the terminal still echoes would show up on the screen, which is not
    /// what happens to a person typing.
    fn wait_for_prompt(&mut self, prompt: &str, child: &mut Child) {
        let seen = self.text.len();
        while !self.text[seen..].contains(prompt) {
            assert!(self.read_more(child), "ended before {prompt:?}: {}", self.text);
        }
        while is_echoing(&self.terminal) {
            self.check_patience(child);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Returns `false` once the program side is closed.
    fn read_more(&mut self, child: &mut Child) -> bool {
        while !is_readable(&self.terminal) {
            self.check_patience(child);
        }
        let mut buffer = [0; 4096];
        // Linux reports a closed terminal as an error, macOS as the end of the file.
        let length = self.terminal.read(&mut buffer).unwrap_or(0);
        self.text.push_str(&String::from_utf8_lossy(&buffer[..length]));
        length > 0
    }

    fn check_patience(&self, child: &mut Child) {
        if Instant::now() > self.deadline {
            child.kill().unwrap();
            panic!("timed out: {}", self.text);
        }
    }
}

fn open_terminal() -> (File, OwnedFd) {
    let (mut terminal, mut program_side) = (-1, -1);
    let mut size = libc::winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 };
    // SAFETY: openpty fills in two descriptors that are owned here afterwards.
    unsafe {
        let result = libc::openpty(
            &mut terminal,
            &mut program_side,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut size,
        );
        assert_eq!(result, 0, "{}", io::Error::last_os_error());
        libc::fcntl(terminal, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(program_side, libc::F_SETFD, libc::FD_CLOEXEC);
        (File::from_raw_fd(terminal), OwnedFd::from_raw_fd(program_side))
    }
}

fn start_session() -> io::Result<()> {
    // SAFETY: takes no arguments and touches no memory.
    if unsafe { libc::setsid() } == -1 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

fn become_terminal_owner() -> io::Result<()> {
    start_session()?;
    // SAFETY: standard input is the terminal, and this request takes no pointer.
    let result = unsafe { libc::ioctl(libc::STDIN_FILENO, libc::TIOCSCTTY as _, 0) };
    if result == -1 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

fn is_echoing(terminal: &File) -> bool {
    let mut settings = std::mem::MaybeUninit::<libc::termios>::uninit();
    // SAFETY: tcgetattr fills in the settings when it returns zero.
    unsafe {
        assert_eq!(libc::tcgetattr(terminal.as_raw_fd(), settings.as_mut_ptr()), 0);
        settings.assume_init().c_lflag & libc::ECHO != 0
    }
}

fn is_readable(terminal: &File) -> bool {
    let mut request = libc::pollfd { fd: terminal.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    let milliseconds = 100;
    // SAFETY: the pointer refers to exactly one request.
    unsafe { libc::poll(&mut request, 1, milliseconds) > 0 }
}
