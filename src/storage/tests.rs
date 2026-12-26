use super::*;

#[test]
fn reading_stops_at_the_limit() {
    assert_eq!(read_limited(&b"1234"[..], 4).unwrap(), b"1234");
    assert!(read_limited(&b"12345"[..], 4).is_err());
    assert!(read_limited(std::io::repeat(0), 4).is_err());
}

#[test]
fn failed_write_leaves_no_temporary_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("vault");
    fs::write(&path, "old").unwrap();

    let error = write_atomically(&path, b"new", Existing::Refuse { advice: "advice" }).unwrap_err();
    assert!(format!("{error:#}").ends_with("it already exists advice"));
    assert_eq!(fs::read(&path).unwrap(), b"old");
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn new_files_are_private_and_replaced_files_keep_their_mode() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("vault");
    let mode = || fs::metadata(&path).unwrap().permissions().mode() & 0o777;

    write_atomically(&path, b"new", Existing::Replace).unwrap();
    assert_eq!(mode(), 0o600);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    write_atomically(&path, b"newer", Existing::Replace).unwrap();
    assert_eq!(mode(), 0o644);
}

#[test]
fn writing_through_a_link_keeps_the_link() {
    let directory = tempfile::tempdir().unwrap();
    let (path, link) = (directory.path().join("vault"), directory.path().join("link"));
    fs::write(&path, "old").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&path, &link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(&path, &link).unwrap();

    write_atomically(&link, b"new", Existing::Replace).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(fs::read(&path).unwrap(), b"new");
}

#[test]
fn waiting_for_a_lock_times_out() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("vault");
    let timeout = Duration::from_millis(120);

    let held = lock_directory_of(&path, timeout).unwrap();
    let started = Instant::now();
    assert!(lock_directory_of(&path, timeout).is_err());
    assert!(started.elapsed() >= timeout);

    drop(held);
    assert!(lock_directory_of(&path, timeout).is_ok());
}
