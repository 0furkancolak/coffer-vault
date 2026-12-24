use super::*;

#[test]
fn created_identity_is_private_and_loadable() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("nested/identity.txt");
    let recipient = create(&path, Protection::None).unwrap();

    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(load(&path).ok().unwrap().to_public().to_string(), recipient.to_string());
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

#[test]
fn identity_readable_by_others_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("identity.txt");
    create(&path, Protection::None).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();

    assert!(load(&path).err().unwrap().to_string().contains("chmod 600"));
}

#[test]
fn unusable_identity_files_are_refused() {
    let key = Identity::generate().to_string();
    let two_keys = format!("{0}\n{0}\n", key.expose_secret());
    for contents in ["", "# only a comment\n", "garbage\n", &two_keys] {
        assert!(parse_identity(contents.as_bytes()).is_err());
    }
}

#[test]
fn private_key_passed_as_recipient_is_not_repeated() {
    let private_key = Identity::generate().to_string().expose_secret().to_owned();
    let error = parse_recipients(std::slice::from_ref(&private_key)).unwrap_err();
    let message = format!("{error:#}");
    assert!(message.contains("recipient 1"));
    assert!(!message.contains(&private_key));
}

#[test]
fn locked_text_opens_only_with_its_passphrase() {
    let passphrase = "made up".to_owned().into();
    let locked = lock::lock(b"text", &passphrase).unwrap();
    assert!(lock::is_locked(&locked) && !lock::is_locked(b"# public key: age1pq1\n"));
    assert_eq!(lock::unlock(&locked, &passphrase).unwrap(), b"text");
    assert!(lock::unlock(&locked, &"made  up".to_owned().into()).is_err());
    assert!(lock::unlock(&locked[..locked.len() - 1], &passphrase).is_err());
}
