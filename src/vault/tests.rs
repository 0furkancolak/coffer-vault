use super::*;

const TEXT: &str = "# note\nTOKEN='visible-secret'\n";

fn vault_for(identities: &[&Identity], text: &str) -> Vault {
    Vault {
        recipients: identities.iter().map(|identity| identity.to_public()).collect(),
        document: Document::parse(text.to_owned()).unwrap(),
    }
}

#[test]
fn every_recipient_can_open_the_vault() {
    let (first, second) = (Identity::generate(), Identity::generate());
    let ciphertext = vault_for(&[&first, &second], TEXT).seal().unwrap();

    for identity in [&first, &second] {
        let vault = Vault::open(&ciphertext, identity).ok().unwrap();
        assert_eq!(vault.document.text(), TEXT);
        assert_eq!(vault.recipients.len(), 2);
    }
}

#[test]
fn other_keys_and_damaged_files_are_rejected() {
    let owner = Identity::generate();
    let ciphertext = vault_for(&[&owner], TEXT).seal().unwrap();
    assert!(Vault::open(&ciphertext, &Identity::generate()).is_err());
    assert!(Vault::open(b"not an age file", &owner).is_err());
    assert!(Vault::open(&ciphertext[..ciphertext.len() - 1], &owner).is_err());

    let mut flipped = ciphertext;
    *flipped.last_mut().unwrap() ^= 1;
    assert!(Vault::open(&flipped, &owner).is_err());
}

#[test]
fn age_file_without_recipient_list_is_rejected() {
    let owner = Identity::generate();
    let ciphertext = age::encrypt(&owner.to_public(), TEXT.as_bytes()).unwrap();
    let error = Vault::open(&ciphertext, &owner).err().unwrap();
    assert!(error.to_string().contains("no recipient list"));
}

#[test]
fn oversized_vault_is_rejected() {
    let owner = Identity::generate();
    let text = format!("A={}", "x".repeat(MAX_PLAINTEXT_BYTES as usize));
    assert!(vault_for(&[&owner], &text).seal().is_err());
}
