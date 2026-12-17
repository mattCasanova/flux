//! Command history: the commands run before, oldest first, each
//! with when it ran if that is known.
//!
//! It is made of two files. The shell's own history file (read by
//! `flux-shell`, never written by Flux) is the main one: it holds
//! what was run in every terminal, and the shell records what Flux
//! sends it as it records anything typed at it. Flux's own file,
//! `~/.local/share/flux/history`, holds what was run in Flux, for
//! the shells and settings that save late or not at all.
//!
//! A command run in Flux is in both. Where the shell keeps times
//! (zsh with `EXTENDED_HISTORY`, fish), each of Flux's own is
//! matched to the shell's line for the same run (the same command,
//! noted within a couple of seconds) and kept once. Nothing else is
//! taken for a duplicate, except a command run again straight after
//! itself, which is one line.
//!
//! At startup the two are laid together by time. A shell line
//! without a time stays behind the line before it in its file, and
//! is left out if Flux has run that command itself and so knows
//! when. A shell that keeps no times at all (zsh and bash as they
//! come) therefore has its commands before Flux's own, in its
//! order: there is nothing to place them by.
//!
//! What the shell's file gains while Flux runs is added at the end
//! as it is found, so a command another terminal saved late is
//! "newest" until the next start puts it in its place.
//!
//! A command typed with a blank before it is run and not kept, the
//! shells' own way of keeping a line out of history.
//!
//! Every pane has the same history: a [`CommandHistory`] is a handle,
//! and its clones are the same store. A command is known by its
//! place, a number that does not change when older commands are
//! dropped, so a pane walking back is not moved by another pane.
//!
//! A line of Flux's file is `: <when>:0;<command>`, the form zsh
//! uses, with a newline in the command written `\n` and a backslash
//! `\\`. A line without a time is from before Flux kept them.
//!
//! Empty commands are dropped. Past `max_size` the oldest go.

mod entry;
mod merge;
mod store;
mod suggestion;

use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use entry::{Entry, same};
use merge::{entries_of, fresh_from, merged};
use store::{Pushed, Store};

/// How many commands a history keeps unless told otherwise.
pub const DEFAULT_MAX_SIZE: usize = 10_000;

/// A command the shell wrote, and when.
type Ran = (String, Option<u64>);

/// The history every pane shares. Cloning it gives another handle on
/// the same commands.
#[derive(Debug, Clone)]
pub struct CommandHistory {
    store: Arc<Mutex<Store>>,
}

