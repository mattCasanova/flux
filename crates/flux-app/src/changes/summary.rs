//! A repository's changes as the page shows them: its root, its
//! branch, each file with the lines it gained and lost, and the sums.

use std::collections::HashMap;

use flux_changes::numstat::{self, Lines, Stat};
use flux_changes::path::GitPath;
use flux_changes::status::{Entry, Head, Letter};

use super::AskError;
use super::ask::Git;
use super::calls::{Root, Side};

/// What has changed in one repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Changes {
    pub(crate) root: Root,
    /// `None` only when git's output was cut before the branch, which
    /// it prints first: `cut` is then set, and no file was read.
    pub(crate) head: Option<Head>,
    /// Every file git listed, in git's order (by path).
    pub(crate) files: Vec<File>,
    pub(crate) totals: Totals,
    /// The repository's own filter drivers, whose programs Flux did
    /// not run. A file one of them handles may show as changed when
    /// it is not, and its diff shows the file as it is on disk.
    pub(crate) filters_off: Vec<String>,
    /// git printed more than Flux reads: some files, or some counts,
    /// are missing.
    pub(crate) cut: bool,
}

/// One file, and the lines it gained and lost on each side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct File {
    pub(crate) entry: Entry,
    /// What is staged, in lines.
    pub(crate) staged: Count,
    /// What is changed in the tree and not staged, in lines.
    pub(crate) changed: Count,
}

/// The lines one side of a file gained and lost, as far as Flux knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Count {
    /// git's count.
    Lines(Lines),
    /// Nothing to count: no change on this side, or one git does not
    /// count (a file it does not track, a file in conflict).
    Uncounted,
    /// git listed a change on this side and gave no count for it, or
    /// a count of another change: one that pairs the file with another
    /// path than the list does, or with none. The tree changed between
    /// the two questions, or the repository's config has the two find
    /// renames differently (`status.renameLimit` and
    /// `diff.renameLimit`): the number would not be of what is shown.
    Missing,
}

/// The sums the top line shows. A file changed on both sides counts
/// once in `files`, and its lines count on each side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Totals {
    pub(crate) files: usize,
    pub(crate) added: usize,
    pub(crate) removed: usize,
}

impl Git {
    /// What has changed in the repository whose root is `root`.
    pub(crate) fn changes(&self, root: &Root) -> Result<Changes, AskError> {
        let filters = self.repository_filters(root)?;
        let status = self.status_with(root, &filters)?;
        let staged = self.numstat(root, Side::Staged, &filters)?;
        let tree = self.numstat(root, Side::Tree, &filters)?;
        if status.head.is_none() && !status.cut {
            return Err(AskError::NoBranch);
        }
        let staged_lines = by_path(&staged);
        let tree_lines = by_path(&tree);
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

/// Each path's count. git gives one row a path; a second is logged,
/// and the first kept.
fn by_path(stats: &numstat::Stats) -> HashMap<&GitPath, &Stat> {
    let mut counts = HashMap::new();
    for stat in &stats.stats {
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
    for count in files.iter().flat_map(|file| [file.staged, file.changed]) {
        match count {
            Count::Lines(Lines::Text { added, removed }) => {
                totals.added += added;
                totals.removed += removed;
            }
            Count::Lines(Lines::Binary) | Count::Uncounted | Count::Missing => {}
        }
    }
    totals
}
