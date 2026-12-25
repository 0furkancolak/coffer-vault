//! `set` from files and for several names, and `generate`.

use std::fs;

use crate::project::*;
use crate::terminal::run_on_terminal;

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

#[test]
fn several_values_cannot_come_from_one_pipe() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    let output = project.shell(r#"echo x | "$0" set TOKEN --also PORT"#);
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
