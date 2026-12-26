use std::fs::{self, OpenOptions};
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::project::*;
use crate::system::{assert_private, lock_directory, permissions_of, share_with_everybody, symlink};

#[test]
fn init_creates_a_private_file_and_prints_the_public_key() {
    let directory = tempfile::tempdir().unwrap();
    let identity = directory.path().join("identity.txt");
    let create = || Command::new(BINARY).args(["init", "--identity"]).arg(&identity).output().unwrap();

    let output = create();
    assert_success(&output);
    assert!(stdout(&output).starts_with("age1pq1"));
    assert!(!stderr(&output).contains("AGE-SECRET-KEY"));
    assert_private(&identity);

    let before = fs::read(&identity).unwrap();
    let repeated = create();
    assert_failure_mentions(
        &repeated,
        "already exists and was not changed; it holds your current private key",
    );
    assert!(!stderr(&repeated).contains("os error"));
    assert_eq!(fs::read(&identity).unwrap(), before);
}

#[test]
fn missing_command_shows_help() {
    let output = Command::new(BINARY).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("Usage:"));
}

#[test]
fn encrypt_removes_the_plaintext() {
    let project = Project::with_vault();
    assert_eq!(project.file_names(), [".env.age", "identity.txt"]);
    let vault = project.vault_bytes();
    assert!(!vault.windows(SECRET.len()).any(|window| window == SECRET.as_bytes()));
    assert_eq!(project.value_of("TOKEN"), SECRET);
}

#[test]
fn encrypt_can_keep_the_plaintext() {
    let project = Project::new();
    project.write_env("A=1");
    assert_success(&project.run(&["encrypt", "--keep-source"]));
    assert_eq!(project.file_names(), [".env", ".env.age", "identity.txt"]);
}

#[test]
fn encrypt_refuses_to_replace_a_vault_without_force() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    project.write_env("NEW=1");

    let refused = project.run(&["encrypt"]);
    assert_failure_mentions(&refused, "already exists and was not changed; use --force to replace it");
    assert!(!stderr(&refused).contains("os error"));
    assert_eq!(project.vault_bytes(), before);
    assert!(project.path(".env").exists());

    assert_success(&project.run(&["encrypt", "--force"]));
    assert_eq!(stdout(&project.run(&["list"])), "NEW\n");
}

#[test]
fn encrypt_reports_the_malformed_line_and_changes_nothing() {
    let project = Project::new();
    project.write_env(&format!("A=1\n{SECRET}\n"));
    assert_failure_mentions(&project.run(&["encrypt"]), "line 2");
    assert_eq!(project.file_names(), [".env", "identity.txt"]);
}

#[test]
fn encrypt_never_deletes_what_the_user_could_not_get_back() {
    let (project, stranger) = (Project::new(), Project::new());
    project.write_env("A=1");
    let key = public_key(&stranger);
    assert_failure_mentions(&project.run(&["encrypt", "-r", &key]), "--keep-source");
    assert_eq!(project.file_names(), [".env", "identity.txt"]);
}

#[test]
fn encrypt_protects_links_and_the_vault_itself() {
    let project = Project::new();
    fs::write(project.path("real"), "A=1").unwrap();
    symlink(project.path("real"), project.path(".env")).unwrap();
    assert_failure_mentions(&project.run(&["encrypt"]), "not a regular file");
    assert_failure_mentions(&project.run(&["encrypt", "real", "-f", "real", "--force"]), "same file");
    assert_eq!(fs::read(project.path("real")).unwrap(), b"A=1");
}

#[test]
fn edits_stay_readable_for_every_recipient() {
    let (owner, colleague) = (Project::new(), Project::new());
    owner.write_env("A=1");
    let keys = [public_key(&owner), public_key(&colleague)];
    assert_success(&owner.run(&["encrypt", "-r", &keys[0], "-r", &keys[1]]));
    assert_success(&owner.set("A", "changed"));

    fs::copy(owner.path(".env.age"), colleague.path(".env.age")).unwrap();
    assert_eq!(colleague.value_of("A"), "changed");
}

