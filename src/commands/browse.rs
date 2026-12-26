//! `browse`: a full-screen list of names. Values are never drawn, not even while typing.

#[cfg(windows)]
mod pasted;
mod state;
#[cfg(test)]
mod tests;
mod view;

use std::io::{self, IsTerminal};

use anyhow::{Context, Result, ensure};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{Event, KeyEventKind};
#[cfg(unix)]
use ratatui::crossterm::{
    event::{self, DisableBracketedPaste, EnableBracketedPaste},
    execute,
};

#[cfg(windows)]
use self::pasted::Events;
use self::state::{Browser, Request, Variable};
use super::{Session, edit};

pub fn browse(session: &Session) -> Result<()> {
    ensure!(io::stdin().is_terminal() && io::stdout().is_terminal(), "browse needs a terminal");
    // Loaded first, because a passphrase cannot be asked for behind the full-screen view.
    let browser = Browser::new(session.vault.display().to_string(), load_variables(session)?);

    let mut terminal = ratatui::try_init().context("cannot start the full-screen view")?;
    let result = Events::open().and_then(|events| handle_events(session, browser, &mut terminal, events));
    let paste_restored = Events::close();
    let screen_restored = ratatui::try_restore();
    result?;
    paste_restored.and(screen_restored).context("cannot restore the terminal")
}

fn load_variables(session: &Session) -> Result<Vec<Variable>> {
    let vault = session.open_vault()?;
    let to_variable = |name: &String| Variable { name: name.clone(), changed_at: vault.changed_at(name) };
    Ok(vault.document.entries().iter().map(|entry| to_variable(&entry.name)).collect())
}

/// Keys and pasted text of a terminal that marks what was pasted.
#[cfg(unix)]
struct Events;

#[cfg(unix)]
impl Events {
    /// Without this a pasted line break would count as Enter and cut the value short.
    fn open() -> Result<Self> {
        execute!(io::stdout(), EnableBracketedPaste)?;
        Ok(Self)
    }

    fn next(&mut self) -> io::Result<Event> {
        event::read()
    }

    fn close() -> io::Result<()> {
        execute!(io::stdout(), DisableBracketedPaste)
    }
}

fn handle_events(
    session: &Session,
    mut browser: Browser,
    terminal: &mut DefaultTerminal,
    mut events: Events,
) -> Result<()> {
    loop {
        terminal.draw(|frame| view::draw(frame, &browser))?;
        let request = match events.next()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => browser.press(key),
            Event::Paste(text) => {
                browser.paste(&text);
                None
            }
            _ => None,
        };
        match request {
            Some(Request::Quit) => return Ok(()),
            Some(request) => apply(session, &mut browser, &request),
            None => {}
        }
    }
}

/// A failed change is shown and leaves both the vault and the list as they were.
fn apply(session: &Session, browser: &mut Browser, request: &Request) {
    let result = change(session, request).and_then(|message| Ok((message, load_variables(session)?)));
    match result {
        Ok((message, variables)) => browser.refresh(variables, message),
        Err(error) => browser.message = format!("{error:#}"),
    }
}

fn change(session: &Session, request: &Request) -> Result<String> {
    Ok(match request {
        Request::Quit => String::new(),
        Request::Set { name, value } => {
            edit::store(session, name, value)?;
            format!("Updated {name}")
        }
        Request::Unset { name } => {
            edit::remove(session, name)?;
            format!("Removed {name}")
        }
        Request::Rename { old_name, new_name } => {
            edit::change_name(session, old_name, new_name)?;
            format!("Renamed {old_name} to {new_name}")
        }
    })
}
