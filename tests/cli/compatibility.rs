//! The fixtures were written by commit cf45b4a with a throwaway key and made-up values.

use std::fs;
use std::os::unix::fs::PermissionsExt;

use crate::project::*;

const IDENTITY: &[u8] = include_bytes!("../fixtures/identity.txt");
const VAULT: &[u8] = include_bytes!("../fixtures/vault.age");

#[test]
fn vaults_from_earlier_versions_can_be_read_and_edited() {
    let project = Project::new();
    fs::write(project.path("identity.txt"), IDENTITY).unwrap();
    fs::set_permissions(project.path("identity.txt"), fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(project.path(".env.age"), VAULT).unwrap();

    assert_eq!(project.value_of("TOKEN"), "demo value");
    assert_success(&project.set("PORT", "9090"));
    assert_eq!(project.value_of("PORT"), "9090");
    assert_eq!(stdout(&project.run(&["list"])), "TOKEN\nPORT\n");
}
