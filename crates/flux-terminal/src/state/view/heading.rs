//! The headings of the blocks in view. A shell set up by Flux draws
//! no prompt: it prints a blank row, then marks a prompt that ends
//! where it starts. Flux says on that blank row where the command ran
//! and how it went; the renderer draws it as UI.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Line;
use flux_types::{Heading, num};

use super::decorate::format_duration;
use crate::spans::{AbsRow, Entry, Ran, Span};
use crate::state::TerminalState;

impl TerminalState {
    /// The live prompt's rows `(start, end)`, hidden while it waits:
    /// with the blank row of its heading above it when Flux heads it,
    /// so the output runs down to the input bar. A heading row with
    /// something on it (output that ended with no newline, under a
    /// shell that does not move past it) is output, and shows.
    pub(super) fn hidden_prompt(&self) -> Option<(AbsRow, AbsRow)> {
        let (start, end) = self.tracker.live_prompt()?;
        let headed = self
            .tracker
            .spans()
            .next_back()
            .is_some_and(Span::heads_itself);
        let top = if headed && self.row_is_blank(start - 1) {
            start - 1
        } else {
            start
        };
        Some((top, end))
    }

    /// Whether absolute row `row` holds nothing but blanks.
    pub(in crate::state) fn row_is_blank(&self, row: AbsRow) -> bool {
        let grid = self.term.grid();
        let line = self.tracker.line(grid.history_size(), row);
        let in_grid = -num::i64_from_usize(grid.history_size())..num::i64_from_usize(self.rows);
        if !in_grid.contains(&line) {
            return false;
        }
        grid[Line(num::i32_from_i64(line))]
            .into_iter()
            .all(|cell| matches!(cell.c, ' ' | '\0'))
    }

    /// The headings of the blocks whose heading row is in the view,
    /// which starts at absolute row `lo`. The live prompt has none.
    pub(super) fn headings(&self, lo: AbsRow) -> Vec<Heading> {
        let hi = lo + num::i64_from_usize(self.rows);
        self.tracker
            .entries()
            .filter(|entry| !entry.span.at_prompt() && entry.span.heads_itself())
            .filter_map(|entry| {
                let row = entry.span.prompt_start - 1;
                (lo..hi)
                    .contains(&row)
                    .then(|| heading(entry, num::usize_from_i64(row - lo)))
            })
            .collect()
    }
}

/// What `entry`'s heading on grid row `row` says: the folder it ran
/// in and what git said of it then, if known, how long it took and
/// how it failed.
pub(super) fn heading(entry: &Entry, row: usize) -> Heading {
    let (folder, git) = match &entry.ran {
        Ran::Kept { folder, git, .. } => (
            folder.as_ref().map(|folder| folder.display().to_string()),
            git.as_ref(),
        ),
        Ran::Nothing | Ran::NotKept | Ran::TooLong => (None, None),
    };
    Heading {
        row,
        folder,
        branch: git.and_then(|git| git.branch.clone()),
        changes: git.and_then(|git| git.changes.clone()),
        time: entry.span.duration.map(format_duration),
        failed: entry.span.exit_code.filter(|code| *code != 0),
    }
}
