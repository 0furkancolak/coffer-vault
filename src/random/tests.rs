use std::collections::HashSet;

use super::*;

#[test]
fn every_character_of_an_alphabet_is_used_and_no_other() {
    for (alphabet, size) in
        [(Alphabet::Alphanumeric, 62), (Alphabet::Hex, 16), (Alphabet::UrlSafe, 64), (Alphabet::Symbols, 94)]
    {
        let text = text(alphabet, 20_000).unwrap();
        assert_eq!(text.len(), 20_000);
        assert_eq!(text.chars().collect::<HashSet<_>>().len(), size);
    }
}

#[test]
fn values_differ() {
    assert_ne!(text(Alphabet::Hex, 32).unwrap(), text(Alphabet::Hex, 32).unwrap());
}
