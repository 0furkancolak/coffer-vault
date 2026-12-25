//! Drawing. Nothing here receives a value; while one is typed, not even its length is shown.

use std::time::{SystemTime, UNIX_EPOCH};

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph};

use super::state::{Browser, Mode, Variable};

const NAME_WIDTH: usize = 40;
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

pub fn draw(frame: &mut Frame, browser: &Browser) {
    let layout = Layout::vertical([Constraint::Min(3), Constraint::Length(1), Constraint::Length(1)]);
    let [list_area, status_area, help_area] = layout.areas(frame.area());

    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
    let items = browser.visible().into_iter().map(|variable| ListItem::new(describe(variable, now)));
    let list = List::new(items)
        .block(Block::bordered().title(format!(" {} ", browser.title)))
        .highlight_symbol("> ")
        .highlight_style(Style::new().add_modifier(Modifier::REVERSED));
    let mut selection = ListState::default().with_selected(Some(browser.selected));
    frame.render_stateful_widget(list, list_area, &mut selection);
    frame.render_widget(Paragraph::new(status(browser)), status_area);
    frame.render_widget(Paragraph::new(help(&browser.mode)), help_area);
}

fn describe(variable: &Variable, now: u64) -> Line<'static> {
    let age = variable.changed_at.map_or("unknown".to_owned(), |time| age_text(now.saturating_sub(time)));
    Line::from(format!("{:<NAME_WIDTH$} {age}", variable.name))
}

pub fn age_text(seconds: u64) -> String {
    match seconds {
        0..MINUTE => "changed just now".into(),
        MINUTE..HOUR => format!("changed {} min ago", seconds / MINUTE),
        HOUR..DAY => format!("changed {} h ago", seconds / HOUR),
        _ => format!("changed {} days ago", seconds / DAY),
    }
}

fn status(browser: &Browser) -> String {
    match &browser.mode {
        Mode::ConfirmUnset { name } => format!("Remove {name}? y removes it, any other key cancels"),
        Mode::NameForNew { typed } => format!("Name of the new variable: {typed}"),
        Mode::NameForRename { old_name, typed } => format!("New name for {old_name}: {typed}"),
        Mode::Value { name, .. } => format!("Value for {name}: (typing is hidden)"),
        Mode::Filter => format!("filter: {}", browser.filter),
        Mode::List if !browser.message.is_empty() => browser.message.clone(),
        Mode::List if !browser.filter.is_empty() => format!("filter: {}", browser.filter),
        Mode::List => format!("{} variables", browser.visible().len()),
    }
}

fn help(mode: &Mode) -> &'static str {
    match mode {
        Mode::List => "up/down move  / filter  s set  n new  r rename  d remove  q quit",
        Mode::ConfirmUnset { .. } => "",
        _ => "Enter accepts  Esc cancels",
    }
}
