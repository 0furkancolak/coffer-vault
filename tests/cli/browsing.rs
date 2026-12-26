//! `browse` on a real pseudo terminal. Single keys are tested next to the code.

use crate::project::*;
use crate::terminal::{Session, press_keys};

/// How a terminal marks pasted text.
#[cfg(unix)]
const PASTE_START: &str = "\x1b[200~";
#[cfg(unix)]
const PASTE_END: &str = "\x1b[201~";
#[cfg(unix)]
const LEAVE_ALTERNATE_SCREEN: &str = "\x1b[?1049l";

/// Only changed cells are drawn, so the texts to wait for must differ from what was there before.
/// Keys are handled in order, so several can be sent at once.
fn browse(project: &Project, steps: &[(&str, &str)]) -> Session {
    let mut command = project.prepare(BINARY);
    command.arg("browse").env("TERM", "xterm-256color");
    press_keys(command, steps)
}

#[cfg(unix)]
#[test]
fn variables_can_be_changed_without_showing_values() {
    let project = Project::with_vault();
    let pasted = format!("{PASTE_START}pasted\rlines{PASTE_END}\r");
    let session = browse(
        &project,
        &[("TOKEN", "s"), ("Value for TOKEN", &pasted), ("Updated TOKEN", "/PO\rr"), ("PORT:", "HTTP\rq")],
    );
    assert!(session.status.success(), "{}", session.screen);
    assert!(session.screen.contains(LEAVE_ALTERNATE_SCREEN));
    assert!(!session.screen.contains("pasted") && !session.screen.contains(SECRET));
    assert_eq!(project.value_of("TOKEN"), "pasted\nlines");
    assert_eq!(stdout(&project.run(&["list"])), "TOKEN\nHTTP\n");
}

#[test]
fn a_variable_is_removed_only_after_confirmation() {
    let project = Project::with_vault();
    let session = browse(
        &project,
        &[("TOKEN", "d"), ("Remove TOKEN?", "n"), ("cancelled", "d"), ("Remove TOKEN?", "y"), ("", "q")],
    );
    assert!(session.status.success(), "{}", session.screen);
    assert_eq!(stdout(&project.run(&["list"])), "PORT\n");
}

#[test]
fn browse_needs_a_terminal() {
    let project = Project::with_vault();
    assert_failure_mentions(&project.run(&["browse"]), "needs a terminal");
}
