//! Reading a shell's own history file: the commands in it, oldest
//! first, each with when it ran if the shell wrote that down.
//!
//! Flux reads these files and never writes them. The shell records
//! what Flux sends it as it records anything typed at it.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A command, and when it ran (seconds since 1970) if that is known.
pub type Ran = (String, Option<u64>);

/// A shell's history file and how to read it. Remembers what the
/// file looked like when last read, so it is read again only once
/// the shell has written to it.
#[derive(Debug)]
pub struct HistoryFile {
    /// Where the file is. `None` when there is nowhere it could be
    /// (the machine has no home folder): then nothing is ever read.
    path: Option<PathBuf>,
    parse: fn(&[u8]) -> Vec<Ran>,
    /// The file's modified time (where the system keeps one) and
    /// length when last read.
    seen: Option<(Option<SystemTime>, u64)>,
}

impl HistoryFile {
    /// A history file at `path`, not read yet. `parse` turns the
    /// file's bytes into commands, oldest first.
    pub fn new(path: PathBuf, parse: fn(&[u8]) -> Vec<Ran>) -> Self {
        Self::at(Some(path), parse)
    }

    /// [`Self::new`], or with no `path` a history that is never
    /// read: [`Self::read_if_changed`] is always `None`.
    pub(crate) fn at(path: Option<PathBuf>, parse: fn(&[u8]) -> Vec<Ran>) -> Self {
        Self {
            path,
            parse,
            seen: None,
        }
    }

    /// Where the file is. The empty path when there is nowhere it
    /// could be.
    #[must_use]
    pub fn path(&self) -> &Path {
        self.path.as_deref().unwrap_or_else(|| Path::new(""))
    }

    /// The commands in the file, if it has changed since it was last
    /// read (or has not been read yet). `None` when there is nothing
    /// new, and when there is no such file: a shell that has never
    /// saved a command has none.
    pub fn read_if_changed(&mut self) -> Option<Vec<Ran>> {
        let path = self.path.as_deref()?;
        let meta = match std::fs::metadata(path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => {
                log::warn!("shell history {}: {e}", path.display());
                return None;
            }
        };
        let now = (meta.modified().ok(), meta.len());
        if self.seen == Some(now) {
            return None;
        }
        match std::fs::read(path) {
            Ok(bytes) => {
                self.seen = Some(now);
                // A shell may be part way through writing its last
                // line: only whole lines are commands. The rest is
                // read when the file next changes.
                let whole = bytes
                    .iter()
                    .rposition(|byte| *byte == b'\n')
                    .and_then(|end| bytes.get(..=end))
                    .unwrap_or_default();
                Some((self.parse)(whole))
            }
            Err(e) => {
                log::warn!("shell history {}: {e}", path.display());
                None
            }
        }
    }
}

/// zsh's history file. With `EXTENDED_HISTORY` set a line is
/// `: <when>:<seconds it took>;<command>`; without, the command
/// alone. A command of several lines ends each line but its last
/// with a backslash.
#[must_use]
pub fn zsh(bytes: &[u8]) -> Vec<Ran> {
    let bytes = unmetafied(bytes);
    let text = String::from_utf8_lossy(&bytes);
    let mut ran = Vec::new();
    let mut lines = text.lines();
    while let Some(first) = lines.next() {
        let mut entry = first.to_string();
        let mut whole = true;
        while entry.ends_with('\\') {
            let Some(next) = lines.next() else {
                // The file ends part way through a command of
                // several lines: zsh is still writing it.
                whole = false;
                break;
            };
            entry.pop();
            entry.push('\n');
            entry.push_str(next);
        }
        if !whole {
            break;
        }
        let timed = entry.strip_prefix(": ").and_then(|rest| {
            let (at, rest) = rest.split_once(':')?;
            let (_took, command) = rest.split_once(';')?;
            Some((command.to_string(), Some(at.trim().parse::<u64>().ok()?)))
        });
        let (command, at) = timed.unwrap_or((entry, None));
        if !command.trim().is_empty() {
            ran.push((command, at));
        }
    }
    ran
}