#[test]
fn set_changes_and_adds_values() {
    let project = Project::with_vault();
    let tricky = "it's \"$HOME\" `x` \\ # ğ\nsecond line";
    assert_success(&project.set("TOKEN", &format!("{tricky}\n")));
    assert_success(&project.set("ADDED", "x"));
    assert_eq!(project.value_of("TOKEN"), tricky);
    assert_eq!(stdout(&project.run(&["list"])), "TOKEN\nPORT\nADDED\n");
    assert_eq!(project.file_names(), [".env.age", "identity.txt"]);
}

#[test]
fn secrets_typed_as_arguments_are_not_repeated() {
    let project = Project::with_vault();
    assert_failure_mentions(&project.run(&["set", "TOKEN", SECRET]), "unexpected argument");
    assert_failure_mentions(&project.run(&["set", &format!("TOKEN={SECRET}")]), "invalid variable name");
    assert_failure_mentions(&project.set("TOKEN", &format!("{SECRET}\0")), "NUL");
    let misplaced = format!("TOKEN={SECRET}");
    assert_failure_mentions(&project.run(&["encrypt", &misplaced]), "cannot open the source file");
    assert_failure_mentions(&project.run(&["encrypt", &misplaced, "--keep-source"]), "source file");
}

#[test]
fn list_shows_names_only() {
    let project = Project::with_vault();
    let output = project.run(&["list"]);
    assert_success(&output);
    assert_eq!(stdout(&output), "TOKEN\nPORT\n");
    assert_hides_secret(&output);
}

#[test]
fn damaged_vault_and_wrong_key_fail_cleanly() {
    let project = Project::with_vault();
    let stranger = Project::new();
    fs::copy(project.path(".env.age"), stranger.path(".env.age")).unwrap();
    assert_failure_mentions(&stranger.run(&["list"]), "cannot decrypt");

    fs::write(project.path(".env.age"), b"broken").unwrap();
    assert_failure_mentions(&project.set("TOKEN", "x"), "cannot decrypt");
    assert_eq!(project.vault_bytes(), b"broken");
}

#[test]
fn run_passes_arguments_input_and_exit_code() {
    let project = Project::with_vault();
    let output = project.run_with_input(&["run", "--", &probe(), "echo-input", "--flag"], "typed\n");
    assert_eq!(output.status.code(), Some(7));
    assert_eq!(stdout(&output), "typed\n--flag:8080\n");
}

#[cfg(unix)]
#[test]
fn run_leaves_no_second_process_behind() {
    let project = Project::with_vault();
    let mut command = project.prepare(BINARY);
    let child = command.args(["run", "--", "sh", "-c", "echo $$"]).stdout(Stdio::piped()).spawn().unwrap();
    let pid = child.id();
    let output = child.wait_with_output().unwrap();
    assert_eq!(stdout(&output).trim(), pid.to_string());
}

#[cfg(unix)]
#[test]
fn run_lets_signals_reach_the_command() {
    use std::os::unix::process::ExitStatusExt;

    const SIGTERM: i32 = 15;
    let project = Project::with_vault();
    let output = project.run(&["run", "--", "sh", "-c", "kill -TERM $$; sleep 30"]);
    assert_eq!(output.status.signal(), Some(SIGTERM));
}

#[test]
fn run_reports_commands_that_cannot_start() {
    let project = Project::with_vault();
    let missing = project.run(&["run", "--", "./missing"]);
    assert_eq!(missing.status.code(), Some(127));
    let not_executable = project.run(&["run", "--", "./.env.age"]);
    assert_eq!(not_executable.status.code(), Some(126));
}

