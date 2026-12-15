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
//! A command run in Flux is in both. Each of Flux's own is matched
//! to the shell's line for the same run (the same command, noted
//! within a couple of seconds, or with no time at all) and kept
//! once. Nothing else is taken for a duplicate, except a command
//! run again straight after itself, which is one line.
//!
//! At startup the two are laid together by time; a shell line
//! without a time stays behind the line before it in its file. What
//! the shell's file gains while Flux runs is added at the end as it
//! is found, so a command another terminal saved late is "newest"
//! until the next start puts it in its place.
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

use std::collections::{HashMap, HashSet};
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub const DEFAULT_MAX_SIZE: usize = 10_000;

/// How far apart, in seconds, Flux's note of a command and the
/// shell's may be and still be the one run: Flux notes when Enter
/// was pressed, the shell when it began.
const SAME_RUN: u64 = 2;

/// How many commands from the end of the shell's file, as it was,
/// are looked for in the file as it is now, to find what is new in a
/// file that keeps no times.
const TAIL: usize = 8;

/// A command the shell wrote, and when.
type Ran = (String, Option<u64>);

/// One command, and when it ran if that is known (seconds since
/// 1970).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    command: String,
    at: Option<u64>,
}

impl Entry {
    /// A line of Flux's history file.
    fn read(line: &str) -> Self {
        let timed = line.strip_prefix(": ").and_then(|rest| {
            let (at, rest) = rest.split_once(':')?;
            let (_took, command) = rest.split_once(';')?;
            Some((at.parse::<u64>().ok()?, command))
        });
        match timed {
            Some((at, command)) => Self {
                command: unescaped(command),
                at: Some(at),
            },
            // From before times were kept, when only newlines were
            // marked.
            None => Self {
                command: line.replace("\\n", "\n"),
                at: None,
            },
        }
    }

    fn written(&self) -> String {
        match self.at {
            Some(at) => {
                let command = self.command.replace('\\', "\\\\").replace('\n', "\\n");
                format!(": {at}:0;{command}")
            }
            None => self.command.replace('\n', "\\n"),
        }
    }
}

/// A command as it was before [`Entry::written`] marked its newlines
/// and backslashes.
fn unescaped(written: &str) -> String {
    let mut out = String::with_capacity(written.len());
    let mut chars = written.chars();
    while let Some(c) = chars.next() {
        match (c, chars.clone().next()) {
            ('\\', Some('n')) => {
                chars.next();
                out.push('\n');
            }
            ('\\', Some('\\')) => {
                chars.next();
                out.push('\\');
            }
            _ => out.push(c),
        }
    }
    out
}

/// What two notes of one run have in common: the command, less the
/// blanks at its ends, which a shell may tidy away.
fn same(command: &str) -> &str {
    command.trim()
}

/// The history every pane shares. Cloning it gives another handle on
/// the same commands.
#[derive(Clone)]
pub struct CommandHistory {
    store: Arc<Mutex<Store>>,
}

struct Store {
    entries: Vec<Entry>,
    /// The place of `entries[0]`: how many commands have been
    /// dropped from the front.
    first: usize,
    path: Option<PathBuf>,
    max_size: usize,
    /// Commands run in Flux that the shell's file has not yet been
    /// seen to hold: when each ran, by command.
    unmatched: HashMap<String, Vec<u64>>,
    /// The shell's lines that have times, as taken so far.
    taken: HashSet<(String, u64)>,
    /// The shell's lines that have none, in its order, as last seen.
    untimed: Vec<String>,
}

enum Pushed {
    Added,
    /// The same as the command before it: that line now says when it
    /// was last run.
    Again,
    Empty,
}

impl Store {
    fn new(path: Option<PathBuf>, max_size: usize) -> Self {
        Self {
            entries: Vec::new(),
            first: 0,
            path,
            max_size,
            unmatched: HashMap::new(),
            taken: HashSet::new(),
            untimed: Vec::new(),
        }
    }

    fn push(&mut self, entry: Entry) -> Pushed {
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
        if self.entries.len() > self.max_size {
            let excess = self.entries.len() - self.max_size;
            self.entries.drain(..excess);
            self.first += excess;
        }
        Pushed::Added
    }

