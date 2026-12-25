//! `merge`: taking names and values from a plaintext file into the vault.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::symlink;
use std::process::Stdio;
use std::time::Duration;

use crate::project::*;

#[test]
fn merge_reports_names_and_deletes_the_source() {
    let project = Project::with_vault();
    project.write_env("PORT=9090\nNEW='two\nlines'\nTOKEN=s3cret-value\n");
    let output = project.run(&["merge", ".env"]);
    assert_success(&output);
    assert_hides_secret(&output);
    let messages = stderr(&output);
    assert!(messages.contains("added NEW\n") && messages.contains("changed PORT\n"), "{messages}");
    assert!(!messages.contains("TOKEN") && !messages.contains("9090") && !messages.contains("lines"));

    assert_eq!(project.file_names(), [".env.age", "identity.txt"]);
    assert_eq!(stdout(&project.run(&["list"])), "TOKEN\nPORT\nNEW\n");
    assert_eq!(project.value_of("PORT"), "9090");
    assert_eq!(project.value_of("NEW"), "two\nlines");
}

#[test]
fn merge_can_keep_the_source_and_can_be_repeated() {
    let project = Project::with_vault();
    project.write_env("PORT=1");
    assert_success(&project.run(&["merge", ".env", "--keep-source"]));
    let merged = project.vault_bytes();
    let repeated = project.run(&["merge", ".env"]);
    assert_success(&repeated);
    assert!(stderr(&repeated).contains("no changes"));
    assert_eq!(project.vault_bytes(), merged);
    assert!(!project.path(".env").exists());
}

#[test]
fn merge_refuses_bad_sources_and_changes_nothing() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    fs::write(project.path("bad"), format!("A=1\n{SECRET}\n")).unwrap();
    fs::write(project.path("empty"), "# nothing\n").unwrap();
    fs::write(project.path("real"), "A=1").unwrap();
    symlink(project.path("real"), project.path("link")).unwrap();
    let files = project.file_names();
    for (source, expected) in [
        ("bad", "line 2"),
        ("empty", "no variables"),
        ("link", "not a regular file"),
        (".env.age", "same file"),
        (SECRET, "source file"),
    ] {
        assert_failure_mentions(&project.run(&["merge", source]), expected);
    }
    assert_failure_mentions(&project.shell(r#"false | "$0" merge /dev/stdin --keep-source"#), "no variables");
    assert_eq!(project.vault_bytes(), before);
    assert_eq!(project.file_names(), files);
}

#[test]
fn merge_without_a_vault_keeps_the_source() {
    let project = Project::new();
    project.write_env("A=1");
    assert_failure_mentions(&project.run(&["merge", ".env"]), "cannot read .env.age");
    assert_eq!(project.file_names(), [".env", "identity.txt"]);
}

#[test]
fn merge_keeps_every_recipient() {
    let (owner, colleague) = (Project::with_vault(), Project::new());
    let keys = [public_key(&owner), public_key(&colleague)];
    assert_success(&owner.run(&["rekey", "-r", &keys[0], "-r", &keys[1]]));
    owner.write_env("NEW=1");
    assert_success(&owner.run(&["merge", ".env"]));
    fs::copy(owner.path(".env.age"), colleague.path(".env.age")).unwrap();
    assert_eq!(colleague.value_of("NEW"), "1");
}

#[test]
fn source_edited_while_merge_waits_for_the_lock_is_included() {
    let project = Project::with_vault();
    project.write_env("A=1\n");
    let lock = File::open(project.directory.path()).unwrap();
    lock.lock().unwrap();
    let child = project.prepare(BINARY).args(["merge", ".env"]).stderr(Stdio::piped()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let mut source = OpenOptions::new().append(true).open(project.path(".env")).unwrap();
    source.write_all(b"LATE=2\n").unwrap();
    lock.unlock().unwrap();

    assert_success(&child.wait_with_output().unwrap());
    assert_eq!(project.value_of("LATE"), "2");
}

#[test]
fn merge_is_finished_when_messages_cannot_be_written() {
    let project = Project::with_vault();
    project.write_env("A=1");
    let mut merge = project.prepare(BINARY);
    let status = merge.args(["merge", ".env"]).stderr(unwritable_stderr()).status().unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(project.file_names(), [".env.age", "identity.txt"]);
    assert_eq!(project.value_of("A"), "1");
}
