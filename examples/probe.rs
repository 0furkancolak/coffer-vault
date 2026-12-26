//! Stands in for the commands that the tests start through coffer-vault, on every system.

use std::fs::File;
use std::io::{self, Write};
use std::process::{Command, ExitCode};
use std::time::Duration;
use std::{env, thread};

const LONGER_THAN_ANY_TEST: Duration = Duration::from_secs(90);

fn main() -> ExitCode {
    let mut arguments = env::args().skip(1);
    let task = arguments.next().unwrap();
    let arguments: Vec<String> = arguments.collect();
    match task.as_str() {
        "show" => show(&arguments),
        "echo-input" => return echo_input(&arguments),
        "create" => drop(File::create(&arguments[0]).unwrap()),
        "wait" => wait(),
        "save-output" => return save_output(&arguments),
        #[cfg(windows)]
        "wait-for-interrupt" => console::exit_when_interrupted(),
        #[cfg(windows)]
        "then-read" => console::run_then_read(&arguments),
        _ => panic!("unknown task"),
    }
    ExitCode::SUCCESS
}

fn show(names: &[String]) {
    let values: Vec<String> =
        names.iter().map(|name| env::var(name).unwrap_or_else(|_| "none".to_owned())).collect();
    println!("{}", values.join(" "));
}

fn echo_input(arguments: &[String]) -> ExitCode {
    io::copy(&mut io::stdin(), &mut io::stdout()).unwrap();
    println!("{}:{}", arguments.join(" "), env::var("PORT").unwrap());
    ExitCode::from(7)
}

fn wait() {
    println!("ready");
    io::stdout().flush().unwrap();
    thread::sleep(LONGER_THAN_ANY_TEST);
}

/// Runs a program that keeps the terminal, but writes its output to a file.
fn save_output(arguments: &[String]) -> ExitCode {
    let [file, program, arguments @ ..] = arguments else { panic!("a file and a program are needed") };
    let output = File::create(file).unwrap();
    let status = Command::new(program).args(arguments).stdout(output).status().unwrap();
    ExitCode::from(u8::try_from(status.code().unwrap()).unwrap())
}

#[cfg(windows)]
mod console {
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use std::process::Command;

    use windows_sys::Win32::System::Console::{GetConsoleMode, SetConsoleCtrlHandler};

    const INTERRUPTED: i32 = 5;

    pub fn exit_when_interrupted() {
        unsafe extern "system" fn exit(_event: u32) -> i32 {
            std::process::exit(INTERRUPTED)
        }
        // SAFETY: the handler is a function that lives as long as the program.
        assert_ne!(unsafe { SetConsoleCtrlHandler(Some(exit), 1) }, 0);
        super::wait();
    }

    /// Does what a shell does: runs a program, shows its exit code and reads the next line.
    pub fn run_then_read(arguments: &[String]) {
        unsafe extern "system" fn ignore(_event: u32) -> i32 {
            const HANDLED: i32 = 1;
            HANDLED
        }
        // SAFETY: the handler is a function that lives as long as the program.
        assert_ne!(unsafe { SetConsoleCtrlHandler(Some(ignore), 1) }, 0);
        let mode_before = input_mode();
        let status = Command::new(&arguments[0]).args(&arguments[1..]).status().unwrap();
        println!("status={}", status.code().unwrap());
        println!("restored={}", input_mode() == mode_before);
        println!("next line?");
        let mut line = String::new();
        io::stdin().read_line(&mut line).unwrap();
        println!("rest={}", line.trim_end());
    }

    fn input_mode() -> u32 {
        let mut mode = 0;
        // SAFETY: the handle of standard input stays open, and the mode is written to `mode`.
        assert_ne!(unsafe { GetConsoleMode(io::stdin().as_raw_handle(), &mut mode) }, 0);
        mode
    }
}