    fn get(&self, place: usize) -> Option<&Entry> {
        self.entries.get(place.checked_sub(self.first)?)
    }

    /// The shell has written `command` (at `at`, if it says). If that
    /// is a run Flux noted itself, strike it off and say so.
    fn was_run_here(&mut self, command: &str, at: Option<u64>) -> bool {
        let Some(times) = self.unmatched.get_mut(same(command)) else {
            return false;
        };
        let found = match at {
            Some(at) => times.iter().position(|own| own.abs_diff(at) <= SAME_RUN),
            // No time to go by: the oldest run of it still waiting.
            None => (!times.is_empty()).then_some(0),
        };
        match found {
            Some(index) => {
                times.remove(index);
                if times.is_empty() {
                    self.unmatched.remove(same(command));
                }
                true
            }
            None => false,
        }
    }

    /// Note what the shell's file holds, without adding any of it.
    fn remember_shell(&mut self, shell: &[Ran]) {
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

/// Where in `now` the commands begin that were not in `was`: after
/// the last place the end of `was` is found. A shell that keeps no
/// times also cuts its file from the front, so length says nothing.
/// The longest end of `was` (up to [`TAIL`] commands) that is still
/// in `now` is the one gone by. When not even its last command is
/// there the file was rewritten beyond telling, and nothing in it is
/// called new.
fn fresh_from(was: &[String], now: &[String]) -> usize {
    if was.is_empty() {
        return 0;
    }
    (1..=TAIL.min(was.len()))
        .rev()
        .find_map(|length| {
            let tail = &was[was.len() - length..];
            (0..=now.len().checked_sub(length)?)
                .rev()
                .find(|start| now[*start..].starts_with(tail))
                .map(|start| start + length)
        })
        .unwrap_or(now.len())
}

/// Flux's own commands and the shell's as one list, oldest first,
/// and the times of Flux's own that the shell's file does not hold.
fn merged(own: Vec<Entry>, mut shell: Vec<Entry>) -> (Vec<Entry>, Vec<Entry>) {
    // The shell's lines by command, to match Flux's own against:
    // each of the shell's is matched once.
    let mut timed: HashMap<&str, Vec<(u64, usize)>> = HashMap::new();
    let mut untimed: HashMap<&str, Vec<usize>> = HashMap::new();
    let known: HashSet<&str> = shell.iter().map(|e| same(&e.command)).collect();
    for (index, entry) in shell.iter().enumerate() {
        match entry.at {
            Some(at) => timed
                .entry(same(&entry.command))
                .or_default()
                .push((at, index)),
            None => untimed.entry(same(&entry.command)).or_default().push(index),
        }
    }
    // Newest first, so that among the shell's lines without times
    // the matches run backwards through its file as Flux's own run
    // backwards through time.
    let mut given: Vec<(usize, u64)> = Vec::new();
    let mut before = usize::MAX;
    let mut left: Vec<Entry> = Vec::new();
    let mut old: Vec<Entry> = Vec::new();
    for entry in own.iter().rev() {
        let Some(at) = entry.at else {
            // An old line of Flux's: kept only if the shell has no
            // such command.
            if !known.contains(same(&entry.command)) {
                old.push(entry.clone());
            }
            continue;
        };
        let by_time = timed.get_mut(same(&entry.command)).and_then(|lines| {
            let found = lines
                .iter()
                .rposition(|(shell_at, _)| shell_at.abs_diff(at) <= SAME_RUN)?;
            Some(lines.remove(found))
        });
        if by_time.is_some() {
            continue;
        }
        let by_place = untimed.get_mut(same(&entry.command)).and_then(|lines| {
            while lines.last().is_some_and(|index| *index >= before) {
                lines.pop();
            }
            lines.pop()
        });
        match by_place {
            Some(index) => {
                // The shell's line is this run: it has a time now.
                before = index;
                given.push((index, at));
            }
            None => left.push(entry.clone()),
        }
    }
    drop((timed, untimed, known));
    for (index, at) in given {
        shell[index].at = Some(at);
    }
    old.reverse();
    left.reverse();

    // By time; a line without one goes with the line before it.
    let mut keyed: Vec<(u64, u8, Entry)> = Vec::with_capacity(old.len() + shell.len() + left.len());
    keyed.extend(old.into_iter().map(|entry| (0, 0, entry)));
    let mut last = 0;
    for entry in shell {
        last = entry.at.unwrap_or(last);
        keyed.push((last, 1, entry));
    }
    keyed.extend(
        left.iter()
            .cloned()
            .map(|entry| (entry.at.unwrap_or(0), 2, entry)),
    );
    keyed.sort_by_key(|(key, source, _)| (*key, *source));
    (keyed.into_iter().map(|(.., entry)| entry).collect(), left)
}

fn entries_of(shell: Vec<Ran>) -> Vec<Ran> {
    shell
        .into_iter()
        .filter(|(command, _)| !command.trim().is_empty())
        .collect()
}

impl CommandHistory {
    fn new(store: Store) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
        }
    }

