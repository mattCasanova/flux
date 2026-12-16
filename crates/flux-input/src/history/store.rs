//! The commands every handle shares, and which of them the
//! shell's file has yet to show.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::Ran;
use super::entry::{Entry, SAME_RUN, same};

#[derive(Debug)]
pub(super) struct Store {
    pub(super) entries: Vec<Entry>,
    /// The place of `entries[0]`: how many commands have been
    /// dropped from the front.
    pub(super) first: usize,
    pub(super) path: Option<PathBuf>,
    pub(super) max_size: usize,
    /// Commands run in Flux that the shell's file has not yet been
    /// seen to hold: when each ran, by command. For a shell that
    /// keeps times.
    pub(super) unmatched: HashMap<String, Vec<u64>>,
    /// The same for a shell that keeps none, where a line can only
    /// be told by its words: how many runs of each command, made
    /// since Flux started, wait to be seen. (Older runs are not
    /// counted: a run the shell never writes would wait for ever,
    /// and be taken for another terminal's.)
    pub(super) waiting: HashMap<String, usize>,
    /// The shell's lines that have times, as taken so far.
    pub(super) taken: HashSet<(String, u64)>,
    /// The shell's lines that have none, in its order, as last seen.
    pub(super) untimed: Vec<String>,
}

pub(super) enum Pushed {
    Added,
    /// The same as the command before it: that line now says when it
    /// was last run.
    Again,
    Empty,
}

impl Store {
    pub(super) fn new(path: Option<PathBuf>, max_size: usize) -> Self {
        Self {
            entries: Vec::new(),
            first: 0,
            path,
            max_size,
            unmatched: HashMap::new(),
            waiting: HashMap::new(),
            taken: HashSet::new(),
            untimed: Vec::new(),
        }
    }

    pub(super) fn push(&mut self, entry: Entry) -> Pushed {
        if entry.command.trim().is_empty() {
            return Pushed::Empty;
        }
        if let Some(last) = self.entries.last_mut()
            && last.command == entry.command
        {
            last.at = entry.at.max(last.at);
            return Pushed::Again;
        }
        self.entries.push(entry);
        self.trim();
        Pushed::Added
    }

    pub(super) fn trim(&mut self) {
        if self.entries.len() > self.max_size {
            let excess = self.entries.len() - self.max_size;
            self.entries.drain(..excess);
            self.first += excess;
        }
    }

    pub(super) fn get(&self, place: usize) -> Option<&Entry> {
        self.entries.get(place.checked_sub(self.first)?)
    }

    /// The shell has written `command` (at `at`, if it says). If that
    /// is a run Flux noted itself, strike it off and say so.
    pub(super) fn was_run_here(&mut self, command: &str, at: Option<u64>) -> bool {
        let command = same(command);
        let Some(at) = at else {
            // No time to go by: any run of it made here that the
            // shell has not yet shown.
            let Some(runs) = self.waiting.get_mut(&command) else {
                return false;
            };
            *runs -= 1;
            if *runs == 0 {
                self.waiting.remove(&command);
            }
            return true;
        };
        let Some(times) = self.unmatched.get_mut(&command) else {
            return false;
        };
        let Some(index) = times.iter().position(|own| own.abs_diff(at) <= SAME_RUN) else {
            return false;
        };
        times.remove(index);
        if times.is_empty() {
            self.unmatched.remove(&command);
        }
        true
    }

    /// Note what the shell's file holds, without adding any of it.
    pub(super) fn remember_shell(&mut self, shell: &[Ran]) {
        self.untimed.clear();
        for (command, at) in shell {
            match at {
                Some(at) => {
                    self.taken.insert((command.clone(), *at));
                }
                None => self.untimed.push(command.clone()),
            }
        }
    }
}
