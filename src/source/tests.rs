use super::*;

#[test]
fn unchanged_source_is_deleted() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(".env");
    fs::write(&path, "A=1").unwrap();
    remove_unchanged(&path, b"A=1").unwrap();
    assert!(!path.exists());
}

#[test]
fn source_changed_after_reading_is_kept() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(".env");
    fs::write(&path, "A=1\nNEW=2").unwrap();
    let error = remove_unchanged(&path, b"A=1").unwrap_err();
    assert!(error.to_string().contains("changed during encryption"));
    assert_eq!(fs::read(&path).unwrap(), b"A=1\nNEW=2");
}
