//! A repository's changes as the page shows them: its root, its
//! branch, each file with the lines it gained and lost, and the sums.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::AskError;
use super::ask::Git;
use super::calls::Side;
use super::numstat::{self, Lines, Stat};
use super::path::GitPath;
use super::status::{Entry, Head};

/// What has changed in one repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Changes {
    pub(crate) root: PathBuf,
    pub(crate) head: Head,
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
    /// What is staged, in lines; `None` when nothing is staged, and
    /// for a file in conflict.
    pub(crate) staged: Option<Lines>,
    /// What is changed in the tree and not staged, in lines; `None`
    /// when nothing is, and for a file git does not track or one in
    /// conflict (git counts neither).
    pub(crate) changed: Option<Lines>,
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
    pub(crate) fn changes(&self, root: &Path) -> Result<Changes, AskError> {
        let filters = self.repository_filters(root)?;
        let status = self.status_with(root, &filters)?;
        let staged = self.numstat(root, Side::Staged, &filters)?;
        let tree = self.numstat(root, Side::Tree, &filters)?;
        let head = status.head.ok_or(AskError::NoBranch)?;
        let staged_lines = by_path(&staged);
        let tree_lines = by_path(&tree);
        let files: Vec<File> = status
            .entries
            .into_iter()
            .map(|entry| File {
                staged: lines_of(&staged_lines, &entry, entry.stands.staged().is_some()),
                changed: lines_of(&tree_lines, &entry, entry.stands.changed().is_some()),
                entry,
            })
            .collect();
        Ok(Changes {
            root: root.to_path_buf(),
            head,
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

fn by_path(stats: &numstat::Stats) -> HashMap<&GitPath, Lines> {
    stats
        .stats
        .iter()
        .map(|stat: &Stat| (&stat.path, stat.lines))
        .collect()
}

/// The count for `entry`, when it has a change on that side.
fn lines_of(counts: &HashMap<&GitPath, Lines>, entry: &Entry, has_side: bool) -> Option<Lines> {
    if !has_side {
        return None;
    }
    let found = counts.get(&entry.path).copied();
    if found.is_none() {
        // The tree changed between the two questions.
        log::debug!(
            "changes: git counted no lines for {}, which it listed",
            entry.path.shown()
        );
    }
    found
}

fn totals(files: &[File]) -> Totals {
    let mut totals = Totals {
        files: files.len(),
        ..Totals::default()
    };
    for lines in files
        .iter()
        .flat_map(|file| [file.staged, file.changed])
        .flatten()
    {
        match lines {
            Lines::Text { added, removed } => {
                totals.added += added;
                totals.removed += removed;
            }
            Lines::Binary => {}
        }
    }
    totals
}