impl CommandHistory {
    fn new(store: Store) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
        }
    }

    fn store(&self) -> MutexGuard<'_, Store> {
        loop {
            let poisoned = match self.store.lock() {
                Ok(store) => return store,
                Err(poisoned) => poisoned,
            };
            // A panic while the store was held leaves the commands as
            // they were; they are still the history. The lock is
            // marked sound again, so this is said once for each such
            // panic, and the next turn of the loop takes it.
            log::error!(
                "the command history's lock was held by a thread that panicked; the commands it left are used as they are"
            );
            drop(poisoned);
            self.store.clear_poison();
        }
    }

    /// In-memory-only history with no persistence. Used in tests and
    /// when `platform::data_dir()` fails.
    #[must_use]
    pub fn in_memory(max_size: usize) -> Self {
        Self::new(Store::new(None, max_size))
    }

    /// The history at startup: Flux's own file at `path` and the
    /// shell's commands (`shell`, oldest first, each with when it
    /// ran if the shell says), as one list.
    #[must_use]
    pub fn load(path: PathBuf, max_size: usize, shell: Vec<Ran>) -> Self {
        let mut own = Vec::new();
        match std::fs::File::open(&path) {
            Ok(file) => {
                for line in BufReader::new(file).split(b'\n') {
                    match line {
                        Ok(line) => {
                            let entry = Entry::read(&String::from_utf8_lossy(&line));
                            if !entry.command.trim().is_empty() {
                                own.push(entry);
                            }
                        }
                        Err(e) => {
                            log::warn!("Failed to read history {}: {}", path.display(), e);
                            break;
                        }
                    }
                }
            }
            // Nothing has been run in Flux yet.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => log::warn!("Failed to load history from {}: {}", path.display(), e),
        }
        let shell = entries_of(shell);
        let mut store = Store::new(Some(path), max_size);
        store.remember_shell(&shell);
        let shell = shell
            .into_iter()
            .map(|(command, at)| Entry { command, at })
            .collect();
        let (entries, unmatched) = merged(own, shell);
        // Cut to size once, at the end: one at a time is slow for a
        // long history.
        store.max_size = usize::MAX;
        for entry in entries {
            store.push(entry);
        }
        store.max_size = max_size;
        store.trim();
        for entry in unmatched {
            if let Some(at) = entry.at {
                store
                    .unmatched
                    .entry(same(&entry.command))
                    .or_default()
                    .push(at);
            }
        }
        Self::new(store)
    }

    /// Take in what the shell's history file holds now (all of it,
    /// oldest first): the commands in it that are new since it was
    /// last given, which are those run in other terminals. They go
    /// at the end. Returns how many were added.
    #[must_use]
    pub fn take_in(&self, shell: Vec<Ran>) -> usize {
        let shell = entries_of(shell);
        let mut store = self.store();
        let untimed: Vec<String> = shell
            .iter()
            .filter(|(_, at)| at.is_none())
            .map(|(command, _)| command.clone())
            .collect();
        let fresh = fresh_from(&store.untimed, &untimed);
        let mut nth_untimed = 0;
        let mut added = 0;
        for (command, at) in shell {
            let new = if let Some(at) = at {
                store.taken.insert((command.clone(), at))
            } else {
                nth_untimed += 1;
                nth_untimed > fresh
            };
            if new
                && !store.was_run_here(&command, at)
                && matches!(store.push(Entry { command, at }), Pushed::Added)
            {
                added += 1;
            }
        }
        store.untimed = untimed;
        added
    }

    /// Append a command to history, as run now. Empty commands are
    /// dropped, and a command the same as the last is that line run
    /// again. Writes through to the file immediately (append mode —
    /// no full rewrite).
    pub fn append(&self, command: String) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|since| since.as_secs());
        self.append_at(command, now);
    }

    /// [`Self::append`], as of `at`.
    pub fn append_at(&self, command: String, at: Option<u64>) {
        // A blank first: run, and kept out of history.
        if command.starts_with([' ', '\t']) {
            return;
        }
        let entry = Entry { command, at };
        let mut store = self.store();
        if matches!(store.push(entry.clone()), Pushed::Empty) {
            return;
        }
        // The shell will write this run too; it is then known for
        // the same one.
        let command = same(&entry.command);
        if let Some(at) = at {
            store.unmatched.entry(command.clone()).or_default().push(at);
        }
        *store.waiting.entry(command).or_default() += 1;
        // Written even when it is the last command again: the file
        // then says when it was last run.
        if let Some(path) = &store.path
            && let Err(e) = Self::write_append(path, &entry)
        {
            log::warn!("Failed to append to history {}: {}", path.display(), e);
        }
    }

    fn write_append(path: &Path, entry: &Entry) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        // One write: two windows adding at once must not run their
        // lines together.
        file.write_all(format!("{}\n", entry.written()).as_bytes())
    }

    /// The command at `place`. `None` past either end: before
    /// [`Self::first`] the command has been dropped for age.
    #[must_use]
    pub fn get(&self, place: usize) -> Option<String> {
        self.store().get(place).map(|entry| entry.command.clone())
    }

    /// When the command at `place` ran, in seconds since 1970, if
    /// Flux knows.
    #[must_use]
    pub fn at(&self, place: usize) -> Option<u64> {
        self.store().get(place).and_then(|entry| entry.at)
    }

    /// The commands that hold every one of `words` (lower case),
    /// somewhere, in any case: their places, oldest first. A command
    /// run many times is counted once, where it was run last.
    #[must_use]
    pub fn holding(&self, words: &[String]) -> Vec<usize> {
        let store = self.store();
        let mut seen = HashSet::new();
        let mut places: Vec<usize> = store
            .entries
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, entry)| {
                let lower = entry.command.to_lowercase();
                words.iter().all(|word| lower.contains(word.as_str()))
                    && seen.insert(entry.command.as_str())
            })
            .map(|(index, _)| store.first + index)
            .collect();
        drop(store);
        places.reverse();
        places
    }

    /// The place of the oldest command kept.
    #[must_use]
    pub fn first(&self) -> usize {
        self.store().first
    }

    /// The place after the newest command: where the next will go.
    #[must_use]
    pub fn end(&self) -> usize {
        let store = self.store();
        store.first + store.entries.len()
    }

    /// How many commands are kept.
    #[must_use]
    pub fn len(&self) -> usize {
        self.store().entries.len()
    }

    /// Whether no commands are kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.store().entries.is_empty()
    }
}

impl Default for CommandHistory {
    fn default() -> Self {
        Self::in_memory(DEFAULT_MAX_SIZE)
    }
}

/// How long ago `then` was, as a person says it: "just now",
/// "5 minutes ago", "3 months ago". Both in seconds since 1970.
#[must_use]
pub fn ago(then: u64, now: u64) -> String {
    let secs = now.saturating_sub(then);
    let (count, unit) = match secs {
        0..=59 => return "just now".into(),
        60..=3_599 => (secs / 60, "minute"),
        3_600..=86_399 => (secs / 3_600, "hour"),
        86_400..=604_799 => (secs / 86_400, "day"),
        604_800..=2_591_999 => (secs / 604_800, "week"),
        2_592_000..=31_535_999 => (secs / 2_592_000, "month"),
        _ => (secs / 31_536_000, "year"),
    };
    let s = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{s} ago")
}

#[cfg(test)]
mod tests;
