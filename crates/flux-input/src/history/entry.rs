//! One command of the history, as kept and as written to
//! Flux's file.

/// How far apart, in seconds, Flux's note of a command and the
/// shell's may be and still be the one run: Flux notes when Enter
/// was pressed, the shell when it began.
pub(super) const SAME_RUN: u64 = 2;

/// One command, and when it ran if that is known (seconds since
/// 1970).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) command: String,
    pub(super) at: Option<u64>,
}

impl Entry {
    /// A line of Flux's history file.
    pub(super) fn read(line: &str) -> Self {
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

    pub(super) fn written(&self) -> String {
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

/// What two notes of one run have in common: the command with each
/// run of blanks made one and none at its ends, as a shell may tidy
/// it (`HIST_REDUCE_BLANKS`).
pub(super) fn same(command: &str) -> String {
    command.split_whitespace().collect::<Vec<_>>().join(" ")
}
