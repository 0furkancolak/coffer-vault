use ratatui::crossterm::event::KeyEvent;

use super::*;

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

#[test]
fn several_characters_at_once_are_a_paste() {
    let burst = ['a', 'b'].map(|character| key(KeyCode::Char(character)));
    let burst = [&burst[..], &[key(KeyCode::Enter), key(KeyCode::Char('d'))]].concat();
    assert_eq!(pasted_text(&burst).unwrap(), "ab\nd");
}

#[test]
fn single_keys_and_commands_are_not() {
    let control_c = Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    for burst in [
        vec![key(KeyCode::Enter)],
        vec![key(KeyCode::Char('q'))],
        vec![key(KeyCode::Down), key(KeyCode::Down)],
        vec![key(KeyCode::Char('q')), control_c],
    ] {
        assert!(pasted_text(&burst).is_none(), "{burst:?}");
    }
}

#[test]
fn characters_typed_with_alt_gr_are_text() {
    let mut event = Event::Key(KeyEvent::new(KeyCode::Char('@'), ALT_GR));
    accept_alt_gr(&mut event);
    assert_eq!(event, key(KeyCode::Char('@')));
}
