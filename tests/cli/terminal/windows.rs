use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, PipeReader, PipeWriter, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::{CommandExt, ExitStatusExt};
use std::process::{Command, ExitStatus};
use std::ptr::{null, null_mut};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Console::{COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON};
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DETACHED_PROCESS, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, InitializeProcThreadAttributeList,
    PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOEXW,
    TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};

use super::Session;
use crate::project::probe;

const PATIENCE: Duration = Duration::from_secs(60);
/// Keys that arrive together count as pasted text, so there is a pause between the steps.
const PAUSE_BETWEEN_STEPS: Duration = Duration::from_millis(150);
/// Wide enough that no message is broken into two lines.
const SIZE: COORD = COORD { X: 240, Y: 40 };

/// Answers each prompt in turn, then waits for the command to end.
pub fn run_on_terminal(command: Command, answers: &[(&str, &str)]) -> Session {
    let output = tempfile::NamedTempFile::new().unwrap().into_temp_path();
    let mut saving = Command::new(probe());
    saving.arg("save-output").arg(&output).arg(command.get_program()).args(command.get_args());
    saving.current_dir(command.get_current_dir().unwrap());
    saving.envs(command.get_envs().map(|(name, value)| (name, value.unwrap())));

    let lines: Vec<(&str, String)> =
        answers.iter().map(|(prompt, answer)| (*prompt, format!("{answer}\n"))).collect();
    let steps: Vec<(&str, &str)> = lines.iter().map(|(prompt, line)| (*prompt, line.as_str())).collect();
    let mut session = press_keys(saving, &steps);
    session.stdout = fs::read_to_string(&output).unwrap();
    session
}

/// Runs a full-screen program: waits for each text and then sends the keys exactly as given,
/// except that the Enter key is a carriage return.
pub fn press_keys(command: Command, steps: &[(&str, &str)]) -> Session {
    let (program_input, mut keys) = io::pipe().unwrap();
    let (output, program_output) = io::pipe().unwrap();
    let console = Console::open(program_input, program_output);
    let process = console.start(&command);

    let mut screen = Screen::read_from(output);
    for (prompt, step) in steps {
        screen.wait_for(prompt.trim_end(), &process);
        thread::sleep(PAUSE_BETWEEN_STEPS);
        keys.write_all(step.replace('\n', "\r").as_bytes()).unwrap();
    }
    let status = process.wait();
    // Writes the last changes and ends the output.
    drop(console);
    Session { status, screen: screen.read_to_end(), stdout: String::new() }
}

/// Gives a command no terminal at all, even if the tests were started from one.
pub fn detach_from_terminal(command: &mut Command) {
    command.creation_flags(DETACHED_PROCESS);
}

struct Screen {
    text: String,
    chunks: Receiver<Vec<u8>>,
}

impl Screen {
    /// The output has to be read all the time, because the console waits for its reader.
    fn read_from(mut output: PipeReader) -> Self {
        let (sender, chunks) = channel();
        thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(length @ 1..) = output.read(&mut buffer) {
                if sender.send(buffer[..length].to_vec()).is_err() {
                    return;
                }
            }
        });
        Self { text: String::new(), chunks }
    }

    fn wait_for(&mut self, prompt: &str, process: &Process) {
        let seen = self.text.len();
        let deadline = Instant::now() + PATIENCE;
        while !self.text[seen..].contains(prompt) {
            match self.chunks.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(chunk) => self.append(&chunk),
                Err(_) => {
                    process.kill();
                    panic!("waited in vain for {prompt:?}: {}", self.text);
                }
            }
        }
    }

    fn read_to_end(mut self) -> String {
        while let Ok(chunk) = self.chunks.recv_timeout(PATIENCE) {
            self.append(&chunk);
        }
        self.text
    }

    fn append(&mut self, chunk: &[u8]) {
        self.text.push_str(&String::from_utf8_lossy(chunk));
    }
}

struct Console(HPCON);