/// zsh hides some bytes in its history file: each is written as a
/// marker byte (0x83) and the byte itself with one bit flipped. This
/// puts them back.
///
/// The bytes it hides are the ones it uses for itself inside: NUL,
/// the marker, and the token bytes above it, 0x83 to 0xA2 in all
/// (zsh.h's `Meta` to `Marker`; checked against zsh 5.9, which
/// hides exactly those of the bytes 1 to 255). So "à", 0xC3 0xA0,
/// is on disk as 0xC3 0x83 0x80, and "é", 0xC3 0xA9, as itself.
///
/// A marker before a byte that would not come out as one of those,
/// or with no byte after it, is not zsh's writing but damage. It is
/// left out and the byte after it kept as it is (a newline above
/// all, so that two commands do not become one), and the count of
/// them is logged.
fn unmetafied(bytes: &[u8]) -> Vec<u8> {
    const META: u8 = 0x83;
    /// The last byte zsh hides (`Marker`).
    const HIDDEN_LAST: u8 = 0xA2;
    let hidden = |marked: u8| {
        let byte = marked ^ 0x20;
        (byte == 0 || (META..=HIDDEN_LAST).contains(&byte)).then_some(byte)
    };
    let mut out = Vec::with_capacity(bytes.len());
    let mut stray = 0_usize;
    let mut bytes = bytes.iter().copied().peekable();
    while let Some(byte) = bytes.next() {
        if byte != META {
            out.push(byte);
        } else if let Some(byte) = bytes.peek().copied().and_then(hidden) {
            out.push(byte);
            bytes.next();
        } else {
            stray += 1;
        }
    }
    if stray > 0 {
        log::warn!(
            "zsh history: {stray} marker byte(s) (0x83) before a byte zsh does not hide, or before none; left out"
        );
    }
    out
}

/// bash's history file: a command a line. With `HISTTIMEFORMAT` set,
/// a line of `#<when>` comes before each.
#[must_use]
pub fn bash(bytes: &[u8]) -> Vec<Ran> {
    let text = String::from_utf8_lossy(bytes);
    let mut ran = Vec::new();
    let mut at = None;
    for line in text.lines() {
        let stamp = line
            .strip_prefix('#')
            .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()));
        if let Some(stamp) = stamp {
            at = stamp.parse::<u64>().ok();
        } else if !line.trim().is_empty() {
            ran.push((line.to_string(), at.take()));
        }
    }
    ran
}

/// fish's history file:
///
/// ```text
/// - cmd: ls -la
///   when: 1712700000
/// ```
///
/// with a newline in a command written `\n` and a backslash `\\`.
#[must_use]
pub fn fish(bytes: &[u8]) -> Vec<Ran> {
    let text = String::from_utf8_lossy(bytes);
    let mut ran: Vec<Ran> = Vec::new();
    for line in text.lines() {
        if let Some(command) = line.strip_prefix("- cmd: ") {
            ran.push((fish_unescaped(command), None));
        } else if let Some(when) = line.strip_prefix("  when: ")
            && let Some(last) = ran.last_mut()
        {
            last.1 = when.trim().parse::<u64>().ok();
        }
    }
    ran.retain(|(command, _)| !command.trim().is_empty());
    ran
}

