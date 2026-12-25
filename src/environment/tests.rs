use super::*;

#[test]
fn vault_files_are_recognised_by_name() {
    assert_eq!(vault_file(".env.age"), Some(VaultFile::Default));
    assert_eq!(vault_file(".env.eu-1.age"), Some(VaultFile::Named("eu-1".into())));
    for other in [".env", ".env.prod", "env.age", ".env..age", ".env.a.b.age", ".envprod.age", ".age"] {
        assert_eq!(vault_file(other), None, "{other}");
    }
}

#[test]
fn names_and_paths_are_told_apart() {
    assert_eq!(vault_path_of("prod"), PathBuf::from(".env.prod.age"));
    for path in ["./prod", ".env.age", "../prod", "/x", ""] {
        assert_eq!(vault_path_of(path), PathBuf::from(path));
    }
}
