use std::fmt::{self, Debug, Formatter};

use crate::constants::{MOST_COMMAND_BYTES, SAME_RUN};

// One command run before, and when that was if it is known, in seconds since
// 1970. It is text, as what is typed again is.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Entry {
    command: String,
    at: Option<u64>,
}

// It is what a person ran: nothing of it is printed.
impl Debug for Entry {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

impl Entry {
    // None for what no history keeps: a command of nothing, one that starts
    // with a blank, which is a shell's own way of keeping a line out of its
    // history, and one that would not come back as it was run, being no text
    // or far too long.
    #[must_use]
    pub fn of(command: Vec<u8>, at: Option<u64>) -> Option<Self> {
        if command.len() > MOST_COMMAND_BYTES || command.contains(&0) {
            return None;
        }
        let command = String::from_utf8(command).ok()?;
        let is_kept = !command.starts_with([' ', '\t']) && !command.trim().is_empty();
        is_kept.then_some(Self { command, at })
    }

    #[must_use]
    pub fn command(&self) -> &str {
        &self.command
    }

    #[must_use]
    pub const fn at(&self) -> Option<u64> {
        self.at
    }

    // The same command run again straight after is one, which says when it
    // was last run.
    pub(crate) fn takes_in(&mut self, next: &Self) -> bool {
        let is_the_same = self.command == next.command;
        if is_the_same {
            self.at = self.at.max(next.at);
        }
        is_the_same
    }

    // Whether the two may be notes of one run, by two who noted it.
    pub(crate) fn may_be_the_run_of(&self, other: &Self) -> bool {
        let is_near = match (self.at, other.at) {
            (Some(at), Some(others)) => at.abs_diff(others) <= SAME_RUN,
            (None, _) | (_, None) => true,
        };
        is_near && self.words() == other.words()
    }

    // What two notes of one run have in common: a shell may make each run of
    // blanks one, and leave out the last.
    pub(crate) fn words(&self) -> String {
        let words: Vec<&str> = self.command.split_whitespace().collect();
        words.join(" ")
    }
}

pub(crate) fn each_once(entries: impl IntoIterator<Item = Entry>) -> Vec<Entry> {
    let mut kept: Vec<Entry> = Vec::new();
    for entry in entries {
        if !kept.last_mut().is_some_and(|last| last.takes_in(&entry)) {
            kept.push(entry);
        }
    }
    kept
}