fn fish_unescaped(command: &str) -> String {
    let mut out = String::with_capacity(command.len());
    let mut chars = command.chars();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ran(command: &str, at: Option<u64>) -> Ran {
        (command.to_string(), at)
    }

    #[test]
    fn zsh_history_is_read_with_its_times() {
        let file = b": 1712700000:0;ls -la\n\
            : 1712700060:12;for f in *; do\\\n  echo $f\\\ndone\n\
            plain old line\n\
            : 1712700100:0;echo a;b\n\
            \n";
        assert_eq!(
            zsh(file),
            vec![
                ran("ls -la", Some(1_712_700_000)),
                ran("for f in *; do\n  echo $f\ndone", Some(1_712_700_060)),
                ran("plain old line", None),
                ran("echo a;b", Some(1_712_700_100)),
            ]
        );
    }

    /// What `zsh` reads from `file`, and how many stray marker
    /// bytes the log says it left out.
    fn zsh_and_strays(file: &[u8]) -> (Vec<Ran>, Option<String>) {
        use crate::test_log::{at, logged};
        let (read, log) = logged(|| zsh(file));
        let warned = at(&log, log::Level::Warn);
        assert!(warned.len() <= 1, "one warning for a file: {warned:?}");
        let count = warned.first().map(|line| {
            line.strip_prefix("zsh history: ")
                .and_then(|rest| rest.split_once(" marker byte(s) (0x83) before a byte"))
                .unwrap_or_else(|| panic!("not the warning expected: {line}"))
                .0
                .to_string()
        });
        (read, count)
    }

    /// The bytes zsh hides come back, and nothing is logged for them.
    #[test]
    fn bytes_zsh_hid_behind_its_marker_are_put_back() {
        // "à" is 0xC3 0xA0; zsh writes the 0xA0 as 0x83 0x80.
        let (read, strays) = zsh_and_strays(b"echo \xc3\x83\x80\n");
        assert_eq!(read, vec![ran("echo \u{e0}", None)]);
        assert_eq!(strays, None);
        // "é" is 0xC3 0xA9: not hidden, and read as it is.
        let (read, strays) = zsh_and_strays(b"echo \xc3\xa9\n");
        assert_eq!(read, vec![ran("echo \u{e9}", None)]);
        assert_eq!(strays, None);
        // The ends of what is hidden: the marker itself (written
        // 0x83 0xA3), 0xA2 (0x83 0x82) and NUL (0x83 0x20).
        assert_eq!(
            unmetafied(b"a\x83\xa3b\x83\x82c\x83\x20d"),
            b"a\x83b\xa2c\x00d"
        );
    }

    /// A marker before a byte zsh would not have hidden is damage:
    /// it is left out, the byte after it is kept as it is, and the
    /// log counts them.
    #[test]
    fn a_zsh_marker_byte_with_nothing_to_mark_is_left_out_and_logged() {
        // Before a newline, and as the file's last byte.
        let (read, strays) = zsh_and_strays(b"echo a\x83\necho b\n: 3:0;echo c\x83");
        assert_eq!(
            read,
            vec![
                ran("echo a", None),
                ran("echo b", None),
                ran("echo c", Some(3))
            ]
        );
        assert_eq!(strays.as_deref(), Some("2"));
        // Before a carriage return and its newline.
        let (read, strays) = zsh_and_strays(b"echo a\x83\r\necho b\n");
        assert_eq!(read, vec![ran("echo a", None), ran("echo b", None)]);
        assert_eq!(strays.as_deref(), Some("1"));
        // Before a letter: the letter is kept, not flipped to "A".
        let (read, strays) = zsh_and_strays(b"echo \x83a\n");
        assert_eq!(read, vec![ran("echo a", None)]);
        assert_eq!(strays.as_deref(), Some("1"));
        // As a line's first byte.
        let (read, strays) = zsh_and_strays(b"ls\n\x83pwd\n");
        assert_eq!(read, vec![ran("ls", None), ran("pwd", None)]);
        assert_eq!(strays.as_deref(), Some("1"));
    }

    /// Two markers in a row: the first hides nothing (the second
    /// would come out as 0xA3, which zsh does not hide) and is left
    /// out; the second is read with the byte after it as usual.
    #[test]
    fn of_two_zsh_markers_in_a_row_the_first_is_stray() {
        assert_eq!(unmetafied(b"a\x83\x83\x80b"), b"a\xa0b");
        let (_, strays) = zsh_and_strays(b"a\x83\x83\x80b\n");
        assert_eq!(strays.as_deref(), Some("1"));
        assert_eq!(unmetafied(b"a\x83\x83b"), b"ab", "both stray");
    }

    #[test]
    fn a_zsh_command_still_being_written_is_left_for_later() {
        let file = b": 1:0;ls\n: 2:0;for f in *; do\\\n";
        assert_eq!(zsh(file), vec![ran("ls", Some(1))]);
    }

    /// `à` is 0xC3 0xA0; zsh writes the second byte as 0x83 0x80.
    /// (`é`, 0xC3 0xA9, it writes as it is: 0xA9 is not a byte it
    /// hides.)
    #[test]
    fn zsh_history_outside_ascii_is_read() {
        let file = b": 1712700000:0;echo voil\xc3\x83\x80 caf\xc3\xa9\n";
        assert_eq!(zsh(file), vec![ran("echo voilà café", Some(1_712_700_000))]);
        // Bytes that are no text at all cost that character, not the
        // whole history.
        let broken = b"ls\necho \xff\xfe\npwd\n";
        assert_eq!(
            zsh(broken),
            vec![
                ran("ls", None),
                ran("echo \u{fffd}\u{fffd}", None),
                ran("pwd", None)
            ]
        );
    }

    #[test]
    fn bash_history_is_read_with_its_times_if_it_has_them() {
        let file = b"ls\n#1712700000\ngit pull\n# a comment typed at the prompt\n#\npwd\n";
        assert_eq!(
            bash(file),
            vec![
                ran("ls", None),
                ran("git pull", Some(1_712_700_000)),
                ran("# a comment typed at the prompt", None),
                ran("#", None),
                ran("pwd", None),
            ]
        );
    }

    #[test]
    fn fish_history_is_read_with_its_times() {
        let file = b"- cmd: ls -la\n  when: 1712700000\n  paths:\n    - src\n\
            - cmd: echo a\\nb \\\\ c\n  when: 1712700050\n- cmd: pwd\n";
        assert_eq!(
            fish(file),
            vec![
                ran("ls -la", Some(1_712_700_000)),
                ran("echo a\nb \\ c", Some(1_712_700_050)),
                ran("pwd", None),
            ]
        );
    }

    #[test]
    fn a_history_file_is_read_again_only_when_it_has_changed() {
        let dir = std::env::temp_dir().join(format!("flux-shellhist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history");
        let mut file = HistoryFile::new(path.clone(), zsh);
        assert_eq!(file.read_if_changed(), None, "no file yet");
        std::fs::write(&path, ": 1:0;ls\n").unwrap();
        assert_eq!(file.read_if_changed(), Some(vec![ran("ls", Some(1))]));
        assert_eq!(file.read_if_changed(), None, "nothing new");
        // A last line still being written is not yet a command.
        std::fs::write(&path, ": 1:0;ls\n: 2:0;pwd\n: 3:0;rm -rf bui").unwrap();
        assert_eq!(
            file.read_if_changed(),
            Some(vec![ran("ls", Some(1)), ran("pwd", Some(2))])
        );
        std::fs::write(&path, ": 1:0;ls\n: 2:0;pwd\n: 3:0;rm -rf build/tmp\n").unwrap();
        assert_eq!(
            file.read_if_changed(),
            Some(vec![
                ran("ls", Some(1)),
                ran("pwd", Some(2)),
                ran("rm -rf build/tmp", Some(3))
            ])
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// No file is no history, and nothing to say. A file that is
    /// there and cannot be read is no history either, and the log
    /// says why.
    #[test]
    fn a_missing_history_file_is_quiet_and_one_that_cannot_be_read_is_logged() {
        use crate::test_log::{at, logged};
        let dir = std::env::temp_dir().join(format!("flux-shellhist-err-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut missing = HistoryFile::new(dir.join("none"), zsh);
        let (read, log) = logged(|| missing.read_if_changed());
        assert_eq!(read, None);
        assert!(log.is_empty(), "{log:?}");
        // A path through a plain file: an error, and not "no such file".
        let plain = dir.join("plain");
        std::fs::write(&plain, "ls\n").unwrap();
        let through = plain.join("history");
        let mut unreadable = HistoryFile::new(through.clone(), zsh);
        let (read, log) = logged(|| unreadable.read_if_changed());
        assert_eq!(read, None);
        let warned = at(&log, log::Level::Warn);
        let [line] = warned.as_slice() else {
            panic!("one warning, not {warned:?}");
        };
        let start = format!("shell history {}: ", through.display());
        assert!(line.starts_with(&start), "{line}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
