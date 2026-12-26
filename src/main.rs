mod cli;
mod commands;
mod dotenv;
mod environment;
mod git;
mod identity;
mod keys;
mod launch;
mod messages;
mod platform;
mod prompt;
mod random;
mod source;
mod storage;
mod terminal;
mod vault;

use std::process::ExitCode;

#[cfg(windows)]
#[global_allocator]
static ALLOCATOR: platform::ClearingAllocator = platform::ClearingAllocator;

fn main() -> ExitCode {
    let arguments = match cli::parse() {
        Ok(arguments) => arguments,
        Err(exit_code) => return exit_code,
    };
    match commands::execute(arguments) {
        Ok(exit_code) => exit_code,
        Err(error) => {
            messages::tell(format_args!("coffer-vault: {error:#}"));
            commands::exit_code_for(&error)
        }
    }
}
