//! Consoles of Windows do not mark pasted text. It arrives as single keys, so a line break in it
//! would count as Enter and store a cut value, and the rest would be taken for commands.

use std::collections::VecDeque;
use std::io;
use std::time::Duration;

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};

const ALT_GR: KeyModifiers = KeyModifiers::CONTROL.union(KeyModifiers::ALT);
/// Pasted keys are all there at once. Nobody types two of them within this time.
const PAUSE_BETWEEN_TYPED_KEYS: Duration = Duration::from_millis(15);

#[derive(Default)]
pub struct Events {
    waiting: VecDeque<Event>,
}

impl Events {
    pub fn open() -> anyhow::Result<Self> {
        Ok(Self::default())
    }

    /// Nothing was changed in the terminal that would have to be undone.
    pub fn close() -> io::Result<()> {
        Ok(())
    }

    pub fn next(&mut self) -> io::Result<Event> {
        if let Some(event) = self.waiting.pop_front() {
            return Ok(event);
        }
        let mut burst = vec![event::read()?];
        while event::poll(PAUSE_BETWEEN_TYPED_KEYS)? {
            burst.push(event::read()?);
        }
        burst.retain(is_wanted);
        burst.iter_mut().for_each(accept_alt_gr);
        self.waiting = match pasted_text(&burst) {
            Some(text) => VecDeque::from([Event::Paste(text)]),
            None => burst.into(),
        };
        // An event that means nothing makes the caller draw and ask again.
        Ok(self.waiting.pop_front().unwrap_or(Event::FocusGained))
    }
}

/// Windows also reports when a key is let go.
fn is_wanted(event: &Event) -> bool {
    !matches!(event, Event::Key(key) if key.kind == KeyEventKind::Release)
}

/// Characters such as @ are typed with AltGr on many keyboards. It arrives as Ctrl and Alt, and
/// anything with Ctrl would be taken for a command.
fn accept_alt_gr(event: &mut Event) {
    if let Event::Key(key) = event
        && key.modifiers.contains(ALT_GR)
    {
        key.modifiers.remove(ALT_GR);
    }
}

/// The text of a burst that contains nothing but text and has at least two characters.
fn pasted_text(burst: &[Event]) -> Option<String> {
    let text: String = burst.iter().map(character_of).collect::<Option<_>>()?;
    (text.chars().count() > 1).then_some(text)
}

fn character_of(event: &Event) -> Option<char> {
    let Event::Key(key) = event else {
        return None;
    };
    let is_command = key.modifiers.intersects(ALT_GR);
    match key.code {
        KeyCode::Char(character) if !is_command => Some(character),
        KeyCode::Enter => Some('\n'),
        KeyCode::Tab => Some('\t'),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
