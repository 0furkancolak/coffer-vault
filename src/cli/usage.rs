//! Messages for arguments that cannot be parsed.

use clap::error::{ContextKind, ContextValue, ErrorKind};

use super::IDENTITY_VARIABLE;
use crate::messages::tell;

/// Only the usage line of `run` contains this.
const RUN_USAGE: &str = "-- <COMMAND>";

pub fn is_help_text(error: &clap::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayVersion
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    )
}

/// Clap's own message repeats the offending argument, which may be a secret typed by mistake
/// (`coffer-vault set TOKEN hunter2`). Only text that comes from the definitions above is shown.
pub fn report(error: &clap::Error) {
    tell(format_args!("coffer-vault: {}", error.kind()));
    if let Some(names) = names_of_arguments_at_fault(error) {
        tell(format_args!("Check: {names}"));
    }
    if is_about_run(error) {
        tell("Hint: put -- before the command, as in 'coffer-vault run -- ls'.");
    }
    tell("See 'coffer-vault --help'.");
}

/// For other kinds of error clap reports the typed text here instead of a defined name.
fn names_of_arguments_at_fault(error: &clap::Error) -> Option<String> {
    let has_defined_names = matches!(
        error.kind(),
        ErrorKind::MissingRequiredArgument
            | ErrorKind::InvalidValue
            | ErrorKind::ValueValidation
            | ErrorKind::ArgumentConflict
    );
    if !has_defined_names {
        return None;
    }
    let names = match error.get(ContextKind::InvalidArg)? {
        ContextValue::String(name) => name.clone(),
        ContextValue::Strings(names) => names.join(", "),
        _ => return None,
    };
    if names.starts_with("--identity") {
        return Some(format!("{names} or the variable {IDENTITY_VARIABLE}"));
    }
    Some(names)
}

fn is_about_run(error: &clap::Error) -> bool {
    match error.get(ContextKind::Usage) {
        Some(ContextValue::StyledStr(usage)) => usage.to_string().contains(RUN_USAGE),
        _ => false,
    }
}