/// A file size limit of zero stops the program in the middle of writing the new version.
#[cfg(unix)]
#[test]
fn killed_or_failed_write_keeps_the_previous_version() {
    let project = Project::with_vault();
    let before = project.vault_bytes();

    let killed = project.shell(r#"ulimit -c 0; ulimit -f 0; echo new | "$0" set TOKEN"#);
    assert_eq!(killed.status.code(), Some(KILLED_BY_SIZE_LIMIT));
    assert_eq!(project.vault_bytes(), before);

    let failed = project.shell(r#"trap '' XFSZ; ulimit -f 0; echo new | "$0" set TOKEN"#);
    assert_failure_mentions(&failed, "cannot write");
    assert_eq!(project.vault_bytes(), before);
    assert_eq!(project.value_of("TOKEN"), SECRET);
}

#[test]
fn simultaneous_edits_are_all_kept() {
    let project = Project::with_vault();
    std::thread::scope(|scope| {
        for number in 0..8 {
            let project = &project;
            scope.spawn(move || assert_success(&project.set(&format!("N{number}"), "x")));
        }
    });
    assert_eq!(stdout(&project.run(&["list"])).lines().count(), 10);
}

#[test]
fn empty_source_never_replaces_a_vault() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    for contents in ["", "# only a comment\n"] {
        project.write_env(contents);
        let output = project.run(&["encrypt", "--keep-source", "--force", "--drop-recipients"]);
        assert_failure_mentions(&output, "no variables");
        assert_eq!(project.vault_bytes(), before);
    }
}

#[cfg(unix)]
#[test]
fn empty_pipe_never_replaces_a_vault() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    for script in [
        r#"false | "$0" encrypt /dev/stdin --keep-source --force"#,
        r##"echo "# only a comment" | "$0" encrypt /dev/stdin --keep-source --force --drop-recipients"##,
    ] {
        assert_failure_mentions(&project.shell(script), "no variables");
        assert_eq!(project.vault_bytes(), before);
    }
}