impl Console {
    fn open(input: PipeReader, output: PipeWriter) -> Self {
        let mut console = 0;
        // SAFETY: both pipes are open. The console keeps its own copies of them.
        let result = unsafe {
            CreatePseudoConsole(SIZE, input.as_raw_handle(), output.as_raw_handle(), 0, &mut console)
        };
        assert_eq!(result, 0);
        Self(console)
    }

    /// The standard library cannot start a process on another console yet.
    fn start(&self, command: &Command) -> Process {
        let mut command_line = to_wide(&command_line_of(command));
        let environment = environment_of(command);
        let directory = to_wide(command.get_current_dir().unwrap().as_os_str());
        let mut attributes = [0_usize; 32];
        let mut attributes_length = size_of_val(&attributes);
        let mut startup = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        // Without these the process would get the handles of the test program.
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.StartupInfo.hStdInput = INVALID_HANDLE_VALUE;
        startup.StartupInfo.hStdOutput = INVALID_HANDLE_VALUE;
        startup.StartupInfo.hStdError = INVALID_HANDLE_VALUE;
        startup.lpAttributeList = attributes.as_mut_ptr().cast();
        let mut process = PROCESS_INFORMATION::default();
        // SAFETY: the texts end with a zero, the list has room for one attribute, and everything
        // lives until the process was started. Both new handles belong to nobody else.
        unsafe {
            let list = startup.lpAttributeList;
            assert_ne!(InitializeProcThreadAttributeList(list, 1, 0, &mut attributes_length), 0);
            let updated = UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                self.0 as *const _,
                size_of::<HPCON>(),
                null_mut(),
                null(),
            );
            assert_ne!(updated, 0);
            let started = CreateProcessW(
                null(),
                command_line.as_mut_ptr(),
                null(),
                null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                environment.as_ptr().cast(),
                directory.as_ptr(),
                &startup.StartupInfo,
                &mut process,
            );
            assert_ne!(started, 0, "{}", io::Error::last_os_error());
            DeleteProcThreadAttributeList(list);
            CloseHandle(process.hThread);
            Process(OwnedHandle::from_raw_handle(process.hProcess))
        }
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        // SAFETY: the console is closed only here.
        unsafe { ClosePseudoConsole(self.0) };
    }
}

struct Process(OwnedHandle);

impl Process {
    fn wait(&self) -> ExitStatus {
        let mut code = 0;
        // SAFETY: the handle is open, and the code is written to `code`.
        unsafe {
            if WaitForSingleObject(self.0.as_raw_handle(), PATIENCE.as_millis() as u32) != WAIT_OBJECT_0 {
                self.kill();
                panic!("the program did not end");
            }
            assert_ne!(GetExitCodeProcess(self.0.as_raw_handle(), &mut code), 0);
        }
        ExitStatus::from_raw(code)
    }

    fn kill(&self) {
        // SAFETY: the handle is open.
        unsafe { TerminateProcess(self.0.as_raw_handle(), 1) };
    }
}

/// Enough for the arguments of these tests, which contain no quotes.
fn command_line_of(command: &Command) -> OsString {
    let mut line = OsString::new();
    for part in std::iter::once(command.get_program()).chain(command.get_args()) {
        assert!(!part.as_encoded_bytes().contains(&b'"') && !part.as_encoded_bytes().ends_with(b"\\"));
        line.push("\"");
        line.push(part);
        line.push("\" ");
    }
    line
}

fn environment_of(command: &Command) -> Vec<u16> {
    let mut variables: BTreeMap<OsString, OsString> = std::env::vars_os().collect();
    variables.extend(command.get_envs().map(|(name, value)| (name.to_owned(), value.unwrap().to_owned())));
    let mut block = Vec::new();
    for (name, value) in variables {
        block.extend(name.encode_wide().chain(['=' as u16]).chain(value.encode_wide()).chain([0]));
    }
    block.push(0);
    block
}

fn to_wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}
