use std::ops::Range;

use super::{Entry, ParseError, Problem, is_valid_name};

/// Characters that lose their special meaning after a backslash inside double quotes.
pub const SHELL_ESCAPABLE: [char; 4] = ['\\', '"', '$', '`'];

const BYTE_ORDER_MARK: char = '\u{feff}';

pub fn parse_entries(text: &str) -> Result<Vec<Entry>, ParseError> {
    let mut parser = Parser { text, position: 0, line: 1 };
    let mut entries = Vec::new();
    parser.skip_byte_order_mark();
    while parser.move_to_next_assignment() {
        let entry = parser.read_entry()?;
        reject_duplicate(&entries, &entry)?;
        entries.push(entry);
    }
    Ok(entries)
}

fn reject_duplicate(entries: &[Entry], new: &Entry) -> Result<(), ParseError> {
    match entries.iter().find(|entry| entry.name == new.name) {
        Some(first) => {
            Err(ParseError { line: new.line, problem: Problem::DuplicateName { first_line: first.line } })
        }
        None => Ok(()),
    }
}

struct Parser<'a> {
    text: &'a str,
    position: usize,
    line: usize,
}

impl<'a> Parser<'a> {
    fn remaining(&self) -> &'a str {
        &self.text[self.position..]
    }

    fn rest_of_line(&self) -> &'a str {
        let remaining = self.remaining();
        remaining.split_once('\n').map_or(remaining, |(line, _)| line)
    }

    fn error(&self, problem: Problem) -> ParseError {
        ParseError { line: self.line, problem }
    }

    fn next_character(&mut self) -> Option<char> {
        let character = self.remaining().chars().next()?;
        self.position += character.len_utf8();
        if character == '\n' {
            self.line += 1;
        }
        Some(character)
    }

    fn skip_byte_order_mark(&mut self) {
        if self.text.starts_with(BYTE_ORDER_MARK) {
            self.position += BYTE_ORDER_MARK.len_utf8();
        }
    }

    fn skip_inline_space(&mut self) {
        let remaining = self.remaining();
        self.position += remaining.len() - remaining.trim_start_matches(is_inline_space).len();
    }

    fn skip_rest_of_line(&mut self) {
        self.position += self.rest_of_line().len();
        self.next_character();
    }

    /// Skips blank and comment lines. Returns `false` at the end of the text.
    fn move_to_next_assignment(&mut self) -> bool {
        while !self.remaining().is_empty() {
            let line = self.rest_of_line().trim_matches(is_inline_space);
            if !line.is_empty() && !line.starts_with('#') {
                return true;
            }
            self.skip_rest_of_line();
        }
        false
    }

    fn read_entry(&mut self) -> Result<Entry, ParseError> {
        let line = self.line;
        let first_line_start = self.position;
        let raw_name = self.read_name()?;
        let name = self.text[raw_name.clone()].to_owned();
        let value_start = self.position;
        self.skip_inline_space();
        let quoted_start = self.position;
        let (value, raw_value) = match self.remaining().chars().next() {
            Some('\'') => (self.read_single_quoted()?, quoted_start..self.position),
            Some('"') => (self.read_double_quoted()?, quoted_start..self.position),
            _ => {
                self.position = value_start;
                let value = self.read_unquoted();
                (value.to_owned(), self.position - value.len()..self.position)
            }
        };
        if value.contains('\0') {
            return Err(ParseError { line, problem: Problem::NulByte });
        }
        self.finish_line()?;
        Ok(Entry { name, value, line, raw_name, raw_value, raw_lines: first_line_start..self.position })
    }

    /// Reads up to and including the equals sign. Returns where the name is.
    fn read_name(&mut self) -> Result<Range<usize>, ParseError> {
        let (declaration, _) =
            self.rest_of_line().split_once('=').ok_or_else(|| self.error(Problem::MissingEquals))?;
        let declaration_end = self.position + declaration.trim_end_matches(is_inline_space).len();
        let name = without_export(declaration.trim_matches(is_inline_space));
        if !is_valid_name(name) {
            return Err(self.error(Problem::InvalidName));
        }
        self.position += declaration.len() + '='.len_utf8();
        Ok(declaration_end - name.len()..declaration_end)
    }

    /// Leaves the position right after the value, before any trailing space or comment.
    fn read_unquoted(&mut self) -> &'a str {
        let line = self.rest_of_line();
        let before_comment = &line[..comment_start(line).unwrap_or(line.len())];
        let without_trailing_space = before_comment.trim_end_matches(is_inline_space);
        self.position += without_trailing_space.len();
        without_trailing_space.trim_start_matches(is_inline_space)
    }

    fn read_single_quoted(&mut self) -> Result<String, ParseError> {
        let unterminated = self.error(Problem::UnterminatedQuote);
        self.next_character();
        let mut value = String::new();
        loop {
            match self.next_character() {
                None => return Err(unterminated),
                Some('\'') => return Ok(value),
                Some(character) => value.push(character),
            }
        }
    }

    fn read_double_quoted(&mut self) -> Result<String, ParseError> {
        let unterminated = self.error(Problem::UnterminatedQuote);
        self.next_character();
        let mut value = String::new();
        loop {
            match self.next_character() {
                None => return Err(unterminated),
                Some('"') => return Ok(value),
                Some('\\') => match self.next_character() {
                    None => return Err(unterminated),
                    Some(escaped) => push_escaped(&mut value, escaped),
                },
                Some(character) => value.push(character),
            }
        }
    }

    /// Only spaces and a comment may follow a value.
    fn finish_line(&mut self) -> Result<(), ParseError> {
        let line = self.rest_of_line();
        let before_comment = &line[..comment_start(line).unwrap_or(line.len())];
        if !before_comment.trim_matches(is_inline_space).is_empty() {
            return Err(self.error(Problem::TextAfterQuote));
        }
        self.skip_rest_of_line();
        Ok(())
    }
}

/// Carriage return counts as space, so files with Windows line endings work.
fn is_inline_space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\r')
}

fn without_export(declaration: &str) -> &str {
    match declaration.strip_prefix("export") {
        Some(rest) if rest.starts_with(is_inline_space) => rest.trim_start_matches(is_inline_space),
        _ => declaration,
    }
}

/// A `#` starts a comment only after a space, so `COLOR=#fff` and `URL=/a#b` keep their value.
fn comment_start(line: &str) -> Option<usize> {
    line.match_indices('#')
        .map(|(position, _)| position)
        .find(|&position| line[..position].ends_with(is_inline_space))
}

/// Unknown escapes keep their backslash, as in a POSIX shell.
fn push_escaped(value: &mut String, escaped: char) {
    match escaped {
        'n' => value.push('\n'),
        'r' => value.push('\r'),
        't' => value.push('\t'),
        _ if SHELL_ESCAPABLE.contains(&escaped) => value.push(escaped),
        _ => value.extend(['\\', escaped]),
    }
}