    fn store(&self) -> MutexGuard<'_, Store> {
        // A panic while the store was held leaves the commands as
        // they were; they are still the history.
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// In-memory-only history with no persistence. Used in tests and
    /// when `platform::data_dir()` fails.
    pub fn in_memory(max_size: usize) -> Self {
        Self::new(Store::new(None, max_size))
    }

    /// The history at startup: Flux's own file at `path` and the
    /// shell's commands (`shell`, oldest first, each with when it
    /// ran if the shell says), as one list.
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
        for entry in entries {
            store.push(entry);
        }
        for entry in unmatched {
            if let Some(at) = entry.at {
                store
                    .unmatched
                    .entry(same(&entry.command).to_string())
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
            let new = match at {
                Some(at) => store.taken.insert((command.clone(), at)),
                None => {
                    nth_untimed += 1;
                    nth_untimed > fresh
                }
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
        let entry = Entry { command, at };
        let mut store = self.store();
        if matches!(store.push(entry.clone()), Pushed::Empty) {
            return;
        }
        // The shell will write this run too; it is then known for
        // the same one.
        if let Some(at) = at {
            store
                .unmatched
                .entry(same(&entry.command).to_string())
                .or_default()
                .push(at);
        }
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
    pub fn get(&self, place: usize) -> Option<String> {
        self.store().get(place).map(|entry| entry.command.clone())
    }

    /// When the command at `place` ran, in seconds since 1970, if
    /// Flux knows.
    pub fn at(&self, place: usize) -> Option<u64> {
        self.store().get(place).and_then(|entry| entry.at)
    }

    /// The commands that hold every one of `words` (lower case),
    /// somewhere, in any case: their places, oldest first. A command
    /// run many times is counted once, where it was run last.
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
        places.reverse();
        places
    }

    /// The place of the oldest command kept.
    pub fn first(&self) -> usize {
        self.store().first
    }

    /// The place after the newest command: where the next will go.
    pub fn end(&self) -> usize {
        let store = self.store();
        store.first + store.entries.len()
    }

    /// How many commands are kept.
    pub fn len(&self) -> usize {
        self.store().entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.store().entries.is_empty()
    }
}

impl Default for CommandHistory {
    fn default() -> Self {
        Self::in_memory(DEFAULT_MAX_SIZE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commands(history: &CommandHistory) -> Vec<(String, Option<u64>)> {
        (history.first()..history.end())
            .map(|i| (history.get(i).unwrap(), history.at(i)))
            .collect()
    }

    fn ran(command: &str, at: Option<u64>) -> (String, Option<u64>) {
        (command.to_string(), at)
    }

    #[test]
    fn in_memory_append_and_get() {
        let h = CommandHistory::in_memory(100);
        h.append("ls".into());
        h.append("cd /tmp".into());
        assert_eq!(h.len(), 2);
        assert_eq!(h.get(0).as_deref(), Some("ls"));
        assert_eq!(h.get(1).as_deref(), Some("cd /tmp"));
    }

    #[test]
    fn suppresses_duplicate_consecutive() {
        let h = CommandHistory::in_memory(100);
        h.append_at("ls".into(), Some(10));
        h.append_at("ls".into(), Some(90));
        assert_eq!(commands(&h), vec![ran("ls", Some(90))], "when it last ran");
    }

    #[test]
    fn allows_non_consecutive_duplicates() {
        let h = CommandHistory::in_memory(100);
        h.append("ls".into());
        h.append("cd /tmp".into());
        h.append("ls".into());
        assert_eq!(h.len(), 3);
    }

    #[test]
    fn suppresses_empty() {
        let h = CommandHistory::in_memory(100);
        h.append("".into());
        h.append("   ".into());
        assert_eq!(h.len(), 0);
        assert!(h.is_empty());
    }

    #[test]
    fn rolling_cap() {
        let h = CommandHistory::in_memory(3);
        for command in ["a", "b", "c", "d"] {
            h.append(command.into());
        }
        assert_eq!(h.len(), 3);
        // A place is a command's for good: `a` had 0 and is gone,
        // `b` is still at 1.
        assert_eq!((h.first(), h.end()), (1, 4));
        assert_eq!(h.get(0), None);
        assert_eq!(h.get(1).as_deref(), Some("b"));
        assert_eq!(h.get(3).as_deref(), Some("d"));
        assert_eq!(h.holding(&[]), vec![1, 2, 3]);
    }

    /// Every pane is given a clone, and a command run in one is there
    /// in the others.
    #[test]
    fn clones_are_the_same_history() {
        let one = CommandHistory::in_memory(100);
        let other = one.clone();
        one.append("cargo test".into());
        assert_eq!(other.get(0).as_deref(), Some("cargo test"));
        other.append("git push".into());
        assert_eq!(one.len(), 2);
    }

    #[test]
    fn persists_and_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        {
            let h = CommandHistory::load(path.clone(), 100, vec![]);
            h.append("one".into());
            h.append("two".into());
        }
        let h2 = CommandHistory::load(path, 100, vec![]);
        assert_eq!(h2.len(), 2);
        assert_eq!(h2.get(0).as_deref(), Some("one"));
        assert_eq!(h2.get(1).as_deref(), Some("two"));
    }

    /// Newlines and backslashes in a command come back as they were:
    /// `echo "a\nb"` holds a backslash and an `n`, not a newline.
    #[test]
    fn a_command_comes_back_as_it_was_typed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        let typed = [
            "for f in *; do\n  echo $f\ndone",
            r#"echo "a\nb""#,
            r"printf '%s\\n' x \",
            "a\\\nb",
        ];
        {
            let h = CommandHistory::load(path.clone(), 100, vec![]);
            for (i, command) in typed.iter().enumerate() {
                h.append_at(command.to_string(), Some(i as u64));
            }
        }
        let file = std::fs::read_to_string(&path).unwrap();
        assert_eq!(file.lines().count(), typed.len(), "a line each: {file:?}");
        let h2 = CommandHistory::load(path, 100, vec![]);
        for (i, command) in typed.iter().enumerate() {
            assert_eq!(h2.get(i).as_deref(), Some(*command));
        }
    }

    /// The shell's history is the history, every time Flux starts,
    /// not only the first.
    #[test]
    fn the_shells_history_is_there_at_every_start() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        let shell = || vec![ran("ls", Some(100)), ran("cd /tmp", Some(200))];
        let h = CommandHistory::load(path.clone(), 100, shell());
        assert_eq!(commands(&h), shell());
        h.append_at("git status".into(), Some(300));

        let h2 = CommandHistory::load(path, 100, shell());
        assert_eq!(
            commands(&h2),
            vec![
                ran("ls", Some(100)),
                ran("cd /tmp", Some(200)),
                ran("git status", Some(300)),
            ]
        );
    }

    /// A command run in Flux is in both files. It is in the history
    /// once, and the two files' commands are in the order they ran.
    #[test]
    fn the_two_files_are_laid_together_by_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        std::fs::write(
            &path,
            "old flux line\nls\n: 150:0;run in flux\n: 301:0;cargo test\n: 400:0;only flux has this\n",
        )
        .unwrap();
        let shell = vec![
            ran("ls", Some(100)),
            ran("run in flux", Some(150)),
            ran("run in iterm", Some(200)),
            // The shell noted this a second before Flux did.
            ran("cargo test", Some(300)),
            ran("cargo test", Some(350)),
            ran("run in iterm", Some(390)),
        ];
        let h = CommandHistory::load(path, 100, shell);
        assert_eq!(
            commands(&h),
            vec![
                // Not in the shell's file, and from before times.
                ran("old flux line", None),
                ran("ls", Some(100)),
                ran("run in flux", Some(150)),
                ran("run in iterm", Some(200)),
                ran("cargo test", Some(350)),
                ran("run in iterm", Some(390)),
                ran("only flux has this", Some(400)),
            ]
        );
    }

