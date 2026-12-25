use std::fmt::{self, Debug, Formatter};

use crate::constants::MOST_COMMANDS;
use crate::entry::{Entry, each_once};

// The commands run before, oldest first, for every pane: whoever walks
// through them is lent it. A command is known by its place, a number that is
// its own for good: older ones may be put before it, newer ones after it, and
// the oldest let go, and nobody who stands on it is moved.
//
// So the places begin at as many as it may hold, for the files, which are
// read once there may be commands here already.
#[derive(Clone)]
pub struct History {
    entries: Vec<Entry>,
    // The place of the first.
    first: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}

// Not how many there are, either.
impl Debug for History {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

impl History {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
            first: MOST_COMMANDS,
        }
    }

    // As many of the newest as there is room for. What ran while these were
    // read may be the last of them too, and is there once.
    pub fn put_before(&mut self, older: Vec<Entry>) {
        let mut older = each_once(older);
        let doubles = older.split_off(older.len() - in_both(&older, &self.entries));
        for (known, double) in self.entries.iter_mut().zip(&doubles) {
            known.takes_in(double);
        }
        let room = MOST_COMMANDS
            .saturating_sub(self.entries.len())
            .min(self.first);
        older.drain(..older.len().saturating_sub(room));
        self.first -= older.len();
        self.entries.splice(..0, older);
    }

    pub fn put_after(&mut self, newer: Vec<Entry>) {
        let mut newer = each_once(newer).into_iter().peekable();
        if let Some(last) = self.entries.last_mut() {
            let _is_the_last_again = newer.next_if(|next| last.takes_in(next));
        }
        self.entries.extend(newer);
        let past = self.entries.len().saturating_sub(MOST_COMMANDS);
        self.entries.drain(..past);
        self.first += past;
    }

    // Where the next command will be, and so where a walk back starts.
    #[must_use]
    pub const fn end(&self) -> usize {
        self.first + self.entries.len()
    }

    // Of the oldest there is: with `end`, whether there are others than there
    // were.
    #[must_use]
    pub const fn first(&self) -> usize {
        self.first
    }

    // Each that whoever asks can take, with its place, oldest first.
    pub fn all<F>(&self, takes: F) -> Vec<(usize, Entry)>
    where
        F: Fn(&str) -> bool,
    {
        let numbered = (self.first..).zip(&self.entries);
        numbered
            .filter(|(_, entry)| takes(entry.command()))
            .map(|(place, entry)| (place, entry.clone()))
            .collect()
    }

    // The newest before a place that whoever asks can take, with its own.
    pub fn before<F>(&self, place: usize, takes: F) -> Option<(usize, &str)>
    where
        F: Fn(&str) -> bool,
    {
        let older = self.entries.get(..self.nth(place))?;
        let nth = older.iter().rposition(|entry| takes(entry.command()))?;
        self.at(nth)
    }

    // The oldest after a place. One let go meanwhile is before them all.
    pub fn after<F>(&self, place: usize, takes: F) -> Option<(usize, &str)>
    where
        F: Fn(&str) -> bool,
    {
        let past = self.nth(place.saturating_add(1));
        let newer = self.entries.get(past..)?;
        let nth = newer.iter().position(|entry| takes(entry.command()))?;
        self.at(past + nth)
    }

    // The rest of the newest that begins with all of what is typed, of those
    // whose rest whoever asks takes. Capitals count, as they do to a shell.
    pub fn rest_of<F>(&self, typed: &str, takes: F) -> Option<&str>
    where
        F: Fn(&str) -> bool,
    {
        let newest_first = self.entries.iter().rev();
        newest_first
            .filter_map(|entry| entry.command().strip_prefix(typed))
            .find(|rest| !rest.is_empty() && takes(rest))
    }

    fn nth(&self, place: usize) -> usize {
        place.saturating_sub(self.first).min(self.entries.len())
    }

    fn at(&self, nth: usize) -> Option<(usize, &str)> {
        let entry = self.entries.get(nth)?;
        Some((self.first + nth, entry.command()))
    }
}

// How many at the end of the one are those the other begins with: as many as
// can be, each noted at about the same time, or one that is the same command.
fn in_both(older: &[Entry], newer: &[Entry]) -> usize {
    let are_runs_of_both = |count: &usize| {
        let end = older.iter().skip(older.len() - count);
        end.zip(newer)
            .all(|(one, other)| one.may_be_the_run_of(other))
    };
    let is_the_same = || {
        let seam = older.last().zip(newer.first());
        seam.is_some_and(|(last, first)| last.command() == first.command())
    };
    (1..=older.len().min(newer.len()))
        .rev()
        .find(are_runs_of_both)
        .unwrap_or_else(|| usize::from(is_the_same()))
}
