//! `set` from files and for several names, and `generate`.

use std::fs;

use crate::project::*;
use crate::terminal::{press_keys, run_on_terminal};

const LINES: &str = "-----BEGIN MADE UP-----\nline 'two' \"$x\"\n-----END MADE UP-----";

#[test]
fn set_reads_a_value_with_many_lines_from_a_file() {
    let project = Project::with_vault();
    fs::write(project.path("key.pem"), format!("{LINES}\n")).unwrap();
    let output = project.run(&["set", "KEY", "--from-file", "key.pem"]);
    assert_success(&output);
    assert!(!stderr(&output).contains("MADE UP"));
    assert_eq!(project.value_of("KEY"), LINES);
    assert!(project.path("key.pem").exists());
}

#[test]
fn set_from_an_unusable_file_changes_nothing() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    fs::write(project.path("empty"), "\n").unwrap();
    fs::write(project.path("binary"), b"\xff\xfe").unwrap();
    for (file, expected) in
        [("empty", "--empty"), ("binary", "UTF-8"), (SECRET, "cannot read the value file")]
    {
        assert_failure_mentions(&project.run(&["set", "TOKEN", "--from-file", file]), expected);
    }
    assert!(!project.run(&["set", "TOKEN", "--empty", "--from-file", "empty"]).status.success());
    assert_eq!(project.vault_bytes(), before);
}

#[test]
fn set_asks_for_several_values_and_stores_them_together() {
    let project = Project::with_vault();
    let mut command = project.prepare(BINARY);
    command.args(["set", "USER_NAME", "--also", "TOKEN", "--also", "LAST"]);
    let answers =
        [("Value for USER_NAME: ", "first"), ("Value for TOKEN: ", "second"), ("Value for LAST: ", "third")];
    let session = run_on_terminal(command, &answers);
    assert!(session.status.success(), "{}", session.screen);
    assert!(!session.screen.contains("second"));
    assert_eq!(stdout(&project.run(&["list"])), "TOKEN\nPORT\nUSER_NAME\nLAST\n");
    assert_eq!((project.value_of("TOKEN"), project.value_of("LAST")), ("second".into(), "third".into()));
}

/// Whatever `set` leaves unread is run by the shell as a command.
#[cfg(unix)]
#[test]
fn pasting_several_lines_at_the_prompt_stores_nothing_and_leaves_nothing_behind() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    let mut command = project.prepare("sh");
    let script = r#""$0" set TOKEN --also PORT; echo "status=$?"; stty -echo; echo ready; read -r rest; echo "rest=$rest""#;
    command.args(["-c", script, BINARY]);
    let session =
        press_keys(command, &[("Value for TOKEN: ", "pasted-1\rpasted-2\rpasted-3\r"), ("ready", "end\n")]);
    assert!(session.screen.contains("status=1"), "{}", session.screen);
    assert!(session.screen.contains("--from-file"), "{}", session.screen);
    assert!(session.screen.contains("rest=end"), "{}", session.screen);
    for line in ["pasted-1", "pasted-2", "pasted-3"] {
        assert!(!session.screen.contains(line), "{}", session.screen);
    }
    assert_eq!(project.vault_bytes(), before);
}

#[cfg(unix)]
#[test]
fn ctrl_c_at_the_prompt_stores_nothing_and_restores_the_terminal() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    let mut command = project.prepare("sh");
    let script = r#"before=$(stty -g); "$0" set TOKEN; echo "status=$?"; [ "$(stty -g)" = "$before" ] && echo restored"#;
    command.args(["-c", script, BINARY]);
    let session = press_keys(command, &[("Value for TOKEN: ", "typed\x03")]);
    assert!(session.screen.contains(&format!("status={KILLED_BY_INTERRUPT}")), "{}", session.screen);
    assert!(session.screen.contains("restored"), "{}", session.screen);
    assert!(!session.screen.contains("typed"), "{}", session.screen);
    assert_eq!(project.vault_bytes(), before);
}

#[test]
fn a_final_line_break_in_pasted_text_is_accepted() {
    let project = Project::with_vault();
    let mut command = project.prepare(BINARY);
    command.args(["set", "TOKEN"]);
    let session = press_keys(command, &[("Value for TOKEN: ", "one\r\r")]);
    assert!(session.status.success(), "{}", session.screen);
    assert_eq!(project.value_of("TOKEN"), "one");
}

#[test]
fn several_values_cannot_come_from_one_pipe() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    let output = project.run_with_input(&["set", "TOKEN", "--also", "PORT"], "x\n");
    assert_failure_mentions(&output, "several values");
    assert_failure_mentions(&project.run(&["set", "TOKEN", "--also", SECRET]), "invalid variable name");
    assert_failure_mentions(&project.run(&["set", "TOKEN", "--also", "TOKEN"]), "twice");
    assert_eq!(project.vault_bytes(), before);
}

#[test]
fn generate_stores_a_random_value_without_showing_it() {
    let project = Project::with_vault();
    let output = project.run(&["generate", "SESSION_KEY"]);
    assert_success(&output);
    let value = project.value_of("SESSION_KEY");
    assert_eq!(value.len(), 32);
    assert!(value.chars().all(|character| character.is_ascii_alphanumeric()));
    assert!(!stdout(&output).contains(&value) && !stderr(&output).contains(&value));

    assert_success(&project.run(&["generate", "HEX", "--length", "64", "--alphabet", "hex"]));
    let hex = project.value_of("HEX");
    assert!(hex.len() == 64 && hex.chars().all(|character| "0123456789abcdef".contains(character)));
}

#[test]
fn generate_does_not_replace_a_value_by_accident() {
    let project = Project::with_vault();
    assert_failure_mentions(&project.run(&["generate", "TOKEN"]), "--replace");
    assert_eq!(project.value_of("TOKEN"), SECRET);
    assert_success(&project.run(&["generate", "TOKEN", "--replace"]));
    assert_ne!(project.value_of("TOKEN"), SECRET);

    assert_failure_mentions(&project.run(&["generate", SECRET]), "invalid variable name");
    for (option, value) in [("--length", "7"), ("--length", SECRET), ("--alphabet", SECRET)] {
        let output = project.run(&["generate", "NEW", option, value]);
        assert_failure_mentions(&output, option);
        assert_eq!(output.status.code(), Some(2));
    }
}
