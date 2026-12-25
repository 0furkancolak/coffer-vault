//! `check`: comparing names with an example file.

use std::fs;

use crate::project::*;

const DIFFERENT: i32 = 3;

#[test]
fn check_accepts_the_same_names() {
    let project = Project::with_vault();
    fs::write(project.path(".env.example"), "# order does not matter\nPORT=\nTOKEN=change-me\n").unwrap();
    let output = project.run(&["check"]);
    assert_success(&output);
    assert_eq!(stdout(&output), "");
    assert_hides_secret(&output);
}

#[test]
fn check_lists_missing_and_extra_names() {
    let project = Project::with_vault();
    fs::write(project.path("names"), "NEW=example-value\nTOKEN=\nOTHER=\n").unwrap();
    let output = project.run(&["check", "names"]);
    assert_eq!(output.status.code(), Some(DIFFERENT));
    assert_eq!(stdout(&output), "missing NEW\nmissing OTHER\nextra PORT\n");
    assert!(!stderr(&output).contains("example-value"));
    assert_hides_secret(&output);
}

#[test]
fn check_failures_differ_from_a_difference() {
    let project = Project::with_vault();
    let absent = project.run(&["check"]);
    assert_eq!(absent.status.code(), Some(1));
    assert_failure_mentions(&absent, "example file");
    assert_failure_mentions(&project.run(&["check", SECRET]), "example file");

    fs::write(project.path(".env.example"), format!("A=\n{SECRET}\n")).unwrap();
    let malformed = project.run(&["check"]);
    assert_eq!(malformed.status.code(), Some(1));
    assert_failure_mentions(&malformed, "line 2");
}

#[test]
fn check_keeps_its_exit_code_when_messages_cannot_be_written() {
    let project = Project::with_vault();
    fs::write(project.path(".env.example"), "TOKEN=\n").unwrap();
    let status = project.prepare(BINARY).arg("check").stderr(unwritable_stderr()).output().unwrap().status;
    assert_eq!(status.code(), Some(DIFFERENT));
}
