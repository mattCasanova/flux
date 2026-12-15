//! Command history: a rolling buffer of previously submitted commands.
//!
//! Persisted as plain newline-separated entries in
//! `~/.local/share/flux/history`. Multi-line commands are escaped
//! (`\n` → `\\n`) so each disk line is one entry. On startup, history
//! is seeded from the shell's own history file (via `flux-shell`) so
//! the user starts with their full existing history.
//!
//! A command Flux itself ran is written with the time it ran, in the
//! form zsh's own history uses (`: 1700000000:0;command`); a line
//! without one is a command from before Flux kept times, or one taken
//! from the shell's history at first run.
//!
//! Duplicate-consecutive commands are suppressed. Empty commands are
//! dropped. On load, entries past `max_size` are truncated from the
//! front (oldest dropped first).

use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

pub const DEFAULT_MAX_SIZE: usize = 10_000;

/// One command, and when it ran if that is known (seconds since
/// 1970).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    command: String,
    at: Option<u64>,
}

impl Entry {
    /// A line of the history file.
    fn read(line: &str) -> Self {
        let timed = line.strip_prefix(": ").and_then(|rest| {
            let (at, rest) = rest.split_once(':')?;
            let (_took, command) = rest.split_once(';')?;
            Some((at.parse::<u64>().ok()?, command))
        });
        match timed {
            Some((at, command)) => Self {
                command: command.replace("\\n", "\n"),
                at: Some(at),
            },
            None => Self {
                command: line.replace("\\n", "\n"),
                at: None,
            },
        }
    }

    fn written(&self) -> String {
        let command = self.command.replace('\n', "\\n");
        match self.at {
            Some(at) => format!(": {at}:0;{command}"),
            None => command,
        }
    }
}

#[derive(Clone)]
pub struct CommandHistory {
    entries: Vec<Entry>,
    path: Option<PathBuf>,
    max_size: usize,
}

impl CommandHistory {
    /// In-memory-only history with no persistence. Used in tests and
    /// when `platform::data_dir()` fails.
    pub fn in_memory(max_size: usize) -> Self {
        Self {
            entries: Vec::new(),
            path: None,
            max_size,
        }
    }

    /// Load Flux history from disk, seeded with shell history entries
    /// that aren't already present. If the Flux history file doesn't
    /// exist yet (first run), the shell history becomes the initial set.
    pub fn load(path: PathBuf, max_size: usize, shell_entries: Vec<String>) -> Self {
        let mut entries = Vec::new();

        // Load existing Flux history from disk.
        match std::fs::File::open(&path) {
            Ok(file) => {
                for line in BufReader::new(file).lines().map_while(Result::ok) {
                    let entry = Entry::read(&line);
                    if !entry.command.is_empty() {
                        entries.push(entry);
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // First run — seed from shell history.
                entries = shell_entries
                    .into_iter()
                    .filter(|s| !s.trim().is_empty())
                    .map(|command| Entry { command, at: None })
                    .collect();
            }
            Err(e) => {
                log::warn!("Failed to load history from {}: {}", path.display(), e);
                // Fall back to shell history on read failure too.
                entries = shell_entries
                    .into_iter()
                    .filter(|s| !s.trim().is_empty())
                    .map(|command| Entry { command, at: None })
                    .collect();
            }
        }

        // Truncate oldest if over the cap.
        if entries.len() > max_size {
            let excess = entries.len() - max_size;
            entries.drain(..excess);
        }

        Self {
            entries,
            path: Some(path),
            max_size,
        }
    }

    /// Append a command to history. Empty commands and duplicates of
    /// the most recent entry are dropped. Writes through to the file
    /// immediately (append mode — no full rewrite).
    pub fn append(&mut self, command: String) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|since| since.as_secs());
        self.append_at(command, now);
    }

    /// [`Self::append`], as of `at`.
    pub fn append_at(&mut self, command: String, at: Option<u64>) {
        if command.trim().is_empty() {
            return;
        }
        if self.entries.last().map(|last| &last.command) == Some(&command) {
            return;
        }
        let entry = Entry { command, at };
        self.entries.push(entry.clone());

        if self.entries.len() > self.max_size {
            let excess = self.entries.len() - self.max_size;
            self.entries.drain(..excess);
        }

        if let Some(path) = &self.path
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
        writeln!(file, "{}", entry.written())?;
        Ok(())
    }

    pub fn get(&self, index: usize) -> Option<&str> {
        self.entries.get(index).map(|entry| entry.command.as_str())
    }

