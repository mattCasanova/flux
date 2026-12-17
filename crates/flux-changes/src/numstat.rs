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
pub struct Stats {
    /// One for each file git counted, in git's order.
    pub stats: Vec<Stat>,
    /// git printed more than Flux reads: some files are missing.
    pub cut: bool,
}

/// One file's count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat {
    /// Its path now.
    pub path: GitPath,
    /// The path it had before, for a rename or a copy. The app asks it
    /// to see that git paired the file here as `git status` did.
    pub from: Option<GitPath>,
    /// Its lines gained and lost.
    pub lines: Lines,
}

/// What changed in a file, in lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lines {
    /// A text file: the lines it gained and the lines it lost.
    Text {
        /// Lines gained.
        added: usize,
        /// Lines lost.
        removed: usize,
    },
    /// git does not count the lines of a binary file.
    Binary,
}

/// Read what `git diff --numstat -z` printed.
///
/// # Errors
///
/// A record Flux does not understand, which the error names.
pub fn parse(bytes: &[u8], end: End) -> Result<Stats, Unread> {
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
                path: GitPath::new(name).map_err(unread)?,
                from: None,
                lines,
            });
            continue;
        }
        match (records.next(), records.next()) {
            (Some((_, from)), Some((_, to))) if !from.is_empty() && !to.is_empty() => {
                stats.push(Stat {
                    path: GitPath::new(to).map_err(unread)?,
                    from: Some(GitPath::new(from).map_err(unread)?),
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
