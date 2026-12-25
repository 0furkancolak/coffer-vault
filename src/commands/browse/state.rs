//! What the list shows and how keys change it, independent of a terminal.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::dotenv;

#[derive(Clone)]
pub struct Variable {
    pub name: String,
    pub changed_at: Option<u64>,
}

/// A change that needs the vault.
pub enum Request {
    Quit,
    Set { name: String, value: String },
    Unset { name: String },
    Rename { old_name: String, new_name: String },
}

pub enum Mode {
    List,
    Filter,
    ConfirmUnset { name: String },
    NameForNew { typed: String },
    NameForRename { old_name: String, typed: String },
    Value { name: String, typed: String },
}

pub struct Browser {
    pub title: String,
    pub mode: Mode,
    pub filter: String,
    pub selected: usize,
    pub message: String,
    variables: Vec<Variable>,
}

impl Browser {
    pub fn new(title: String, variables: Vec<Variable>) -> Self {
        let (filter, message) = (String::new(), String::new());
        Self { title, mode: Mode::List, filter, selected: 0, message, variables }
    }

    pub fn refresh(&mut self, variables: Vec<Variable>, message: String) {
        self.variables = variables;
        self.message = message;
        self.keep_selection_in_range();
    }

    /// Variables whose name contains the filter, in any case.
    pub fn visible(&self) -> Vec<&Variable> {
        let filter = self.filter.to_ascii_lowercase();
        let matches = |variable: &&Variable| variable.name.to_ascii_lowercase().contains(&filter);
        self.variables.iter().filter(matches).collect()
    }

    /// Names stay on one line: a line break inside them becomes a space, which no name may have.
    pub fn paste(&mut self, text: &str) {
        let text = with_line_feeds(text);
        let is_value = matches!(self.mode, Mode::Value { .. });
        let text = if is_value { text } else { text.trim_end_matches('\n').replace('\n', " ") };
        if let Some(typed) = self.typed_text() {
            typed.push_str(&text);
        }
        self.keep_selection_in_range();
    }

    pub fn press(&mut self, key: KeyEvent) -> Option<Request> {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return (key.code == KeyCode::Char('c')).then_some(Request::Quit);
        }
        match self.mode {
            Mode::List => self.press_in_list(key.code),
            Mode::ConfirmUnset { .. } => self.answer_confirmation(key.code),
            _ => self.press_while_typing(key.code),
        }
    }

    fn press_in_list(&mut self, key: KeyCode) -> Option<Request> {
        self.message.clear();
        let selected = self.visible().get(self.selected).map(|variable| variable.name.clone());
        match (key, selected) {
            (KeyCode::Char('q') | KeyCode::Esc, _) => return Some(Request::Quit),
            (KeyCode::Up | KeyCode::Char('k'), _) => self.selected = self.selected.saturating_sub(1),
            (KeyCode::Down | KeyCode::Char('j'), _) => self.selected += 1,
            (KeyCode::Char('/'), _) => self.mode = Mode::Filter,
            (KeyCode::Char('n'), _) => self.mode = Mode::NameForNew { typed: String::new() },
            (KeyCode::Char('s'), Some(name)) => self.mode = Mode::Value { name, typed: String::new() },
            (KeyCode::Char('r'), Some(old_name)) => {
                self.mode = Mode::NameForRename { old_name, typed: String::new() };
            }
            (KeyCode::Char('d'), Some(name)) => self.mode = Mode::ConfirmUnset { name },
            _ => {}
        }
        self.keep_selection_in_range();
        None
    }

    fn answer_confirmation(&mut self, key: KeyCode) -> Option<Request> {
        match (std::mem::replace(&mut self.mode, Mode::List), key) {
            (Mode::ConfirmUnset { name }, KeyCode::Char('y')) => Some(Request::Unset { name }),
            _ => self.cancel(),
        }
    }

    fn press_while_typing(&mut self, key: KeyCode) -> Option<Request> {
        match key {
            KeyCode::Enter => return self.submit(),
            KeyCode::Esc => {
                self.filter.clear();
                return self.cancel();
            }
            KeyCode::Backspace => {
                self.typed_text()?.pop();
            }
            KeyCode::Char(character) => self.typed_text()?.push(character),
            _ => {}
        }
        self.keep_selection_in_range();
        None
    }

    fn submit(&mut self) -> Option<Request> {
        match std::mem::replace(&mut self.mode, Mode::List) {
            Mode::NameForNew { typed } if self.is_usable_new_name(&typed) => {
                self.mode = Mode::Value { name: typed, typed: String::new() };
                None
            }
            Mode::NameForRename { old_name, typed } if self.is_usable_new_name(&typed) => {
                Some(Request::Rename { old_name, new_name: typed })
            }
            Mode::Value { name, typed } => self.submit_value(name, &typed),
            _ => None,
        }
    }

    /// One final line break is dropped, as `set` does for a file or a pipe.
    fn submit_value(&mut self, name: String, typed: &str) -> Option<Request> {
        let value = typed.strip_suffix('\n').unwrap_or(typed);
        if value.is_empty() {
            self.message = "No value was typed, nothing changed".into();
            return None;
        }
        Some(Request::Set { name, value: value.into() })
    }

    fn is_usable_new_name(&mut self, name: &str) -> bool {
        if !dotenv::is_valid_name(name) {
            self.message = "That is not a valid variable name".into();
            return false;
        }
        if self.variables.iter().any(|variable| variable.name == name) {
            self.message = "That name already exists".into();
            return false;
        }
        true
    }

    fn cancel(&mut self) -> Option<Request> {
        self.mode = Mode::List;
        self.message = "cancelled".into();
        None
    }

    fn typed_text(&mut self) -> Option<&mut String> {
        match &mut self.mode {
            Mode::Filter => Some(&mut self.filter),
            Mode::NameForNew { typed } | Mode::NameForRename { typed, .. } | Mode::Value { typed, .. } => {
                Some(typed)
            }
            Mode::List | Mode::ConfirmUnset { .. } => None,
        }
    }

    fn keep_selection_in_range(&mut self) {
        self.selected = self.selected.min(self.visible().len().saturating_sub(1));
    }
}

/// Terminals usually send the line breaks of pasted text as carriage returns.
fn with_line_feeds(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}
