use std::fs::{self, File};
use std::path::Path;
use std::process::Command;

use super::*;

fn icacls(path: &Path, arguments: &[&str]) -> String {
    let output = Command::new("icacls").arg(path).args(arguments).output().unwrap();
    assert!(output.status.success());
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn temporary_in(directory: &Path) -> NamedTempFile {
    create_temporary(&Builder::new(), directory).unwrap()
}

#[test]
fn a_new_file_has_one_rule_for_its_owner() {
    let directory = tempfile::tempdir().unwrap();
    let file = temporary_in(directory.path());
    let rules = icacls(file.path(), &[]).to_lowercase();
    let user = std::env::var("USERNAME").unwrap().to_lowercase();
    assert_eq!(rules.matches(":(").count(), 1, "{rules}");
    assert!(rules.contains(&format!("\\{user}:(f)")), "{rules}");
    assert!(is_private(file.as_file()).unwrap());
}

#[test]
fn a_file_that_others_may_read_is_not_private() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("file");
    fs::write(&path, "").unwrap();
    // `*S-1-1-0` is everybody, whatever the language of the system is.
    icacls(&path, &["/grant", "*S-1-1-0:R"]);
    assert!(!is_private(&File::open(&path).unwrap()).unwrap());
}

#[test]
fn rules_can_be_copied_from_another_file() {
    let directory = tempfile::tempdir().unwrap();
    let shared = directory.path().join("shared");
    fs::write(&shared, "").unwrap();
    icacls(&shared, &["/grant", "*S-1-1-0:R"]);
    let file = temporary_in(directory.path());
    copy_permissions(&shared, file.as_file()).unwrap();
    let rules_of = |path: &Path| icacls(path, &[]).matches(":(").count();
    assert_eq!(rules_of(file.path()), rules_of(&shared));
    assert!(!is_private(file.as_file()).unwrap());
}

#[test]
fn the_lock_leaves_no_file_behind() {
    let directory = tempfile::tempdir().unwrap();
    let mut first = DirectoryLock::prepare(directory.path()).unwrap();
    let mut second = DirectoryLock::prepare(directory.path()).unwrap();
    first.try_lock().unwrap();
    assert!(matches!(second.try_lock(), Err(TryLockError::WouldBlock)));
    drop(first);
    second.try_lock().unwrap();
    drop(second);
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 0);
}

#[test]
fn a_file_can_be_replaced_while_somebody_reads_it() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("file");
    fs::write(&path, "old").unwrap();
    let mut reader = File::open(&path).unwrap();
    replace(temporary_in(directory.path()), &path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"");
    assert_eq!(io::read_to_string(&mut reader).unwrap(), "old");
}
