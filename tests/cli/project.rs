use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

pub const BINARY: &str = env!("CARGO_BIN_EXE_coffer-vault");
pub const SECRET: &str = "s3cret-value";
/// How a shell reports SIGXFSZ (25).
#[cfg(unix)]
pub const KILLED_BY_SIZE_LIMIT: i32 = 128 + 25;
/// How a shell reports SIGINT (2).
#[cfg(unix)]
pub const KILLED_BY_INTERRUPT: i32 = 128 + 2;

/// The program in `examples/probe.rs`. Cargo puts it next to the tested one.
pub fn probe() -> String {
    let file_name = format!("probe{}", std::env::consts::EXE_SUFFIX);
    let path = Path::new(BINARY).with_file_name("examples").join(file_name);
    path.into_os_string().into_string().unwrap()
}

/// A project directory with its own private key.
pub struct Project {
    pub directory: TempDir,
}

impl Project {
    pub fn new() -> Self {
        let project = Self { directory: tempfile::tempdir().unwrap() };
        assert_success(&project.run(&["init"]));
        project
    }

    pub fn with_vault() -> Self {
        let project = Self::new();
        project.write_env(&format!("# keep me\nexport TOKEN={SECRET}\nPORT=8080\n"));
        assert_success(&project.run(&["encrypt"]));
        project
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    pub fn write_env(&self, contents: &str) {
        fs::write(self.path(".env"), contents).unwrap();
    }

    pub fn vault_bytes(&self) -> Vec<u8> {
        fs::read(self.path(".env.age")).unwrap()
    }

    pub fn file_names(&self) -> Vec<String> {
        let entries = fs::read_dir(self.directory.path()).unwrap();
        let mut names: Vec<String> =
            entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    pub fn prepare(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command.current_dir(self.directory.path());
        command.env("COFFER_VAULT_IDENTITY", self.path("identity.txt"));
        command
    }

    pub fn run(&self, arguments: &[&str]) -> Output {
        self.prepare(BINARY).args(arguments).stdin(Stdio::null()).output().unwrap()
    }

    /// Runs a shell script in which `$0` is coffer-vault.
    #[cfg(unix)]
    pub fn shell(&self, script: &str) -> Output {
        self.prepare("sh").args(["-c", script, BINARY]).output().unwrap()
    }

    pub fn set(&self, name: &str, value: &str) -> Output {
        self.run_with_input(&["set", name], value)
    }

    pub fn run_with_input(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = self
            .prepare(BINARY)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A rejected name ends the program before it reads, so a broken pipe is fine here.
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        child.wait_with_output().unwrap()
    }

    pub fn value_of(&self, name: &str) -> String {
        let output = self.run(&["run", "--", &probe(), "show", name]);
        assert_success(&output);
        stdout(&output).strip_suffix('\n').unwrap().to_owned()
    }
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

pub fn assert_success(output: &Output) {
    assert!(output.status.success(), "{}", stderr(output));
}

pub fn assert_failure_mentions(output: &Output, expected: &str) {
    assert!(!output.status.success());
    assert!(stderr(output).contains(expected), "{}", stderr(output));
    assert_hides_secret(output);
}

pub fn assert_hides_secret(output: &Output) {
    assert!(!stdout(output).contains(SECRET) && !stderr(output).contains(SECRET));
}

pub fn public_key(project: &Project) -> String {
    let identity = fs::read_to_string(project.path("identity.txt")).unwrap();
    identity.lines().next().unwrap().strip_prefix("# public key: ").unwrap().to_owned()
}

/// A stderr on which every write fails, as with a full disk or a closed pipe.
pub fn unwritable_stderr() -> Stdio {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    writer.into()
}