    /// A shell that keeps no times (zsh without EXTENDED_HISTORY,
    /// bash as it comes): its commands in its order. One that Flux
    /// ran is given Flux's time, and what Flux alone has is placed
    /// by that.
    #[test]
    fn a_shell_history_without_times_keeps_its_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        std::fs::write(
            &path,
            ": 100:0;only in flux\n: 300:0;git push\n: 350:0;flux again\n",
        )
        .unwrap();
        let shell = vec![ran("ls", None), ran("git push", None), ran("pwd", None)];
        let h = CommandHistory::load(path, 100, shell.clone());
        assert_eq!(
            commands(&h),
            vec![
                ran("ls", None),
                ran("only in flux", Some(100)),
                ran("git push", Some(300)),
                ran("pwd", None),
                ran("flux again", Some(350)),
            ]
        );

        // Later the shell's file is longer by two: one run here, one
        // run in another terminal.
        h.append_at("make".into(), Some(400));
        let mut longer = shell;
        longer.extend([ran("make", None), ran("top", None)]);
        assert_eq!(h.take_in(longer.clone()), 1);
        assert_eq!(h.get(h.len() - 1).as_deref(), Some("top"));
        assert_eq!(h.take_in(longer), 0);
    }

    /// What other terminals have run since is taken in when asked,
    /// and what Flux ran itself is not taken twice.
    #[test]
    fn commands_run_in_other_terminals_are_taken_in() {
        let dir = tempfile::tempdir().unwrap();
        let h = CommandHistory::load(
            dir.path().join("history"),
            100,
            vec![ran("ls", Some(100)), ran("pwd", Some(200))],
        );
        h.append_at("cargo build".into(), Some(301));
        let now = vec![
            ran("ls", Some(100)),
            ran("pwd", Some(200)),
            ran("echo same second", Some(200)),
            ran("cargo build", Some(300)),
            ran("vim notes", Some(310)),
        ];
        assert_eq!(h.take_in(now.clone()), 2);
        assert_eq!(
            commands(&h),
            vec![
                ran("ls", Some(100)),
                ran("pwd", Some(200)),
                ran("cargo build", Some(301)),
                ran("echo same second", Some(200)),
                ran("vim notes", Some(310)),
            ]
        );
        assert_eq!(h.take_in(now), 0, "nothing new the second time");
    }

    #[test]
    fn searching_finds_each_command_once_where_it_last_ran() {
        let h = CommandHistory::in_memory(100);
        for command in ["git pull", "Cargo Build", "git push", "git pull", "ls"] {
            h.append(command.into());
        }
        assert_eq!(h.holding(&["git".into()]), vec![2, 3]);
        assert_eq!(h.holding(&["p".into(), "git".into()]), vec![2, 3]);
        assert_eq!(h.holding(&["cargo".into()]), vec![1]);
        assert_eq!(h.holding(&[]), vec![1, 2, 3, 4]);
        assert_eq!(h.holding(&["nope".into()]), Vec::<usize>::new());
    }

    #[test]
    fn the_cap_drops_the_oldest_at_load() {
        let shell = (0..10).map(|i| ran(&format!("c{i}"), Some(i))).collect();
        let dir = tempfile::tempdir().unwrap();
        let h = CommandHistory::load(dir.path().join("history"), 4, shell);
        assert_eq!(h.len(), 4);
        assert_eq!(h.get(h.first()).as_deref(), Some("c6"));
    }

    /// A terminal that saves its history when it closes writes
    /// commands older than ones already read. They are taken all
    /// the same, whatever times the file already holds.
    #[test]
    fn a_command_saved_late_is_not_lost() {
        let dir = tempfile::tempdir().unwrap();
        let h = CommandHistory::load(
            dir.path().join("history"),
            100,
            vec![
                ran("a", Some(100)),
                ran("b", Some(200)),
                ran("z", Some(9_999_999_999)),
            ],
        );
        let now = vec![
            ran("a", Some(100)),
            ran("terraform apply", Some(150)),
            ran("b", Some(200)),
            ran("z", Some(9_999_999_999)),
        ];
        assert_eq!(h.take_in(now.clone()), 1);
        assert_eq!(h.get(h.end() - 1).as_deref(), Some("terraform apply"));
        assert_eq!(h.take_in(now), 0);
    }

    /// However many commands Flux has run, the shell writing them
    /// down later adds none of them a second time.
    #[test]
    fn many_commands_saved_by_the_shell_later_are_not_doubled() {
        let dir = tempfile::tempdir().unwrap();
        let mut shell = vec![ran("x", Some(100))];
        let h = CommandHistory::load(dir.path().join("history"), 10_000, shell.clone());
        for i in 0..250 {
            h.append_at(format!("command {i}"), Some(1_000 + i * 10));
            shell.push(ran(&format!("command {i}"), Some(1_001 + i * 10)));
        }
        shell.push(ran("from iterm", Some(5_000)));
        assert_eq!(h.take_in(shell.clone()), 1);
        assert_eq!(h.len(), 252);
        assert_eq!(h.get(h.end() - 1).as_deref(), Some("from iterm"));
        assert_eq!(h.take_in(shell.clone()), 0);

        // And at the next start they are still each there once.
        let again = CommandHistory::load(dir.path().join("history"), 10_000, shell);
        assert_eq!(again.len(), 252);
    }

    /// bash, and zsh when it trims, cut the file from the front: it
    /// can gain commands and be no longer. What follows the end of
    /// the file as it was is what is new.
    #[test]
    fn a_shell_history_without_times_that_was_cut_still_gives_what_is_new() {
        let names = |names: &[&str]| names.iter().map(|n| ran(n, None)).collect::<Vec<_>>();
        let dir = tempfile::tempdir().unwrap();
        let h = CommandHistory::load(
            dir.path().join("history"),
            100,
            names(&["c0", "c1", "c2", "c3", "c4"]),
        );
        assert_eq!(h.take_in(names(&["c1", "c2", "c3", "c4", "brand new"])), 1);
        assert_eq!(h.get(h.end() - 1).as_deref(), Some("brand new"));
        // A command already there, run again elsewhere, is new too.
        assert_eq!(h.take_in(names(&["c3", "c4", "brand new", "c1", "c4"])), 2);
        assert_eq!(h.take_in(names(&["c3", "c4", "brand new", "c1", "c4"])), 0);
        // Rewritten beyond telling: nothing is called new.
        assert_eq!(h.take_in(names(&["p", "q"])), 0);
        assert_eq!(h.take_in(names(&["p", "q", "r"])), 1);
    }

    #[test]
    fn where_the_new_commands_begin() {
        let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(fresh_from(&[], &list(&["a", "b"])), 0);
        assert_eq!(fresh_from(&list(&["a", "b"]), &list(&["a", "b"])), 2);
        assert_eq!(fresh_from(&list(&["a", "b"]), &list(&["a", "b", "c"])), 2);
        assert_eq!(fresh_from(&list(&["a", "b"]), &list(&["b", "c"])), 1, "cut");
        assert_eq!(
            fresh_from(&list(&["a", "b"]), &list(&["x", "y"])),
            2,
            "gone"
        );
        assert_eq!(fresh_from(&list(&["a", "b"]), &[]), 0);
        // The last place the old end is found.
        assert_eq!(
            fresh_from(&list(&["ls", "ls"]), &list(&["ls", "ls", "ls", "pwd"])),
            3
        );
        let long: Vec<String> = (0..20).map(|i| format!("c{i}")).collect();
        let mut longer = long[5..].to_vec();
        longer.push("new".into());
        assert_eq!(fresh_from(&long, &longer), 15);
    }

    /// The same command run three seconds running in a shell is
    /// three runs. Only Flux's own note of a run is matched away.
    #[test]
    fn quick_repeats_in_the_shell_are_all_kept() {
        let dir = tempfile::tempdir().unwrap();
        let shell = vec![
            ran("ls", Some(100)),
            ran("cd x", Some(101)),
            ran("ls", Some(102)),
        ];
        let h = CommandHistory::load(dir.path().join("history"), 100, shell.clone());
        assert_eq!(commands(&h), shell);

        let h = CommandHistory::load(dir.path().join("none"), 100, vec![]);
        assert_eq!(h.take_in(shell.clone()), 3);
        assert_eq!(commands(&h), shell);

        // Flux ran one `ls`: one of the shell's is that run, and the
        // other stays.
        let h = CommandHistory::in_memory(100);
        h.append_at("ls".into(), Some(100));
        assert_eq!(h.take_in(shell.clone()), 2);
        assert_eq!(commands(&h), shell);
    }

    /// A shell may tidy the blanks off a line. It is still the run
    /// Flux noted.
    #[test]
    fn a_run_is_matched_whatever_blanks_end_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        std::fs::write(&path, ": 101:0;git status \n").unwrap();
        let h = CommandHistory::load(path, 100, vec![ran("git status", Some(100))]);
        assert_eq!(commands(&h), vec![ran("git status", Some(100))]);
        h.append_at("make  ".into(), Some(200));
        assert_eq!(
            h.take_in(vec![ran("git status", Some(100)), ran("make", Some(201))]),
            0
        );
    }

    /// A command run again straight away is one line, and the file
    /// keeps when it was last run.
    #[test]
    fn a_repeat_keeps_its_newer_time_across_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        {
            let h = CommandHistory::load(path.clone(), 100, vec![]);
            h.append_at("make".into(), Some(100));
            h.append_at("make".into(), Some(9_000));
        }
        let h = CommandHistory::load(path, 100, vec![]);
        assert_eq!(commands(&h), vec![ran("make", Some(9_000))]);
    }

    /// An old line of Flux's file, from before times were kept, is
    /// read as it always was: only `\n` meant anything in it.
    #[test]
    fn an_old_line_is_read_as_it_was_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        std::fs::write(&path, "printf 'a\\\\tb'\necho x\\ny\n").unwrap();
        let h = CommandHistory::load(path, 100, vec![]);
        assert_eq!(h.get(0).as_deref(), Some(r"printf 'a\\tb'"));
        assert_eq!(h.get(1).as_deref(), Some("echo x\ny"));
    }
}

