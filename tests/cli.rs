use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use tempfile::TempDir;

const BINARY: &str = env!("CARGO_BIN_EXE_coffer-vault");
const SECRET: &str = "s3cret-value";
const SIGTERM: i32 = 15;
/// How a shell reports SIGXFSZ (25).
const KILLED_BY_SIZE_LIMIT: i32 = 128 + 25;

/// A project directory with its own private key.
struct Project {
    directory: TempDir,
}

impl Project {
    fn new() -> Self {
        let project = Self { directory: tempfile::tempdir().unwrap() };
        assert_success(&project.run(&["init"]));
        project
    }

    fn with_vault() -> Self {
        let project = Self::new();
        project.write_env(&format!("# keep me\nexport TOKEN={SECRET}\nPORT=8080\n"));
        assert_success(&project.run(&["encrypt"]));
        project
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn write_env(&self, contents: &str) {
        fs::write(self.path(".env"), contents).unwrap();
    }

    fn vault_bytes(&self) -> Vec<u8> {
        fs::read(self.path(".env.age")).unwrap()
    }

    fn file_names(&self) -> Vec<String> {
        let entries = fs::read_dir(self.directory.path()).unwrap();
        let mut names: Vec<String> =
            entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    fn prepare(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command.current_dir(self.directory.path());
        command.env("COFFER_VAULT_IDENTITY", self.path("identity.txt"));
        command
    }

    fn run(&self, arguments: &[&str]) -> Output {
        self.prepare(BINARY).args(arguments).stdin(Stdio::null()).output().unwrap()
    }

    /// Runs a shell script in which `$0` is coffer-vault.
    fn shell(&self, script: &str) -> Output {
        self.prepare("sh").args(["-c", script, BINARY]).output().unwrap()
    }

    fn set(&self, name: &str, value: &str) -> Output {
        let mut child = self
            .prepare(BINARY)
            .args(["set", name])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A rejected name ends the program before it reads, so a broken pipe is fine here.
        let _ = child.stdin.take().unwrap().write_all(value.as_bytes());
        child.wait_with_output().unwrap()
    }

    fn value_of(&self, name: &str) -> String {
        let output = self.run(&["run", "--", "printenv", name]);
        assert_success(&output);
        stdout(&output).strip_suffix('\n').unwrap().to_owned()
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn assert_success(output: &Output) {
    assert!(output.status.success(), "{}", stderr(output));
}

fn assert_failure_mentions(output: &Output, expected: &str) {
    assert!(!output.status.success());
    assert!(stderr(output).contains(expected), "{}", stderr(output));
    assert_hides_secret(output);
}

fn assert_hides_secret(output: &Output) {
    assert!(!stdout(output).contains(SECRET) && !stderr(output).contains(SECRET));
}

#[test]
fn init_creates_a_private_file_and_prints_the_public_key() {
    let directory = tempfile::tempdir().unwrap();
    let identity = directory.path().join("identity.txt");
    let create = || Command::new(BINARY).args(["init", "--identity"]).arg(&identity).output().unwrap();

    let output = create();
    assert_success(&output);
    assert!(stdout(&output).starts_with("age1pq1"));
    assert!(!stderr(&output).contains("AGE-SECRET-KEY"));
    assert_eq!(fs::metadata(&identity).unwrap().permissions().mode() & 0o777, 0o600);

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

fn public_key(project: &Project) -> String {
    let identity = fs::read_to_string(project.path("identity.txt")).unwrap();
    identity.lines().next().unwrap().strip_prefix("# public key: ").unwrap().to_owned()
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
    let script = r#"echo typed | "$0" run -- sh -c 'cat; echo "$1:$PORT"; exit 7' sh --flag"#;
    let output = project.shell(script);
    assert_eq!(output.status.code(), Some(7));
    assert_eq!(stdout(&output), "typed\n--flag:8080\n");
}

#[test]
fn run_leaves_no_second_process_behind() {
    let project = Project::with_vault();
    let mut command = project.prepare(BINARY);
    let child = command.args(["run", "--", "sh", "-c", "echo $$"]).stdout(Stdio::piped()).spawn().unwrap();
    let pid = child.id();
    let output = child.wait_with_output().unwrap();
    assert_eq!(stdout(&output).trim(), pid.to_string());
}

#[test]
fn run_lets_signals_reach_the_command() {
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
    let lock = File::open(project.directory.path()).unwrap();
    lock.lock().unwrap();
    let child = project.prepare(BINARY).arg("encrypt").stderr(Stdio::piped()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let mut source = OpenOptions::new().append(true).open(project.path(".env")).unwrap();
    source.write_all(b"NEW=2\n").unwrap();
    lock.unlock().unwrap();

    assert_success(&child.wait_with_output().unwrap());
    assert_eq!(stdout(&project.run(&["list"])), "A\nNEW\n");
}

#[test]
fn empty_value_needs_an_explicit_flag() {
    let project = Project::with_vault();
    assert_failure_mentions(&project.shell(r#"false | "$0" set TOKEN"#), "--empty");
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
    let mode = || fs::metadata(&vault).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(), 0o600);

    fs::set_permissions(&vault, fs::Permissions::from_mode(0o644)).unwrap();
    assert_success(&project.set("TOKEN", "x"));
    assert_eq!(mode(), 0o644);
    assert_success(&project.run(&["rekey", "-r", &public_key(&project)]));
    assert_eq!(mode(), 0o644);
}

#[test]
fn drop_recipients_alone_asks_for_force() {
    let project = Project::new();
    project.write_env("A=1");
    assert_failure_mentions(&project.run(&["encrypt", "--drop-recipients"]), "--force");
    assert_eq!(project.file_names(), [".env", "identity.txt"]);
}

/// A stderr on which every write fails, as with a full disk or a closed pipe.
fn unwritable_stderr() -> Stdio {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    writer.into()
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
