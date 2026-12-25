//! Who can open a vault, with post-quantum and with classic age keys.

use std::fs;
use std::os::unix::fs::PermissionsExt;

use crate::project::*;

/// Throwaway keys made with `age-keygen` for these tests.
const CLASSIC_IDENTITY: &str = include_str!("../fixtures/classic-identity.txt");
const CLASSIC_COLLEAGUE: &str = include_str!("../fixtures/classic-colleague.txt");

fn classic_project(identity: &str) -> Project {
    let project = Project { directory: tempfile::tempdir().unwrap() };
    let path = project.path("identity.txt");
    fs::write(&path, identity).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    project
}

fn own_key(project: &Project) -> String {
    stdout(&project.run(&["public-key"])).trim_end().to_owned()
}

fn hand_vault_over(from: &Project, to: &Project) {
    fs::copy(from.path(".env.age"), to.path(".env.age")).unwrap();
}

#[test]
fn recipients_can_be_listed_added_and_removed() {
    let (owner, colleague) = (Project::with_vault(), Project::new());
    let (own, other) = (own_key(&owner), own_key(&colleague));
    assert_eq!(stdout(&owner.run(&["recipients"])), format!("{own}\n"));

    assert_success(&owner.run(&["add-recipient", &other]));
    assert_eq!(stdout(&owner.run(&["recipients"])), format!("{own}\n{other}\n"));
    hand_vault_over(&owner, &colleague);
    assert_eq!(colleague.value_of("TOKEN"), SECRET);

    assert_success(&owner.run(&["remove-recipient", &other]));
    hand_vault_over(&owner, &colleague);
    assert_failure_mentions(&colleague.run(&["list"]), "cannot decrypt");
    assert_eq!(owner.value_of("TOKEN"), SECRET);
}

#[test]
fn impossible_recipient_changes_leave_the_vault_alone() {
    let (owner, stranger) = (Project::with_vault(), Project::new());
    let (own, other) = (own_key(&owner), own_key(&stranger));
    let before = owner.vault_bytes();
    for (arguments, expected) in [
        (["add-recipient", SECRET], "recipient 1 is not"),
        (["add-recipient", &own], "can already open"),
        (["remove-recipient", &other], "key 1 is not a recipient"),
        (["remove-recipient", &own], "at least one recipient"),
    ] {
        assert_failure_mentions(&owner.run(&arguments), expected);
        assert_eq!(owner.vault_bytes(), before);
    }
    assert_success(&owner.run(&["add-recipient", &other]));
    assert_failure_mentions(&owner.run(&["remove-recipient", &own]), "your own key");
}

#[test]
fn classic_keys_work_for_every_step() {
    let (owner, colleague) = (classic_project(CLASSIC_IDENTITY), classic_project(CLASSIC_COLLEAGUE));
    assert!(CLASSIC_IDENTITY.contains(&own_key(&owner)));
    owner.write_env(&format!("TOKEN={SECRET}\n"));
    assert_success(&owner.run(&["encrypt"]));
    assert_success(&owner.run(&["add-recipient", &own_key(&colleague)]));
    assert_success(&owner.set("PORT", "1"));

    hand_vault_over(&owner, &colleague);
    assert_eq!(colleague.value_of("TOKEN"), SECRET);
    assert_eq!(colleague.value_of("PORT"), "1");
}

#[test]
fn classic_and_post_quantum_keys_cannot_share_a_vault() {
    let (owner, classic) = (Project::with_vault(), classic_project(CLASSIC_IDENTITY));
    let before = owner.vault_bytes();
    let output = owner.run(&["add-recipient", &own_key(&classic)]);
    assert_failure_mentions(&output, "cannot be mixed in one vault");
    assert_eq!(owner.vault_bytes(), before);
}

#[test]
fn json_list_shows_when_a_value_changed() {
    let project = Project::with_vault();
    let changed_at = |name: &str| {
        let list = stdout(&project.run(&["list", "--json"]));
        let start = format!("{{\"name\":\"{name}\",\"changed_at\":");
        let rest = &list[list.find(&start).unwrap_or_else(|| panic!("{list}")) + start.len()..];
        rest[..rest.find('}').unwrap()].parse::<u64>().unwrap()
    };
    let (token, port) = (changed_at("TOKEN"), changed_at("PORT"));
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert_success(&project.set("PORT", "9"));
    assert_success(&project.set("TOKEN", SECRET));
    assert_eq!(changed_at("TOKEN"), token, "the value stayed the same");
    assert!(changed_at("PORT") > port);

    let output = project.run(&["list", "--json"]);
    assert_hides_secret(&output);
    assert_eq!(stdout(&output).lines().count(), 1);
}
