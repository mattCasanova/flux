//! How many lines each file gained and lost, as `git diff --numstat
//! -z` prints it.
//!
//! A file is `added TAB removed TAB path NUL`. A renamed or copied
//! file is `added TAB removed TAB NUL from NUL to NUL`. A binary
//! file has `-` for both numbers.

use super::path::GitPath;
use super::records::{self, End, Unread};

const WHAT: &str = "a count of lines";

/// Every file's count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stats {
    pub(crate) stats: Vec<Stat>,
    /// git printed more than Flux reads: some files are missing.
    pub(crate) cut: bool,
}

/// One file's count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stat {
    pub(crate) path: GitPath,
    /// The path it had before, for a rename or a copy.
    pub(crate) from: Option<GitPath>,
    pub(crate) lines: Lines,
}

/// What changed in a file, in lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lines {
    Text {
        added: usize,
        removed: usize,
    },
    /// git does not count the lines of a binary file.
    Binary,
}

/// Read what `git diff --numstat -z` printed. A record Flux does not
/// understand is an error that names it.
pub(crate) fn parse(bytes: &[u8], end: End) -> Result<Stats, Unread> {
    let mut records = records::split(bytes, 0, end, WHAT)?
        .into_iter()
        .enumerate()
        .map(|(at, record)| (at + 1, record));
    let mut stats = Vec::new();
    while let Some((at, record)) = records.next() {
        let unread = |why| Unread::new(WHAT, at, record, why);
        let (lines, name) = counts(record).map_err(unread)?;
        if !name.is_empty() {
            stats.push(Stat {
                path: GitPath::new(name),
                from: None,
                lines,
            });
            continue;
        }
        match (records.next(), records.next()) {
            (Some((_, from)), Some((_, to))) if !from.is_empty() && !to.is_empty() => {
                stats.push(Stat {
                    path: GitPath::new(to),
                    from: Some(GitPath::new(from)),
                    lines,
                });
            }
            // The two paths were cut off with the rest.
            (_, None) if end == End::Cut => break,
            (Some(_) | None, Some(_) | None) => {
                return Err(unread("a rename without both its paths"));
            }
        }
    }
    Ok(Stats {
        stats,
        cut: end == End::Cut,
    })
}

/// `added TAB removed TAB path`: the counts, and the path (empty
/// for a rename, whose paths follow).
fn counts(record: &[u8]) -> Result<(Lines, &[u8]), &'static str> {
    let mut parts = record.splitn(3, |b| *b == b'\t');
    let (Some(added), Some(removed), Some(name)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err("not two counts and a path");
    };
    let lines = match (added, removed) {
        (b"-", b"-") => Lines::Binary,
        _ => Lines::Text {
            added: records::number(added)?,
            removed: records::number(removed)?,
        },
    };
    Ok((lines, name))
}
