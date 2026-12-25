use super::*;

const TEXT: &str = "# note\nTOKEN='visible-secret'\n";

fn vault_for(identities: &[&PrivateKey], text: &str) -> Vault {
    let recipients = identities.iter().map(|identity| identity.to_public().unwrap()).collect();
    Vault::new(recipients, Document::parse(text.to_owned()).unwrap())
}

#[test]
fn every_recipient_can_open_the_vault() {
    let (first, second) = (PrivateKey::generate(), PrivateKey::generate());
    let ciphertext = vault_for(&[&first, &second], TEXT).seal().unwrap();

    for identity in [&first, &second] {
        let vault = Vault::open(&ciphertext, identity).ok().unwrap();
        assert_eq!(vault.document.text(), TEXT);
        assert_eq!(vault.recipients.len(), 2);
    }
}

#[test]
fn other_keys_and_damaged_files_are_rejected() {
    let owner = PrivateKey::generate();
    let ciphertext = vault_for(&[&owner], TEXT).seal().unwrap();
    assert!(Vault::open(&ciphertext, &PrivateKey::generate()).is_err());
    assert!(Vault::open(b"not an age file", &owner).is_err());
    assert!(Vault::open(&ciphertext[..ciphertext.len() - 1], &owner).is_err());

    let mut flipped = ciphertext;
    *flipped.last_mut().unwrap() ^= 1;
    assert!(Vault::open(&flipped, &owner).is_err());
}

#[test]
fn age_file_without_recipient_list_is_rejected() {
    let owner = age::pq::Identity::generate();
    let ciphertext = age::encrypt(&owner.to_public(), TEXT.as_bytes()).unwrap();
    let error = Vault::open(&ciphertext, &PrivateKey::Hybrid(owner)).err().unwrap();
    assert!(error.to_string().contains("no recipient list"));
}

#[test]
fn recipient_lines_are_removed_only_from_the_top() {
    let line = format!("{RECIPIENTS_PREFIX}key\n");
    assert_eq!(without_header_lines(&format!("{line}{line}A=1\n{line}")), format!("A=1\n{line}"));
    assert_eq!(without_header_lines(line.trim_end()), "");
    assert_eq!(without_header_lines(TEXT), TEXT);
}

#[test]
fn oversized_vault_is_rejected() {
    let owner = PrivateKey::generate();
    let text = format!("A={}", "x".repeat(MAX_PLAINTEXT_BYTES as usize));
    assert!(vault_for(&[&owner], &text).seal().is_err());
}

#[test]
fn change_times_are_kept_updated_and_dropped_by_name() {
    let owner = PrivateKey::generate();
    let document = |text: &str| Document::parse(text.to_owned()).unwrap();
    let mut vault = vault_for(&[&owner], "SAME=1\nOTHER=2\nGONE=3\n");
    vault.change_times = ChangeTimes::from_line("# coffer-vault changed: GONE=5 OTHER=6 SAME=7").unwrap();

    let vault = vault.with_document(document("SAME=1\nOTHER=x\nNEW=4\n"));
    let reopened = Vault::open(&vault.seal().unwrap(), &owner).ok().unwrap();
    assert_eq!(reopened.changed_at("SAME"), Some(7));
    assert!(reopened.changed_at("OTHER") > Some(6) && reopened.changed_at("NEW") > Some(6));
    assert_eq!(reopened.changed_at("GONE"), None);
    assert_eq!(reopened.document.text(), "SAME=1\nOTHER=x\nNEW=4\n");
}

#[test]
fn a_malformed_time_line_stays_an_ordinary_comment() {
    for line in ["# coffer-vault changed: ", "# coffer-vault changed: A", "# coffer-vault changed: A=x"] {
        let text = format!("{line}\nA=1\n");
        assert_eq!(split_change_times(&text).1, text);
    }
}
