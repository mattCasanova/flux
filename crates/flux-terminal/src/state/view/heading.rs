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

/// Whether `span`'s shell drew no prompt of its own (its prompt ends
/// where it starts, at the row's first column), so Flux heads it on
/// the row above.
pub(super) fn heads_itself(span: &Span) -> bool {
    span.prompt_end == Some((span.prompt_start, 0)) && span.prompt_start > 0
}

/// The first row of `span`'s header: its heading's, when Flux heads
/// it.
pub(super) fn header_top(span: &Span) -> AbsRow {
    span.prompt_start - AbsRow::from(heads_itself(span))
}

impl TerminalState {
    /// The live prompt's rows `(start, end)`, hidden while it waits:
    /// with the blank row of its heading above it when Flux heads it,
    /// so the output runs down to the input bar. A heading row with
    /// something on it (output that ended with no newline, under a
    /// shell that does not move past it) is output, and shows.
    pub(super) fn hidden_prompt(&self) -> Option<(AbsRow, AbsRow)> {
        let (start, end) = self.tracker.live_prompt()?;
        let headed = self.tracker.spans().next_back().is_some_and(heads_itself);
        let top = if headed && self.row_is_blank(start - 1) {
            start - 1
        } else {
            start
        };
        Some((top, end))
    }

    /// Whether absolute row `row` holds nothing but blanks.
    fn row_is_blank(&self, row: AbsRow) -> bool {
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
            .filter(|entry| !entry.span.at_prompt() && heads_itself(&entry.span))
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
/// in, if known, how long it took and how it failed.
pub(super) fn heading(entry: &Entry, row: usize) -> Heading {
    let folder = match &entry.ran {
        Ran::Kept {
            folder: Some(folder),
            ..
        } => Some(folder.display().to_string()),
        Ran::Kept { folder: None, .. } | Ran::Nothing | Ran::NotKept | Ran::TooLong => None,
    };
    Heading {
        row,
        folder,
        branch: None,
        changes: None,
        time: entry.span.duration.map(format_duration),
        failed: entry.span.exit_code.filter(|code| *code != 0),
    }
}
