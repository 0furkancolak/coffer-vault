use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::ptr::null;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
};

use super::LaunchError;

const FAILURE: i32 = 1;
const DEFAULT_ENDINGS: &str = ".COM;.EXE;.BAT;.CMD";

/// Windows cannot turn a process into another one. This one stays until the command ends, passes
/// its exit code on and takes it along when it is killed. Returns only if the command cannot start.
pub fn replace_process(
    program: &OsString,
    arguments: &[OsString],
    variables: BTreeMap<String, String>,
) -> LaunchError {
    match run_to_end(program, arguments, variables) {
        Ok(status) => std::process::exit(status.code().unwrap_or(FAILURE)),
        Err(error) => LaunchError(error),
    }
}

fn run_to_end(
    program: &OsStr,
    arguments: &[OsString],
    variables: BTreeMap<String, String>,
) -> io::Result<ExitStatus> {
    let job = Job::new()?;
    leave_console_events_to_the_command()?;
    // The variables and their copies are dropped in there, which clears them.
    let mut child = start(program, arguments, variables)?;
    if let Err(error) = job.add(&child) {
        child.kill()?;
        return Err(error);
    }
    let status = child.wait()?;
    // Whatever the command left running on purpose may go on, as on the other systems.
    job.set_limits(0)?;
    Ok(status)
}

fn start(program: &OsStr, arguments: &[OsString], variables: BTreeMap<String, String>) -> io::Result<Child> {
    Command::new(find_program(program)).args(arguments).envs(variables).spawn()
}

/// The system only looks for `.exe` files, but `npm` and many others are `.cmd` files.
fn find_program(program: &OsStr) -> OsString {
    let endings = env::var("PATHEXT").unwrap_or_else(|_| DEFAULT_ENDINGS.into());
    let has_directory = Path::new(program).parent().is_some_and(|parent| !parent.as_os_str().is_empty());
    let search_path = env::var_os("PATH").unwrap_or_default();
    let places: Vec<PathBuf> = if has_directory {
        vec![program.into()]
    } else {
        env::split_paths(&search_path).map(|directory| directory.join(program)).collect()
    };
    let candidates = places.iter().flat_map(|place| {
        endings.split(';').filter(|ending| !ending.is_empty()).map(move |ending| {
            let mut candidate = place.clone().into_os_string();
            candidate.push(ending);
            candidate
        })
    });
    let mut existing = candidates.filter(|candidate| Path::new(candidate).is_file());
    existing.next().unwrap_or_else(|| program.to_owned())
}

/// The command is in the same console and receives Ctrl+C itself. It decides what that means.
fn leave_console_events_to_the_command() -> io::Result<()> {
    // SAFETY: the handler is a function that lives as long as the program.
    check(unsafe { SetConsoleCtrlHandler(Some(stay), 1) })
}

/// Windows calls this on a thread of its own.
unsafe extern "system" fn stay(event: u32) -> i32 {
    const HANDLED: i32 = 1;
    if !matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        // The window is closing. Returning would end this process at once, and the command with
        // it, before the time that Windows grants for tidying up is over.
        thread::sleep(Duration::MAX);
    }
    HANDLED
}

/// Windows ends the processes of a job when the last handle to it is closed. That also happens
/// when this program is killed.
struct Job(OwnedHandle);

impl Job {
    fn new() -> io::Result<Self> {
        // SAFETY: both pointers may be null. The new handle belongs to nobody else.
        let job = unsafe {
            let handle = CreateJobObjectW(null(), null());
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            Self(OwnedHandle::from_raw_handle(handle))
        };
        job.set_limits(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)?;
        Ok(job)
    }

    fn set_limits(&self, flags: u32) -> io::Result<()> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = flags;
        // SAFETY: the pointer and the size describe `limits`, which has the type of this class.
        check(unsafe {
            SetInformationJobObject(
                self.0.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )
        })
    }

    fn add(&self, child: &Child) -> io::Result<()> {
        // SAFETY: both handles stay open during the call.
        check(unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), child.as_raw_handle()) })
    }
}

fn check(succeeded: i32) -> io::Result<()> {
    if succeeded == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