    /// When the command at `index` ran, in seconds since 1970, if
    /// Flux knows.
    pub fn at(&self, index: usize) -> Option<u64> {
        self.entries.get(index).and_then(|entry| entry.at)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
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

    #[test]
    fn in_memory_append_and_get() {
        let mut h = CommandHistory::in_memory(100);
        h.append("ls".into());
        h.append("cd /tmp".into());
        assert_eq!(h.len(), 2);
        assert_eq!(h.get(0), Some("ls"));
        assert_eq!(h.get(1), Some("cd /tmp"));
    }

    #[test]
    fn suppresses_duplicate_consecutive() {
        let mut h = CommandHistory::in_memory(100);
        h.append("ls".into());
        h.append("ls".into());
        assert_eq!(h.len(), 1);
    }

    #[test]
    fn allows_non_consecutive_duplicates() {
        let mut h = CommandHistory::in_memory(100);
        h.append("ls".into());
        h.append("cd /tmp".into());
        h.append("ls".into());
        assert_eq!(h.len(), 3);
    }

    #[test]
    fn suppresses_empty() {
        let mut h = CommandHistory::in_memory(100);
        h.append("".into());
        h.append("   ".into());
        assert_eq!(h.len(), 0);
    }

    #[test]
    fn rolling_cap() {
        let mut h = CommandHistory::in_memory(3);
        h.append("a".into());
        h.append("b".into());
        h.append("c".into());
        h.append("d".into());
        assert_eq!(h.len(), 3);
        assert_eq!(h.get(0), Some("b"));
        assert_eq!(h.get(2), Some("d"));
    }

    #[test]
    fn persists_and_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");

        {
            let mut h = CommandHistory::load(path.clone(), 100, vec![]);
            h.append("one".into());
            h.append("two".into());
        }

        let h2 = CommandHistory::load(path, 100, vec![]);
        assert_eq!(h2.len(), 2);
        assert_eq!(h2.get(0), Some("one"));
        assert_eq!(h2.get(1), Some("two"));
    }

    #[test]
    fn multiline_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        let cmd = "for f in *; do\n  echo $f\ndone";
        {
            let mut h = CommandHistory::load(path.clone(), 100, vec![]);
            h.append(cmd.into());
        }
        let h2 = CommandHistory::load(path, 100, vec![]);
        assert_eq!(h2.len(), 1);
        assert_eq!(h2.get(0), Some(cmd));
    }

    #[test]
    fn seeds_from_shell_on_first_run() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        let shell_entries = vec!["ls".into(), "cd /tmp".into(), "git status".into()];

        let h = CommandHistory::load(path, 100, shell_entries);
        assert_eq!(h.len(), 3);
        assert_eq!(h.get(0), Some("ls"));
        assert_eq!(h.get(2), Some("git status"));
    }

    #[test]
    fn does_not_seed_if_flux_history_exists() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");

        // Write a Flux history file first.
        {
            let mut h = CommandHistory::load(path.clone(), 100, vec![]);
            h.append("flux-cmd".into());
        }

        // Load again with shell entries — they should NOT appear.
        let h2 = CommandHistory::load(path, 100, vec!["shell-cmd".into()]);
        assert_eq!(h2.len(), 1);
        assert_eq!(h2.get(0), Some("flux-cmd"));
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
        // Lines from before times were kept, and one from zsh's form.
        std::fs::write(&path, "ls\n: 1700000000:0;git pull\necho a\\nb\n").unwrap();
        let mut history = CommandHistory::load(path.clone(), 100, Vec::new());
        assert_eq!(history.get(0), Some("ls"));
        assert_eq!(history.at(0), None);
        assert_eq!(history.get(1), Some("git pull"));
        assert_eq!(history.at(1), Some(1_700_000_000));
        assert_eq!(history.get(2), Some("echo a\nb"));

        history.append_at("cargo test\n--all".into(), Some(1_800_000_000));
        let reloaded = CommandHistory::load(path, 100, Vec::new());
        assert_eq!(reloaded.len(), 4);
        assert_eq!(reloaded.get(3), Some("cargo test\n--all"));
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
        assert_eq!(said(14 * 86_400), "2 weeks ago");
        assert_eq!(said(95 * 86_400), "3 months ago");
        assert_eq!(said(800 * 86_400), "2 years ago");
        assert_eq!(ago(now + 50, now), "just now", "a clock that went back");
    }
}
