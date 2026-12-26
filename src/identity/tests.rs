use super::*;

#[test]
fn created_identity_is_private_and_loadable() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("nested/identity.txt");
    let recipient = create(&path, Protection::None).unwrap();

    assert!(platform::is_private(&File::open(&path).unwrap()).unwrap());
    assert_eq!(load(&path).ok().unwrap().to_public().unwrap().to_string(), recipient.to_string());
}

#[test]
fn existing_identity_is_never_replaced() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("identity.txt");
    create(&path, Protection::None).unwrap();
    let before = fs::read(&path).unwrap();

    assert!(create(&path, Protection::None).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn identity_readable_by_others_is_refused() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("identity.txt");
    create(&path, Protection::None).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();

    assert!(load(&path).err().unwrap().to_string().contains("chmod 600"));
}

#[test]
fn unusable_identity_files_are_refused() {
    let key = PrivateKey::generate().to_file_text().unwrap();
    let two_keys = format!("{0}\n{0}\n", key.expose_secret());
    for contents in ["", "# only a comment\n", "garbage\n", &two_keys] {
        assert!(parse_identity(contents.as_bytes()).is_err());
    }
}

#[test]
fn locked_text_opens_only_with_its_passphrase() {
    let passphrase = "made up".to_owned().into();
    let locked = lock::lock(b"text", &passphrase).unwrap();
    assert!(keys::is_age_file(&locked) && !keys::is_age_file(b"# public key: age1pq1\n"));
    assert_eq!(lock::unlock(&locked, &passphrase).unwrap(), b"text");
    assert!(lock::unlock(&locked, &"made  up".to_owned().into()).is_err());
    assert!(lock::unlock(&locked[..locked.len() - 1], &passphrase).is_err());
}
