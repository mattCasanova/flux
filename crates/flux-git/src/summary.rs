//! A repository's changes as the page shows them: its root, its
//! branch, each file with the lines it gained and lost, and the sums.

use std::collections::{HashMap, HashSet};

use flux_changes::numstat::{self, Lines, Stat};
use flux_changes::path::GitPath;
use flux_changes::status::{Entry, Head, Letter, Stands};

use super::AskError;
use super::ask::Git;
use super::calls::{Root, Side};

/// What has changed in one repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changes {
    /// The repository's root.
    pub root: Root,
    /// `None` only when git's output was cut before the branch, which
    /// it prints first: `cut` is then set, and no file was read.
    pub head: Option<Head>,
    /// Every file git listed, in git's order (by path).
    pub files: Vec<File>,
    /// The sums of `files`.
    pub totals: Totals,
    /// The repository's own filter drivers, whose programs Flux did
    /// not run. A file one of them handles may show as changed when
    /// it is not, and its diff shows the file as it is on disk.
    pub filters_off: Vec<String>,
    /// git printed more than Flux reads: some files, or some counts,
    /// are missing.
    pub cut: bool,
}

/// One file, and the lines it gained and lost on each side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// What `git status` says of it.
    pub entry: Entry,
    /// What is staged, in lines.
    pub staged: Count,
    /// What is changed in the tree and not staged, in lines.
    pub changed: Count,
}

/// The lines one side of a file gained and lost, as far as Flux knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    /// git's count.
    Lines(Lines),
    /// Nothing to count: no change on this side, or one git does not
    /// count (a file it does not track, a file in conflict: its
    /// `stands` tells the two apart).
    Uncounted,
    /// git listed a change on this side and gave no count for it, or
    /// a count of another change: one that pairs the file with another
    /// path than the list does, or with none. The tree changed between
    /// the two questions, or the repository's config has the two find
    /// renames differently (`status.renameLimit` and
    /// `diff.renameLimit`): the number would not be of what is shown.
    Missing,
}

/// The sums the top line shows.
///
/// A file changed on both sides counts once in `files`, and its lines
/// count on each side. `added` and
/// `removed` hold only the counts of lines git gave: a binary file, a
/// file git does not count (untracked, in conflict) and a count that
/// is `Missing` add nothing, and `left_out` says how many files that
/// leaves out of them, whole or in part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// How many files are listed.
    pub files: usize,
    /// Lines added, on both sides.
    pub added: usize,
    /// Lines removed, on both sides.
    pub removed: usize,
    /// Files whose lines are not all in `added` and `removed`: those
    /// with a side binary or `Missing`, and those with no side
    /// counted.
    pub left_out: usize,
}

impl Git {
    /// What has changed in the repository whose root is `root`.
    ///
    /// # Errors
    ///
    /// Any of its four calls failed, or git gave no branch: see
    /// [`AskError`].
    pub(crate) fn changes(&self, root: &Root) -> Result<Changes, AskError> {
        let filters = self.repository_filters(root)?;
        let status = self.status_with(root, &filters)?;
        let staged = self.numstat(root, Side::Staged, &filters)?;
        let tree = self.numstat(root, Side::Tree, &filters)?;
        if status.head.is_none() && !status.cut {
            return Err(AskError::NoBranch);
        }
        let conflicted: HashSet<GitPath> = status
            .entries
            .iter()
            .filter(|entry| matches!(entry.stands, Stands::Conflicted(_)))
            .map(|entry| entry.path.clone())
            .collect();
        let staged_lines = by_path(&staged, &conflicted);
        let tree_lines = by_path(&tree, &conflicted);
        let files: Vec<File> = status
            .entries
            .into_iter()
            .map(|entry| File {
                staged: count_of(&staged_lines, &entry, entry.stands.staged()),
                changed: count_of(&tree_lines, &entry, entry.stands.changed()),
                entry,
            })
            .collect();
        Ok(Changes {
            root: root.clone(),
            head: status.head,
            totals: totals(&files),
            files,
            filters_off: filters
                .iter()
                .map(|name| name.to_string_lossy().into_owned())
                .collect(),
            cut: status.cut || staged.cut || tree.cut,
        })
    }
}

/// Each path's count. git gives one row a path, but for a file in
/// conflict, which is in `conflicted`: in the tree it gives two (the
/// unmerged pair as `0 0`, then the tree against its side). Such a
/// file has no count, so its rows are passed over. A second row for
/// any other path is logged, and the first kept.
fn by_path<'a>(
    stats: &'a numstat::Stats,
    conflicted: &HashSet<GitPath>,
) -> HashMap<&'a GitPath, &'a Stat> {
    let mut counts = HashMap::new();
    for stat in &stats.stats {
        if conflicted.contains(&stat.path) {
            continue;
        }
        if counts.contains_key(&stat.path) {
            log::warn!(
                "changes: git counted {} twice; the first count is kept",
                stat.path.shown()
            );
        } else {
            counts.insert(&stat.path, stat);
        }
    }
    counts
}

/// The count for `entry` on a side, whose change on it is `letter`.
fn count_of(counts: &HashMap<&GitPath, &Stat>, entry: &Entry, letter: Option<Letter>) -> Count {
    let Some(letter) = letter else {
        return Count::Uncounted;
    };
    let Some(stat) = counts.get(&entry.path) else {
        log::debug!(
            "changes: git counted no lines for {}, which it listed",
            entry.path.shown()
        );
        return Count::Missing;
    };
    let listed_from = match letter {
        Letter::Renamed | Letter::Copied => entry.from.as_ref(),
        Letter::Modified | Letter::TypeChanged | Letter::Added | Letter::Deleted => None,
    };
    if stat.from.as_ref() != listed_from {
        log::debug!(
            "changes: git counted {} as from {:?} and listed it as from {:?}",
            entry.path.shown(),
            stat.from.as_ref().map(GitPath::shown),
            listed_from.map(GitPath::shown)
        );
        return Count::Missing;
    }
    Count::Lines(stat.lines)
}

fn totals(files: &[File]) -> Totals {
    let mut totals = Totals {
        files: files.len(),
        ..Totals::default()
    };
    for file in files {
        let mut counted = false;
        let mut short = false;
        for count in [file.staged, file.changed] {
            match count {
                Count::Lines(Lines::Text { added, removed }) => {
                    totals.added += added;
                    totals.removed += removed;
                    counted = true;
                }
                Count::Lines(Lines::Binary) | Count::Missing => short = true,
                // No change on this side, or one git does not count:
                // a file with no side counted is left out below.
                Count::Uncounted => {}
            }
        }
        if short || !counted {
            totals.left_out += 1;
        }
    }
    totals
}
