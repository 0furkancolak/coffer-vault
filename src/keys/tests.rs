use super::*;

const CLASSIC_FILE: &str = include_str!("../../tests/fixtures/classic-identity.txt");

fn classic_key() -> PrivateKey {
    PrivateKey::parse(CLASSIC_FILE.lines().last().unwrap()).ok().unwrap()
}

#[test]
fn both_kinds_survive_a_round_trip() {
    for key in [PrivateKey::generate(), classic_key()] {
        let text = key.to_file_text().unwrap();
        let reread = PrivateKey::parse(text.expose_secret().lines().last().unwrap()).ok().unwrap();
        let public_key = key.to_public().ok().unwrap();
        assert!(public_key == reread.to_public().ok().unwrap());
        assert!(PublicKey::parse(&format!(" {public_key}\n")).ok().unwrap() == public_key);
    }
}

#[test]
fn private_key_passed_as_recipient_is_not_repeated() {
    for key in [PrivateKey::generate(), classic_key()] {
        let text = key.to_file_text().unwrap();
        let private_key = text.expose_secret().lines().last().unwrap().to_owned();
        let error = parse_public_keys(std::slice::from_ref(&private_key)).err().unwrap();
        let message = format!("{error:#}");
        assert!(message.contains("recipient 1"));
        assert!(!message.contains(&private_key));
    }
}

#[test]
fn damaged_public_keys_are_rejected() {
    let classic = classic_key().to_public().ok().unwrap().to_string();
    let hybrid = PrivateKey::generate().to_public().ok().unwrap().to_string();
    for key in [&classic, &hybrid] {
        let last = if key.ends_with('q') { "p" } else { "q" };
        assert!(PublicKey::parse(&format!("{}{last}", &key[..key.len() - 1])).is_err());
        assert!(PublicKey::parse(&key[..key.len() - 1]).is_err());
    }
    assert!(PublicKey::parse("").is_err());
}

#[test]
fn kinds_cannot_be_mixed() {
    let classic = || classic_key().to_public().ok().unwrap();
    let hybrid = || PrivateKey::generate().to_public().ok().unwrap();
    assert!(ensure_same_kind(&[classic(), classic()]).is_ok());
    assert!(ensure_same_kind(&[hybrid(), hybrid()]).is_ok());
    assert!(ensure_same_kind(&[hybrid(), classic()]).is_err());
}
