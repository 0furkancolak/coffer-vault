//! Behaviour that only exists on Windows. The tests with a shell cover the other systems.

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::process::Stdio;
use std::time::{Duration, Instant};

use crate::memory::contains_text;
use crate::project::*;
use crate::system::keep_from_being_replaced;
use crate::terminal::{press_keys, run_on_terminal};

const INTERRUPTED: i32 = 0xC000_013A_u32.cast_signed();
const HANDLED_INTERRUPT: i32 = 5;

#[test]
fn a_failed_change_loses_nothing() {
    for change in [
        &["set", "TOKEN", "--empty"][..],
        &["unset", "TOKEN"],
        &["rename", "TOKEN", "NEW"],
        &["merge", ".env"],
        &["generate", "NEW"],
        &["set", "TOKEN", "--from-file", ".env"],
        &["encrypt", "--force", "--drop-recipients"],
    ] {
        let project = Project::with_vault();
        project.write_env("PORT=1\nNEW=2\n");
        let before = project.vault_bytes();
        let kept = keep_from_being_replaced(&project.path(".env.age"));
        assert_failure_mentions(&project.run(change), "cannot write");
        drop(kept);
        assert_eq!(project.vault_bytes(), before);
        assert_eq!(project.value_of("TOKEN"), SECRET);
        assert_eq!(project.file_names(), [".env", ".env.age", "identity.txt"]);
    }
}

#[test]
fn a_failed_protect_keeps_the_key() {
    let project = Project::with_vault();
    let kept = keep_from_being_replaced(&project.path("identity.txt"));
    let mut command = project.prepare(BINARY);
    command.arg("protect");
    let session = run_on_terminal(command, &[("New passphrase: ", "x"), ("Repeat new passphrase: ", "x")]);
    drop(kept);
    assert_eq!(session.status.code(), Some(1));
    assert!(session.screen.contains("cannot write"), "{}", session.screen);
    assert_eq!(project.value_of("TOKEN"), SECRET);
}

#[test]
fn run_finds_scripts_by_name() {
    let project = Project::with_vault();
    fs::write(project.path("tool.cmd"), "@echo %PORT% %1\r\n@exit /b 300\r\n").unwrap();
    let mut command = project.prepare(BINARY);
    let output = command
        .args(["run", "--", "tool", "argument"])
        .env("PATH", project.directory.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(300), "{}", stderr(&output));
    assert_eq!(stdout(&output), "8080 argument\r\n");
}

/// The program stays in memory while the command runs, so it must not keep what it has read.
#[test]
fn run_clears_its_memory_and_takes_the_command_along() {
    let project = Project::with_vault();
    let mut command = project.prepare(BINARY);
    command.args(["run", "--only", "PORT", "--", &probe(), "wait"]);
    let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    output.read_line(&mut line).unwrap();
    assert_eq!(line.trim_end(), "ready");

    let identity = fs::read_to_string(project.path("identity.txt")).unwrap();
    let private_key = identity.lines().find(|line| line.starts_with("AGE-SECRET-KEY")).unwrap();
    assert!(contains_text(&child, "identity.txt"), "the search itself does not work");
    assert!(!contains_text(&child, SECRET), "a value is still in memory");
    assert!(!contains_text(&child, private_key), "the private key is still in memory");

    let started = Instant::now();
    child.kill().unwrap();
    child.wait().unwrap();
    // Ends when the command, which has the other side of the pipe, is gone as well.
    output.read_to_string(&mut line).unwrap();
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn ctrl_c_is_left_to_the_command() {
    let project = Project::with_vault();
    let mut command = project.prepare(BINARY);
    command.args(["run", "--", &probe(), "wait-for-interrupt"]);
    let session = press_keys(command, &[("ready", "\x03")]);
    assert_eq!(session.status.code(), Some(HANDLED_INTERRUPT), "{}", session.screen);
}

#[test]
fn ctrl_c_at_the_prompt_stores_nothing_and_restores_the_terminal() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    let mut command = project.prepare(&probe());
    command.args(["then-read", BINARY, "set", "TOKEN"]);
    let session = press_keys(command, &[("Value for TOKEN: ", "typed\x03"), ("next line?", "end\n")]);
    assert!(session.screen.contains(&format!("status={INTERRUPTED}")), "{}", session.screen);
    assert!(session.screen.contains("restored=true"), "{}", session.screen);
    assert!(session.screen.contains("rest=end"), "{}", session.screen);
    assert!(!session.screen.contains("typed"), "{}", session.screen);
    assert_eq!(project.vault_bytes(), before);
}

/// Whatever the prompt leaves unread would be shown and run by the shell.
#[test]
fn pasting_several_lines_at_a_prompt_leaves_nothing_behind() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    for (arguments, prompt, advice) in [
        (&["set", "TOKEN", "--also", "PORT"][..], "Value for TOKEN: ", "--from-file"),
        (&["protect"], "New passphrase: ", "more than one line"),
    ] {
        let mut command = project.prepare(&probe());
        command.args(["then-read", BINARY]).args(arguments);
        let session =
            press_keys(command, &[(prompt, "pasted-1\rpasted-2\rpasted-3\r"), ("next line?", "end\n")]);
        assert!(session.screen.contains("status=1"), "{}", session.screen);
        assert!(session.screen.contains("restored=true"), "{}", session.screen);
        assert!(session.screen.contains(advice), "{}", session.screen);
        assert!(session.screen.contains("rest=end"), "{}", session.screen);
        assert!(!session.screen.contains("pasted-"), "{}", session.screen);
    }
    assert_eq!(project.vault_bytes(), before);
}

/// The console does not say what was pasted, the program has to notice it.
#[test]
fn browse_stores_pasted_lines_as_one_value() {
    let project = Project::with_vault();
    let mut command = project.prepare(BINARY);
    command.arg("browse");
    let steps = [
        ("TOKEN", "s"),
        ("Value for TOKEN", "pasted\rlines"),
        ("", "\r"),
        ("Updated TOKEN", "/"),
        ("", "PO"),
        ("", "\r"),
        ("", "r"),
        ("", "HTTP"),
        ("", "\r"),
        ("", "q"),
    ];
    let session = press_keys(command, &steps);
    assert!(session.status.success(), "{}", session.screen);
    assert!(!session.screen.contains("pasted") && !session.screen.contains(SECRET));
    assert_eq!(project.value_of("TOKEN"), "pasted\nlines");
    assert_eq!(stdout(&project.run(&["list"])), "TOKEN\nHTTP\n");
}

#[test]
fn a_value_from_a_program_loses_its_line_end() {
    let project = Project::with_vault();
    assert_success(&project.set("TOKEN", "one\r\n"));
    assert_eq!(project.value_of("TOKEN"), "one");
}
