//! A private key file protected with a passphrase.

use std::fs;
use std::process::Command;

use crate::project::*;
use crate::system::assert_private;
#[cfg(unix)]
use crate::terminal::press_keys;
use crate::terminal::{Session, detach_from_terminal, run_on_terminal};

const PASSPHRASE: &str = "made up passphrase";
const ASK: &str = "Passphrase for private key: ";
const ASK_NEW: &str = "New passphrase: ";
const ASK_AGAIN: &str = "Repeat new passphrase: ";
const CHOOSE: [(&str, &str); 2] = [(ASK_NEW, PASSPHRASE), (ASK_AGAIN, PASSPHRASE)];

impl Project {
    fn on_terminal(&self, arguments: &[&str], answers: &[(&str, &str)]) -> Session {
        let mut command = self.prepare(BINARY);
        command.args(arguments);
        run_on_terminal(command, answers)
    }

    #[cfg(unix)]
    fn shell_on_terminal(&self, script: &str, answers: &[(&str, &str)]) -> Session {
        let mut command = self.prepare("sh");
        command.args(["-c", script, BINARY]);
        run_on_terminal(command, answers)
    }

    fn protected_with_vault() -> Self {
        let project = Self::with_vault();
        assert_finished(&project.on_terminal(&["protect"], &CHOOSE));
        project
    }

    fn identity_bytes(&self) -> Vec<u8> {
        fs::read(self.path("identity.txt")).unwrap()
    }
}

fn assert_finished(session: &Session) {
    assert!(session.status.success(), "{}", session.screen);
    assert_hides_passphrase(session);
}

fn assert_refused(session: &Session, expected: &str) {
    assert_eq!(session.status.code(), Some(1), "{}", session.screen);
    assert!(session.screen.contains(expected), "{}", session.screen);
    assert_hides_passphrase(session);
}

fn assert_hides_passphrase(session: &Session) {
    assert!(!session.screen.contains(PASSPHRASE) && !session.stdout.contains(PASSPHRASE));
}

fn contains(bytes: &[u8], text: &str) -> bool {
    bytes.windows(text.len()).any(|window| window == text.as_bytes())
}

#[test]
fn init_can_protect_the_new_key() {
    let project = Project { directory: tempfile::tempdir().unwrap() };
    let created = project.on_terminal(&["init", "--passphrase"], &CHOOSE);
    assert_finished(&created);
    assert!(created.stdout.starts_with("age1pq1"));

    let identity = project.path("identity.txt");
    assert_private(&identity);
    assert!(!contains(&project.identity_bytes(), "AGE-SECRET-KEY"));

    let shown = project.on_terminal(&["public-key"], &[(ASK, PASSPHRASE)]);
    assert_finished(&shown);
    assert_eq!(shown.stdout, created.stdout);
}

#[test]
fn an_existing_key_can_be_protected_and_still_opens_its_vault() {
    let project = Project::protected_with_vault();
    assert!(!contains(&project.identity_bytes(), "AGE-SECRET-KEY"));
    assert_private(&project.path("identity.txt"));
    assert_eq!(project.file_names(), [".env.age", "identity.txt"]);

    let read = project.on_terminal(&["run", "--", &probe(), "show", "TOKEN"], &[(ASK, PASSPHRASE)]);
    assert_finished(&read);
    assert_eq!(read.stdout, format!("{SECRET}\n"));
}

