//! The `.env` format: parsing with line numbers, and editing one value in place.

mod parser;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;

/// One assignment. It has no `Debug` so that a value cannot be printed by accident.
pub struct Entry {
    pub name: String,
    pub value: String,
    line: usize,
    raw_name: Range<usize>,
    raw_value: Range<usize>,
    /// Every line of the assignment, including the last line break.
    raw_lines: Range<usize>,
}

/// A valid `.env` file: the original text and the assignments found in it.
pub struct Document {
    text: String,
    entries: Vec<Entry>,
}

/// The names a merge touched, in the order of the merged file.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MergedNames {
    pub added: Vec<String>,
    pub changed: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub problem: Problem,
}

/// Problems never carry the text of the line, because it may contain a value.
#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    InvalidUtf8,
    MissingEquals,
    InvalidName,
    DuplicateName { first_line: usize },
    UnterminatedQuote,
    TextAfterQuote,
    NulByte,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.problem)
    }
}

impl std::error::Error for ParseError {}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUtf8 => formatter.write_str("not valid UTF-8"),
            Self::MissingEquals => formatter.write_str("expected NAME=value"),
            Self::InvalidName => formatter.write_str("invalid variable name"),
            Self::DuplicateName { first_line } => {
                write!(formatter, "variable is already defined on line {first_line}")
            }
            Self::UnterminatedQuote => formatter.write_str("quote is never closed"),
            Self::TextAfterQuote => formatter.write_str("unexpected text after closing quote"),
            Self::NulByte => formatter.write_str("value contains a NUL byte"),
        }
    }
}

impl Document {
    pub fn parse_bytes(bytes: Vec<u8>) -> Result<Self, ParseError> {
        let text = String::from_utf8(bytes).map_err(|error| {
            let valid_length = error.utf8_error().valid_up_to();
            let line = 1 + count_newlines(&error.as_bytes()[..valid_length]);
            ParseError { line, problem: Problem::InvalidUtf8 }
        })?;
        Self::parse(text)
    }

    pub fn parse(text: String) -> Result<Self, ParseError> {
        let entries = parser::parse_entries(&text)?;
        Ok(Self { text, entries })
    }

    pub fn empty() -> Self {
        Self { text: String::new(), entries: Vec::new() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn into_entries(self) -> Vec<Entry> {
        self.entries
    }

    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    /// Returns the document with one variable changed or appended. Everything else, including
    /// comments, stays as it was.
    pub fn with_value(&self, name: &str, value: &str) -> Result<Self, ParseError> {
        let quoted = quote(value);
        let mut text = self.text.clone();
        match self.entry(name) {
            Some(entry) => text.replace_range(entry.raw_value.clone(), &quoted),
            None => append_assignment(&mut text, name, &quoted),
        }
        Self::parse(text)
    }

    /// Takes over every name and value of another document. Its comments are not copied.
    pub fn merged(&self, other: &Self) -> Result<(Self, MergedNames), ParseError> {
        let current: HashMap<&str, &Entry> =
            self.entries.iter().map(|entry| (entry.name.as_str(), entry)).collect();
        let mut names = MergedNames::default();
        let mut replacements = Vec::new();
        let mut additions = Vec::new();
        for new in &other.entries {
            match current.get(new.name.as_str()) {
                Some(old) if old.value == new.value => {}
                Some(old) => {
                    names.changed.push(new.name.clone());
                    replacements.push((old.raw_value.clone(), quote(&new.value)));
                }
                None => {
                    names.added.push(new.name.clone());
                    additions.push(new);
                }
            }
        }

        let mut text = self.text.clone();
        // From the end to the start, so that earlier positions stay valid.
        replacements.sort_by_key(|(position, _)| std::cmp::Reverse(position.start));
        for (position, value) in replacements {
            text.replace_range(position, &value);
        }
        for new in additions {
            append_assignment(&mut text, &new.name, &quote(&new.value));
        }
        Ok((Self::parse(text)?, names))
    }

    /// Removes the lines of an assignment, with any comment on them.
    pub fn without(&self, entry: &Entry) -> Result<Self, ParseError> {
        let mut text = self.text.clone();
        text.replace_range(entry.raw_lines.clone(), "");
        Self::parse(text)
    }

    pub fn renamed(&self, entry: &Entry, new_name: &str) -> Result<Self, ParseError> {
        let mut text = self.text.clone();
        text.replace_range(entry.raw_name.clone(), new_name);
        Self::parse(text)
    }
}

pub fn is_valid_name(name: &str) -> bool {
    let is_name_character = |character: char| character == '_' || character.is_ascii_alphanumeric();
    !name.is_empty()
        && !name.starts_with(|first: char| first.is_ascii_digit())
        && name.chars().all(is_name_character)
}

fn append_assignment(text: &mut String, name: &str, quoted_value: &str) {
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("{name}={quoted_value}\n"));
}

/// Quotes a value so that both this parser and a POSIX shell read it back unchanged.
fn quote(value: &str) -> String {
    if !value.contains('\'') {
        return format!("'{value}'");
    }
    let mut quoted = String::from('"');
    for character in value.chars() {
        if parser::SHELL_ESCAPABLE.contains(&character) {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    quoted
}

fn count_newlines(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&byte| byte == b'\n').count()
}