/// How long ago `then` was, as a person says it: "just now",
/// "5 minutes ago", "3 months ago". Both in seconds since 1970.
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
mod time_tests {
    use super::*;

    #[test]
    fn a_command_is_kept_with_when_it_ran() {
        let dir = std::env::temp_dir().join(format!("flux-histtime-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history");
        // Lines from before times were kept, and one with a time.
        std::fs::write(&path, "ls\n: 1700000000:0;git pull\necho a\\nb\n").unwrap();
        let history = CommandHistory::load(path.clone(), 100, Vec::new());
        // Those without a time are the oldest.
        assert_eq!(history.get(0).as_deref(), Some("ls"));
        assert_eq!(history.at(0), None);
        assert_eq!(history.get(1).as_deref(), Some("echo a\nb"));
        assert_eq!(history.get(2).as_deref(), Some("git pull"));
        assert_eq!(history.at(2), Some(1_700_000_000));

        history.append_at("cargo test\n--all".into(), Some(1_800_000_000));
        let reloaded = CommandHistory::load(path, 100, Vec::new());
        assert_eq!(reloaded.len(), 4);
        assert_eq!(reloaded.get(3).as_deref(), Some("cargo test\n--all"));
        assert_eq!(reloaded.at(3), Some(1_800_000_000));
        assert_eq!(reloaded.at(0), None, "old lines are left as they were");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn how_long_ago_is_said_as_a_person_would() {
        let now = 2_000_000_000;
        let said = |secs: u64| ago(now - secs, now);
        assert_eq!(said(5), "just now");
        assert_eq!(said(60), "1 minute ago");
        assert_eq!(said(59 * 60), "59 minutes ago");
        assert_eq!(said(3_600), "1 hour ago");
        assert_eq!(said(4 * 3_600), "4 hours ago");
        assert_eq!(said(86_400), "1 day ago");
        assert_eq!(said(6 * 86_400), "6 days ago");
        assert_eq!(said(7 * 86_400), "1 week ago");
        assert_eq!(said(13 * 86_400), "1 week ago");
        assert_eq!(said(14 * 86_400), "2 weeks ago");
        assert_eq!(said(95 * 86_400), "3 months ago");
        assert_eq!(said(800 * 86_400), "2 years ago");
        assert_eq!(ago(now + 50, now), "just now", "a clock that went back");
    }
}
