use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::state::{Browser, Request, Variable};
use super::view;

const SECRET: &str = "typed-secret";

fn browser() -> Browser {
    let variables = ["TOKEN", "PORT", "TOKEN_ID"];
    let to_variable = |name: &str| Variable { name: name.into(), changed_at: None };
    Browser::new("test".into(), variables.into_iter().map(to_variable).collect())
}

fn press(browser: &mut Browser, key: KeyCode) -> Option<Request> {
    browser.press(KeyEvent::new(key, KeyModifiers::NONE))
}

fn type_text(browser: &mut Browser, text: &str) {
    for character in text.chars() {
        assert!(press(browser, KeyCode::Char(character)).is_none());
    }
}

fn screen(browser: &Browser) -> String {
    let mut terminal = Terminal::new(TestBackend::new(80, 10)).unwrap();
    terminal.draw(|frame| view::draw(frame, browser)).unwrap();
    terminal.backend().to_string()
}

fn visible_names(browser: &Browser) -> Vec<&str> {
    browser.visible().into_iter().map(|variable| variable.name.as_str()).collect()
}

#[test]
fn a_typed_value_is_never_drawn() {
    let mut browser = browser();
    type_text(&mut browser, "s");
    let before = screen(&browser);
    type_text(&mut browser, SECRET);
    browser.paste("\nsecond line");
    assert_eq!(screen(&browser), before, "not even the length may show");

    match press(&mut browser, KeyCode::Enter) {
        Some(Request::Set { name, value }) => {
            assert_eq!(name, "TOKEN");
            assert_eq!(value, format!("{SECRET}\nsecond line"));
        }
        _ => panic!("expected a new value"),
    }
}

/// Terminals usually send the line breaks of pasted text as carriage returns.
#[test]
fn pasted_line_breaks_are_stored_as_line_feeds() {
    for (pasted, expected) in
        [("a\rb\rc", "a\nb\nc"), ("a\r\nb\r\n\r\nc", "a\nb\n\nc"), ("a\nb", "a\nb"), ("a\rb\r", "a\nb")]
    {
        let mut browser = browser();
        type_text(&mut browser, "s");
        browser.paste(pasted);
        assert!(
            matches!(press(&mut browser, KeyCode::Enter), Some(Request::Set { value, .. }) if value == expected),
            "{pasted:?}"
        );
    }
}

#[test]
fn a_pasted_line_break_alone_is_no_value() {
    let mut browser = browser();
    type_text(&mut browser, "s");
    browser.paste("\r");
    assert!(press(&mut browser, KeyCode::Enter).is_none());
    assert!(!browser.message.is_empty());
}

#[test]
fn names_and_the_filter_stay_on_one_line() {
    let mut browser = browser();
    type_text(&mut browser, "/");
    browser.paste("port\r");
    assert_eq!(visible_names(&browser), ["PORT"]);
    press(&mut browser, KeyCode::Esc);

    type_text(&mut browser, "r");
    browser.paste("NEW\r\n");
    assert!(
        matches!(press(&mut browser, KeyCode::Enter), Some(Request::Rename { new_name, .. }) if new_name == "NEW")
    );

    type_text(&mut browser, "n");
    browser.paste("ONE\rTWO");
    assert!(press(&mut browser, KeyCode::Enter).is_none());
    assert_eq!(browser.message, "That is not a valid variable name", "two lines are not joined to one name");
}

#[test]
fn letters_are_commands_only_in_the_list() {
    let mut browser = browser();
    type_text(&mut browser, "sqqdy");
    assert!(
        matches!(press(&mut browser, KeyCode::Enter), Some(Request::Set { value, .. }) if value == "qqdy")
    );
    assert!(matches!(press(&mut browser, KeyCode::Char('q')), Some(Request::Quit)));
}

#[test]
fn filter_limits_the_list_and_the_selection() {
    let mut browser = browser();
    type_text(&mut browser, "jj");
    assert_eq!(browser.selected, 2);
    type_text(&mut browser, "/por");
    assert_eq!((visible_names(&browser), browser.selected), (vec!["PORT"], 0));
    press(&mut browser, KeyCode::Enter);
    type_text(&mut browser, "d");
    assert!(
        matches!(press(&mut browser, KeyCode::Char('y')), Some(Request::Unset { name }) if name == "PORT")
    );

    type_text(&mut browser, "/zzz");
    press(&mut browser, KeyCode::Enter);
    type_text(&mut browser, "sdr");
    assert_eq!(visible_names(&browser).len(), 0);
    type_text(&mut browser, "/");
    press(&mut browser, KeyCode::Esc);
    assert_eq!(visible_names(&browser).len(), 3);
}

#[test]
fn unusable_names_and_empty_values_are_refused() {
    let mut browser = browser();
    for name in ["1A", "PORT", "", "A=typed-secret"] {
        for command in ["n", "r"] {
            type_text(&mut browser, command);
            type_text(&mut browser, name);
            assert!(press(&mut browser, KeyCode::Enter).is_none());
            assert!(!browser.message.is_empty() && !browser.message.contains(SECRET));
        }
    }
    type_text(&mut browser, "nNEW");
    assert!(press(&mut browser, KeyCode::Enter).is_none());
    assert!(press(&mut browser, KeyCode::Enter).is_none(), "an empty value is not stored");
}

#[test]
fn escape_and_other_keys_cancel() {
    let mut browser = browser();
    for start in ["s", "n", "r", "d"] {
        type_text(&mut browser, start);
        assert!(press(&mut browser, KeyCode::Esc).is_none());
        assert_eq!(browser.message, "cancelled");
    }
    let interrupt = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    type_text(&mut browser, "s");
    assert!(matches!(browser.press(interrupt), Some(Request::Quit)));
}

#[test]
fn ages_use_a_fitting_unit() {
    let texts = [59, 60, 3_600, 86_400 * 3].map(view::age_text);
    assert_eq!(texts, ["changed just now", "changed 1 min ago", "changed 1 h ago", "changed 3 days ago"]);
}
