use std::collections::{HashMap, HashSet};

use crate::numstat::{Lines, Stat, Stats};
use crate::path::GitPath;
use crate::status::{Entry, Letter, Stands, Status};

// How much is changed in a repository. A file changed on both sides counts
// once, and its lines on each side. The lines are only those git counted: a
// binary file, a file git does not track and one in conflict add none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub files: usize,
    pub added: usize,
    pub removed: usize,
    // git printed more than was read: there is more than this.
    pub is_short: bool,
}

// Of one look at a repository: what `git status` listed, and the lines git
// counted of what is staged and of what is in the tree.
#[must_use]
pub fn totals(status: &Status, staged: &Stats, tree: &Stats) -> Totals {
    let conflicted: HashSet<&GitPath> = status
        .entries
        .iter()
        .filter(|entry| matches!(entry.stands, Stands::Conflicted(_)))
        .map(|entry| &entry.path)
        .collect();
    let staged_lines = by_path(staged, &conflicted);
    let tree_lines = by_path(tree, &conflicted);
    let mut totals = Totals {
        files: status.entries.len(),
        is_short: status.cut || staged.cut || tree.cut,
        ..Totals::default()
    };
    for entry in &status.entries {
        let sides = [
            lines_of(&staged_lines, entry, entry.stands.staged()),
            lines_of(&tree_lines, entry, entry.stands.changed()),
        ];
        for (added, removed) in sides.into_iter().flatten() {
            totals.added = totals.added.saturating_add(added);
            totals.removed = totals.removed.saturating_add(removed);
        }
    }
    totals
}

// git gives one row a path, but for a file in conflict: in the tree it
// gives two (the unmerged pair as `0 0`, then the tree against its side).
// Such a file has no count, so its rows are passed over.
fn by_path<'a>(stats: &'a Stats, conflicted: &HashSet<&GitPath>) -> HashMap<&'a GitPath, &'a Stat> {
    let mut counts = HashMap::new();
    for stat in &stats.stats {
        if conflicted.contains(&stat.path) {
            continue;
        }
        if counts.contains_key(&stat.path) {
            log::warn!("git counted the lines of one file twice: the first count is kept");
        } else {
            counts.insert(&stat.path, stat);
        }
    }
    counts
}

// None where git listed a change on this side and counted another: one
// that pairs the file with another path than the list does, or with none.
// The tree changed between the two questions, or the repository's config
// has the two find renames differently (`status.renameLimit` and
// `diff.renameLimit`), and the number would not be of what is listed.
fn lines_of(
    counts: &HashMap<&GitPath, &Stat>,
    entry: &Entry,
    letter: Option<Letter>,
) -> Option<(usize, usize)> {
    let stat = counts.get(&entry.path)?;
    let listed_from = match letter? {
        Letter::Renamed | Letter::Copied => entry.from.as_ref(),
        Letter::Modified | Letter::TypeChanged | Letter::Added | Letter::Deleted => None,
    };
    if stat.from.as_ref() != listed_from {
        log::debug!("git counted a file as renamed from another path than it listed it by");
        return None;
    }
    match stat.lines {
        Lines::Text { added, removed } => Some((added, removed)),
        Lines::Binary => None,
    }
}
