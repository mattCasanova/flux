//! Command history: the commands run before, oldest first, each
//! with when it ran if that is known.
//!
//! It is made of two files. The shell's own history file (read by
//! `flux-shell`, never written by Flux) is the main one: it holds
//! what was run in every terminal, and the shell records what Flux
//! sends it as it records anything typed at it. Flux's own file,
//! `~/.local/share/flux/history`, holds what was run in Flux, for
//! the shells and settings that save late or not at all. The two are
//! laid together by time, a command that is in both kept once.
//!
//! Every pane has the same history: a [`CommandHistory`] is a handle,
//! and its clones are the same store.
//!
//! A line of Flux's file is `: <when>:0;<command>`, the form zsh
//! uses, with a newline in the command written `\n` and a backslash
//! `\\`. A line without a time is from before Flux kept them.
//!
//! Empty commands are dropped, and so is a command the same as the
//! one before it. Past `max_size` the oldest go.

use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub const DEFAULT_MAX_SIZE: usize = 10_000;

/// How far apart, in seconds, Flux's note of a command and the
/// shell's may be and still be the one run: Flux notes when Enter
/// was pressed, the shell when it began.
const SAME_RUN: u64 = 2;

/// How many of the newest commands are looked through for one that
/// is already there.
const RECENT: usize = 200;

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

/// The history every pane shares. Cloning it gives another handle on
/// the same commands.
#[derive(Clone)]
pub struct CommandHistory {
    store: Arc<Mutex<Store>>,
}

struct Store {
    entries: Vec<Entry>,
    path: Option<PathBuf>,
    max_size: usize,
    /// What has been taken from the shell's file so far: the newest
    /// time in it, and how many commands it held.
    shell_newest: Option<u64>,
    shell_count: usize,
}

impl Store {
    /// Add `entry` at the end unless it is empty or the last command
    /// again. True if it was added.
    fn push(&mut self, entry: Entry) -> bool {
        if entry.command.trim().is_empty() {
            return false;
        }
        if let Some(last) = self.entries.last_mut()
            && last.command == entry.command
        {
            // Run again: the one line says when it was last run.
            last.at = entry.at.max(last.at);
            return false;
        }
        self.entries.push(entry);
        self.trim();
        true
    }

    fn trim(&mut self) {
        if self.entries.len() > self.max_size {
            let excess = self.entries.len() - self.max_size;
            self.entries.drain(..excess);
        }
    }

    /// Is `command`, run at about `at`, already among the newest
    /// commands? (The newest are near the end but not in strict
    /// order of time, so a fixed number of them is looked through.)
    fn has_run(&self, command: &str, at: u64) -> bool {
        self.entries.iter().rev().take(RECENT).any(|entry| {
            entry.command == command && entry.at.is_some_and(|known| known.abs_diff(at) <= SAME_RUN)
        })
    }
}

/// Flux's own commands and the shell's as one list, oldest first.
///
/// Those with times are laid together by time. Those without go
/// first, in the order they were written: the shell's, then Flux's
/// own old lines the shell does not have. A shell command without a
/// time that Flux has with one is left to Flux's.
fn merged(own: Vec<Entry>, shell: Vec<Entry>) -> Vec<Entry> {
    let in_shell: HashSet<&str> = shell.iter().map(|e| e.command.as_str()).collect();
    let own_timed: HashSet<&str> = own
        .iter()
        .filter(|e| e.at.is_some())
        .map(|e| e.command.as_str())
        .collect();
    let mut untimed: Vec<Entry> = Vec::new();
    let mut timed: Vec<Entry> = Vec::new();
    for entry in &own {
        if entry.at.is_none() && !in_shell.contains(entry.command.as_str()) {
            untimed.push(entry.clone());
        }
    }
    for entry in &shell {
        match entry.at {
            Some(_) => timed.push(entry.clone()),
            None if own_timed.contains(entry.command.as_str()) => {}
            None => untimed.push(entry.clone()),
        }
    }
    timed.extend(own.iter().filter(|e| e.at.is_some()).cloned());
    timed.sort_by_key(|entry| entry.at);

    let mut store = Store {
        entries: Vec::with_capacity(untimed.len() + timed.len()),
        path: None,
        max_size: usize::MAX,
        shell_newest: None,
        shell_count: 0,
    };
    for entry in untimed {
        store.push(entry);
    }
    for entry in timed {
        let at = entry.at.unwrap_or_default();
        if !store.has_run(&entry.command, at) {
            store.push(entry);
        }
    }
    store.entries
}

