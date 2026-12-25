//! When each value last changed, in seconds since 1970. The times travel inside the encrypted
//! part as a comment, which versions without this feature leave alone.

use std::collections::{BTreeMap, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::dotenv::{self, Document};

pub const PREFIX: &str = "# coffer-vault changed: ";

#[derive(Default)]
pub struct ChangeTimes(BTreeMap<String, u64>);

impl ChangeTimes {
    /// Returns nothing for a line that is not exactly what `to_line` writes.
    pub fn from_line(line: &str) -> Option<Self> {
        let parse_time = |item: &str| {
            let (name, seconds) = item.split_once('=')?;
            dotenv::is_valid_name(name).then_some((name.to_owned(), seconds.parse().ok()?))
        };
        line.strip_prefix(PREFIX)?.split(' ').map(parse_time).collect::<Option<_>>().map(Self)
    }

    /// Returns an empty text if no time is known.
    pub fn to_line(&self) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        let items: Vec<String> = self.0.iter().map(|(name, seconds)| format!("{name}={seconds}")).collect();
        format!("{PREFIX}{}\n", items.join(" "))
    }

    pub fn of(&self, name: &str) -> Option<u64> {
        self.0.get(name).copied()
    }

    /// Times for a new version: names whose value stayed the same keep theirs.
    pub fn after_change(&self, old: &Document, new: &Document) -> Self {
        let now = seconds_since_1970();
        let old_values: HashMap<&str, &str> =
            old.entries().iter().map(|entry| (entry.name.as_str(), entry.value.as_str())).collect();
        let time_of = |name: &str, value: &str| match old_values.get(name) {
            Some(old_value) if *old_value == value => self.of(name),
            _ => Some(now),
        };
        let entries = new.entries().iter();
        Self(
            entries
                .filter_map(|entry| Some((entry.name.clone(), time_of(&entry.name, &entry.value)?)))
                .collect(),
        )
    }
}

fn seconds_since_1970() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}