#[test]
fn source_edited_while_waiting_for_the_lock_is_included() {
    let project = Project::new();
    project.write_env("A=1\n");
    let lock = lock_directory(project.directory.path());
    let child = project.prepare(BINARY).arg("encrypt").stderr(Stdio::piped()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let mut source = OpenOptions::new().append(true).open(project.path(".env")).unwrap();
    source.write_all(b"NEW=2\n").unwrap();
    drop(lock);

    assert_success(&child.wait_with_output().unwrap());
    assert_eq!(stdout(&project.run(&["list"])), "A\nNEW\n");
}

#[test]
fn empty_value_needs_an_explicit_flag() {
    let project = Project::with_vault();
    assert_failure_mentions(&project.set("TOKEN", ""), "--empty");
    assert_eq!(project.value_of("TOKEN"), SECRET);
    assert_success(&project.run(&["set", "TOKEN", "--empty"]));
    assert_eq!(project.value_of("TOKEN"), "");
}

#[test]
fn force_does_not_silently_drop_recipients() {
    let (owner, colleague) = (Project::new(), Project::new());
    let keys = [public_key(&owner), public_key(&colleague)];
    owner.write_env("A=1");
    assert_success(&owner.run(&["encrypt", "-r", &keys[0], "-r", &keys[1]]));
    let before = owner.vault_bytes();

    owner.write_env("A=2");
    assert_failure_mentions(&owner.run(&["encrypt", "--force"]), "1 current recipients would lose access");
    assert_eq!(owner.vault_bytes(), before);
    assert!(owner.path(".env").exists());

    assert_success(&owner.run(&["encrypt", "--force", "--drop-recipients"]));
    assert_eq!(owner.value_of("A"), "2");
}

#[test]
fn rekey_changes_who_can_open_the_vault() {
    let (owner, colleague) = (Project::with_vault(), Project::new());
    let keys = [public_key(&owner), public_key(&colleague)];
    let share = || fs::copy(owner.path(".env.age"), colleague.path(".env.age")).unwrap();

    assert_success(&owner.run(&["rekey", "-r", &keys[0], "-r", &keys[1]]));
    share();
    assert_eq!(colleague.value_of("TOKEN"), SECRET);

    let before = owner.vault_bytes();
    assert_failure_mentions(&owner.run(&["rekey", "-r", &keys[0]]), "would lose access");
    let without_owner = ["rekey", "-r", &keys[1], "--drop-recipients"];
    assert_failure_mentions(&owner.run(&without_owner), "your own key");
    assert_eq!(owner.vault_bytes(), before);

    assert_success(&owner.run(&["rekey", "-r", &keys[0], "--drop-recipients"]));
    share();
    assert_failure_mentions(&colleague.run(&["list"]), "cannot decrypt");
    assert_eq!(owner.value_of("TOKEN"), SECRET);
}

#[test]
fn edits_keep_the_permissions_of_the_vault() {
    let project = Project::with_vault();
    let vault = project.path(".env.age");
    assert_private(&vault);

    share_with_everybody(&vault);
    let shared = permissions_of(&vault);
    assert_success(&project.set("TOKEN", "x"));
    assert_eq!(permissions_of(&vault), shared);
    assert_success(&project.run(&["rekey", "-r", &public_key(&project)]));
    assert_eq!(permissions_of(&vault), shared);
}

#[test]
fn drop_recipients_alone_asks_for_force() {
    let project = Project::new();
    project.write_env("A=1");
    assert_failure_mentions(&project.run(&["encrypt", "--drop-recipients"]), "--force");
    assert_eq!(project.file_names(), [".env", "identity.txt"]);
}

#[test]
fn work_is_finished_when_messages_cannot_be_written() {
    let project = Project::new();
    project.write_env("A=1");
    let encrypted = project.prepare(BINARY).arg("encrypt").stderr(unwritable_stderr()).status().unwrap();
    assert_eq!(encrypted.code(), Some(0));
    assert_eq!(project.file_names(), [".env.age", "identity.txt"]);

    let mut set = project.prepare(BINARY);
    let status = set.args(["set", "A", "--empty"]).stderr(unwritable_stderr()).status().unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(project.value_of("A"), "");
}

#[test]
fn failures_keep_their_exit_code_when_messages_cannot_be_written() {
    let project = Project::with_vault();
    let exit_code = |arguments: &[&str]| {
        project.prepare(BINARY).args(arguments).stderr(unwritable_stderr()).status().unwrap().code()
    };
    assert_eq!(exit_code(&["encrypt", "missing"]), Some(1));
    assert_eq!(exit_code(&["unknown"]), Some(2));
    assert_eq!(exit_code(&["run", "--", "./missing"]), Some(127));
}

#[test]
fn usage_errors_name_the_option_but_not_the_typed_text() {
    let project = Project::with_vault();
    assert_failure_mentions(&project.run(&["run", SECRET]), "put -- before the command");
    assert_failure_mentions(&project.run(&["run"]), "put -- before the command");
    assert_failure_mentions(&project.run(&["rekey"]), "--recipient <PUBLIC_KEY>");
    assert_failure_mentions(&project.run(&["set"]), "<NAME>");
    assert_failure_mentions(&project.run(&["rekey", "-r"]), "--recipient <PUBLIC_KEY>");

    let empty_variable =
        project.prepare(BINARY).arg("list").env("COFFER_VAULT_IDENTITY", "").output().unwrap();
    assert_failure_mentions(&empty_variable, "COFFER_VAULT_IDENTITY");

    let option = format!("--{SECRET}");
    for arguments in [&["set", "A", SECRET][..], &["rekey", SECRET], &["list", &option], &[SECRET]] {
        assert_failure_mentions(&project.run(arguments), "coffer-vault: ");
    }
}

#[test]
fn public_key_prints_what_init_printed() {
    let project = Project::new();
    let output = project.run(&["public-key"]);
    assert_success(&output);
    assert_eq!(stdout(&output).trim_end(), public_key(&project));
}