fn entries_of(shell: Vec<(String, Option<u64>)>) -> Vec<Entry> {
    shell
        .into_iter()
        .filter(|(command, _)| !command.trim().is_empty())
        .map(|(command, at)| Entry { command, at })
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
        Self::new(Store {
            entries: Vec::new(),
            path: None,
            max_size,
            shell_newest: None,
            shell_count: 0,
        })
    }

    /// The history at startup: Flux's own file at `path` and the
    /// shell's commands (`shell`, oldest first, each with when it
    /// ran if the shell says), as one list.
    pub fn load(path: PathBuf, max_size: usize, shell: Vec<(String, Option<u64>)>) -> Self {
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
        let mut store = Store {
            shell_newest: shell.iter().filter_map(|entry| entry.at).max(),
            shell_count: shell.len(),
            entries: merged(own, shell),
            path: Some(path),
            max_size,
        };
        store.trim();
        Self::new(store)
    }

    /// Take in what the shell's history file holds now (all of it,
    /// oldest first): the commands in it that are new since it was
    /// last given, which are those run in other terminals. Returns
    /// how many were added.
    pub fn take_in(&self, shell: Vec<(String, Option<u64>)>) -> usize {
        let shell = entries_of(shell);
        let mut store = self.store();
        let was_count = std::mem::replace(&mut store.shell_count, shell.len());
        let was_newest = store.shell_newest;
        let mut added = 0;
        for (index, entry) in shell.into_iter().enumerate() {
            let new = match (entry.at, was_newest) {
                // The same second as the newest seen may hold more.
                (Some(at), Some(newest)) => at >= newest && !store.has_run(&entry.command, at),
                (Some(at), None) => !store.has_run(&entry.command, at),
                // A file without times can only be told by its
                // length: what is past where it ended last time, and
                // was not run from here.
                (None, _) => {
                    index >= was_count
                        && !store
                            .entries
                            .iter()
                            .rev()
                            .take(RECENT)
                            .any(|known| known.command == entry.command)
                }
            };
            if let Some(at) = entry.at {
                store.shell_newest = Some(store.shell_newest.map_or(at, |newest| newest.max(at)));
            }
            if new && store.push(entry) {
                added += 1;
            }
        }
        added
    }

    /// Append a command to history. Empty commands and duplicates of
    /// the most recent entry are dropped. Writes through to the file
    /// immediately (append mode — no full rewrite).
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
        if !store.push(entry.clone()) {
            return;
        }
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

    pub fn get(&self, index: usize) -> Option<String> {
        self.store()
            .entries
            .get(index)
            .map(|entry| entry.command.clone())
    }

    /// When the command at `index` ran, in seconds since 1970, if
    /// Flux knows.
    pub fn at(&self, index: usize) -> Option<u64> {
        self.store().entries.get(index).and_then(|entry| entry.at)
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
            .map(|(index, _)| index)
            .collect();
        places.reverse();
        places
    }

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
        (0..history.len())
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
        assert_eq!(h.get(0).as_deref(), Some("b"));
        assert_eq!(h.get(2).as_deref(), Some("d"));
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
    /// bash as it comes): its commands first, in its order, and
    /// Flux's own, which have times, after.
    #[test]
    fn a_shell_history_without_times_goes_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        std::fs::write(&path, ": 300:0;git push\n").unwrap();
        let shell = vec![ran("ls", None), ran("git push", None), ran("pwd", None)];
        let h = CommandHistory::load(path, 100, shell.clone());
        assert_eq!(
            commands(&h),
            vec![
                ran("ls", None),
                ran("pwd", None),
                ran("git push", Some(300))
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
        assert_eq!(h.get(0).as_deref(), Some("c6"));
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
