use crate::error::{Unread, What, Why};
use crate::path::GitPath;
use crate::records::{self, End};

// What `git diff --numstat -z` prints. A file is `added TAB removed TAB
// path NUL`; one renamed or copied is `added TAB removed TAB NUL from NUL
// to NUL`; a binary file has `-` for both numbers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    // In git's order.
    pub stats: Vec<Stat>,
    // git printed more than was read: some files are missing.
    pub cut: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat {
    pub path: GitPath,
    // The path it had before, for a rename or a copy: by it one sees that
    // git paired the file here as `git status` did.
    pub from: Option<GitPath>,
    pub lines: Lines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lines {
    Text { added: usize, removed: usize },
    // git counts no lines of a binary file.
    Binary,
}

pub fn counts(bytes: &[u8], end: End) -> Result<Stats, Unread> {
    let mut records = records::split(bytes, end, What::Counts)?.into_iter();
    let mut stats = Vec::new();
    while let Some((at, record)) = records.next() {
        let unread = What::Counts.unread(at);
        let (lines, name) = lines_and_name(record).map_err(&unread)?;
        if !name.is_empty() {
            stats.push(Stat {
                path: GitPath::new(name).map_err(&unread)?,
                from: None,
                lines,
            });
            continue;
        }
        match (records.next(), records.next()) {
            (Some((_, from)), Some((_, to))) if !from.is_empty() && !to.is_empty() => {
                stats.push(Stat {
                    path: GitPath::new(to).map_err(&unread)?,
                    from: Some(GitPath::new(from).map_err(&unread)?),
                    lines,
                });
            }
            // The two paths were cut off with the rest.
            (_, None) if end == End::Cut => break,
            (Some(_) | None, Some(_) | None) => return Err(unread(Why::RenameShortOfPaths)),
        }
    }
    Ok(Stats {
        stats,
        cut: end == End::Cut,
    })
}

// The name is empty for a rename, whose paths follow.
fn lines_and_name(record: &[u8]) -> Result<(Lines, &[u8]), Why> {
    let mut parts = record.splitn(3, |byte| *byte == b'\t');
    let (Some(added), Some(removed), Some(name)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(Why::NotCounts);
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