#[cfg(unix)]
#[test]
fn piped_values_work_with_a_passphrase() {
    let project = Project::protected_with_vault();
    let set = project.shell_on_terminal(r#"echo piped | "$0" set TOKEN"#, &[(ASK, PASSPHRASE)]);
    assert_finished(&set);
}

#[test]
fn each_command_asks_once() {
    let project = Project::protected_with_vault();
    project.write_env("NEW=1");
    assert_finished(&project.on_terminal(&["merge", ".env"], &[(ASK, PASSPHRASE)]));
    project.write_env("REPLACED=1");
    let replaced = project.on_terminal(&["encrypt", "--force"], &[(ASK, PASSPHRASE)]);
    assert_finished(&replaced);
    assert_eq!(replaced.screen.matches(ASK.trim_end()).count(), 1);
    assert_eq!(project.file_names(), [".env.age", "identity.txt"]);

    let listed = project.on_terminal(&["list"], &[(ASK, PASSPHRASE)]);
    assert_eq!(listed.stdout, "REPLACED\n");
}

#[test]
fn the_passphrase_can_be_changed() {
    let project = Project::protected_with_vault();
    let changed =
        project.on_terminal(&["protect"], &[(ASK, PASSPHRASE), (ASK_NEW, "other"), (ASK_AGAIN, "other")]);
    assert_finished(&changed);
    assert_refused(&project.on_terminal(&["list"], &[(ASK, PASSPHRASE)]), "passphrase may be wrong");
    assert_finished(&project.on_terminal(&["list"], &[(ASK, "other")]));
}

#[test]
fn a_refused_passphrase_changes_nothing() {
    let project = Project::with_vault();
    let before = project.identity_bytes();
    let different = [(ASK_NEW, PASSPHRASE), (ASK_AGAIN, "typing mistake")];
    assert_refused(&project.on_terminal(&["protect"], &different), "do not match");
    assert_refused(&project.on_terminal(&["protect"], &[(ASK_NEW, "")]), "empty");
    assert_eq!(project.identity_bytes(), before);
}

#[test]
fn without_a_terminal_the_error_says_so() {
    let project = Project::protected_with_vault();
    let without_terminal = |arguments: &[&str]| {
        let mut command: Command = project.prepare(BINARY);
        detach_from_terminal(command.args(arguments));
        command.output().unwrap()
    };
    let (identity, vault) = (project.identity_bytes(), project.vault_bytes());
    for arguments in [&["list"][..], &["protect"], &["unset", "TOKEN"], &["run", "--", "true"]] {
        assert_failure_mentions(&without_terminal(arguments), "no terminal");
    }
    assert_eq!((project.identity_bytes(), project.vault_bytes()), (identity, vault));

    fs::remove_file(project.path("identity.txt")).unwrap();
    assert_failure_mentions(&without_terminal(&["init", "--passphrase"]), "no terminal");
    assert_eq!(project.file_names(), [".env.age"]);
}

/// As in the tests for the vault, a file size limit of zero stops the write halfway.
#[cfg(unix)]
#[test]
fn a_killed_or_failed_protect_keeps_the_key() {
    let project = Project::with_vault();
    let before = project.identity_bytes();
    let killed = r#"ulimit -c 0; ulimit -f 0; "$0" protect; exit $?"#;
    let killed = project.shell_on_terminal(killed, &CHOOSE);
    assert_eq!(killed.status.code(), Some(KILLED_BY_SIZE_LIMIT), "{}", killed.screen);
    assert_eq!(project.identity_bytes(), before);

    let failed = r#"trap '' XFSZ; ulimit -f 0; "$0" protect; exit $?"#;
    assert_refused(&project.shell_on_terminal(failed, &CHOOSE), "cannot write");
    assert_eq!(project.identity_bytes(), before);
    assert_eq!(project.value_of("TOKEN"), SECRET);
}

/// Whatever the prompt leaves unread would be shown and run by the shell.
#[cfg(unix)]
#[test]
fn pasting_several_lines_as_a_passphrase_leaves_nothing_behind() {
    let project = Project::new();
    let mut command = project.prepare("sh");
    let script = r#""$0" init --passphrase; echo "status=$?"; stty -echo; echo ready; read -r rest; echo "rest=$rest""#;
    command.args(["-c", script, BINARY]);
    let session = press_keys(command, &[("New passphrase: ", "pasted-1\rpasted-2\r"), ("ready", "end\n")]);
    assert!(session.screen.contains("status=1"), "{}", session.screen);
    assert!(session.screen.contains("more than one line"), "{}", session.screen);
    assert!(session.screen.contains("rest=end"), "{}", session.screen);
    assert!(!session.screen.contains("pasted-"), "{}", session.screen);
}
