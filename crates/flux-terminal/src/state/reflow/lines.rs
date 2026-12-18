//! Reading the grid as the shell wrote it: logical lines, which run
//! on over the rows a line wrapped onto, their text, how many there
//! are between two rows, and where a count of them, or of cells,
//! lands. A change of width rewraps the rows and keeps the lines.

use std::hash::{DefaultHasher, Hash, Hasher};

use alacritty_terminal::term::cell::Flags;

use super::super::{TerminalState, num};

impl TerminalState {
    /// The flags of the last cell of grid `line`: they say whether
    /// the row runs on into the next, and whether its last cell was
    /// left empty by a wide character.
    pub(super) fn last_cell_flags(&self, line: i64) -> Flags {
        let last_col = self.cols.saturating_sub(1);
        let Some(cell) = self
            .grid_row(line)
            .and_then(|row| row.into_iter().nth(last_col))
        else {
            log::error!(
                "the grid has no cell at line {line}, column {last_col}; the row is taken not to wrap"
            );
            return Flags::empty();
        };
        cell.flags
    }

    /// True when grid `line` continues onto the next row (soft wrap).
    pub(in crate::state) fn row_wraps(&self, line: i64) -> bool {
        self.last_cell_flags(line).contains(Flags::WRAPLINE)
    }

    /// How many cells of grid `line` hold its text: all of them, but
    /// for the last when a wide character did not fit there and went
    /// to the next row. That cell is not there at another width.
    pub(super) fn row_cells(&self, line: i64) -> usize {
        let spare = self
            .last_cell_flags(line)
            .contains(Flags::LEADING_WIDE_CHAR_SPACER);
        self.cols - usize::from(spare)
    }

    /// Text of the logical line starting at grid `line` (joined across
    /// soft wraps, trailing blanks trimmed). The cell a wide character
    /// left empty at a row's edge, when it went to the next row, is
    /// not text: at another width it is not there, or is elsewhere.
    pub(in crate::state) fn logical_line_text(&self, line: i64) -> String {
        let mut text = String::new();
        self.read_logical_line(line, &mut text);
        text
    }

    /// [`Self::logical_line_text`] into `text`, which is emptied
    /// first: a caller that reads many lines needs one buffer. The
    /// grid line one past the end of the line read.
    pub(super) fn read_logical_line(&self, line: i64, text: &mut String) -> i64 {
        let bottom = num::i64_from_usize(self.rows);
        text.clear();
        let mut l = line;
        loop {
            let Some(row) = self.grid_row(l) else {
                log::error!("the grid has no line {l}; its text is left out of the line");
                break;
            };
            text.extend(
                row.into_iter()
                    .take(self.cols)
                    .filter(|cell| !cell.flags.contains(Flags::LEADING_WIDE_CHAR_SPACER))
                    .map(|cell| cell.c)
                    .filter(|ch| *ch != '\0'),
            );
            if l + 1 >= bottom || !self.row_wraps(l) {
                break;
            }
            l += 1;
        }
        text.truncate(text.trim_end().len());
        l + 1
    }

    /// The text of up to `n` logical lines from grid `line`, fewer
    /// where the screen ends first.
    pub(in crate::state) fn logical_lines(&self, line: i64, n: usize) -> Vec<String> {
        let bottom = num::i64_from_usize(self.rows);
        let mut lines = Vec::with_capacity(n);
        let mut l = line;
        while lines.len() < n && l < bottom {
            lines.push(self.logical_line_text(l));
            l = self.logical_line_end(l);
        }
        lines
    }

    /// A hash of the text of a block that starts at grid line `from`:
    /// its `lines` logical lines when it has ended (those the screen
    /// holds), every one to the screen's bottom while it runs. Blank
    /// lines are left out: a change of width keeps the text of each
    /// logical line, but not how many blank rows lie under a running
    /// command's output.
    pub(super) fn text_hash(&self, from: i64, lines: Option<usize>) -> u64 {
        let end = match lines {
            Some(lines) => self.advance_logical_lines(from, lines),
            None => num::i64_from_usize(self.rows),
        };
        let mut hasher = DefaultHasher::new();
        let mut text = String::new();
        let mut l = from;
        while l < end {
            l = self.read_logical_line(l, &mut text);
            if !text.is_empty() {
                text.hash(&mut hasher);
            }
        }
        hasher.finish()
    }

    /// Grid line one past the end of the logical line starting at `line`.
    pub(in crate::state) fn logical_line_end(&self, line: i64) -> i64 {
        let bottom = num::i64_from_usize(self.rows);
        let mut l = line;
        while l + 1 < bottom && self.row_wraps(l) {
            l += 1;
        }
        l + 1
    }

    /// Count logical-line starts in grid lines `[from, to)`.
    pub(in crate::state) fn count_logical_lines(&self, from: i64, to: i64) -> usize {
        let mut count = 0;
        let mut l = from;
        while l < to {
            count += 1;
            l = self.logical_line_end(l);
        }
        count
    }

    /// How many logical lines a block's `part` from grid `start` to
    /// `end` holds: one at least. A part that ends where it starts
    /// (output on the prompt's line, as a program run from the line
    /// editor leaves it) is read as that one line, and that is said.
    pub(super) fn lines_of_part(&self, start: i64, end: i64, part: &str) -> usize {
        match self.count_logical_lines(start, end) {
            0 => {
                log::debug!(
                    "a block's {part} ends where it starts, at grid line {start}: it is read as that one line"
                );
                1
            }
            lines => lines,
        }
    }

    /// Grid line after skipping `n` logical lines from `line`.
    pub(in crate::state) fn advance_logical_lines(&self, line: i64, n: usize) -> i64 {
        let bottom = num::i64_from_usize(self.rows);
        let mut l = line;
        for _ in 0..n {
            if l >= bottom {
                break;
            }
            l = self.logical_line_end(l);
        }
        l.min(bottom)
    }

    /// Where a prompt ends, in a form a change of width leaves
    /// true: how many logical lines of its block lie before the line
    /// it ends on, and how many cells of text into that line it ends.
    /// `start` is the block's first grid line; the prompt ends on
    /// grid line `end_line` at column `col`.
    ///
    /// Counted from its own line and not from the block's first: a
    /// prompt of two lines has a hard newline between them, and the
    /// first line takes as many rows as its own length asks for,
    /// which is not `cols` characters a row.
    pub(super) fn echo_place(&self, start: i64, end_line: i64, col: usize) -> (usize, usize) {
        // The lines that start at or above `end_line`, less the one
        // it is on.
        let lines_before = self
            .count_logical_lines(start, end_line + 1)
            .saturating_sub(1);
        let line_start = self.advance_logical_lines(start, lines_before);
        let rows_in: usize = (line_start..end_line).map(|l| self.row_cells(l)).sum();
        (lines_before, rows_in + col)
    }

    /// The row and column that are `cells` cells of text into the
    /// logical line starting at grid `line`: [`Self::echo_place`]
    /// read back at the width there is now. A place past the line's
    /// last row is on that row, at most just past its last column.
    pub(in crate::state) fn place_in_line(&self, line: i64, cells: usize) -> (i64, usize) {
        let bottom = num::i64_from_usize(self.rows);
        let (mut row, mut left) = (line, cells);
        // At most a row for each row of the screen below `line`.
        for _ in line..bottom - 1 {
            let here = self.row_cells(row);
            if left < here || !self.row_wraps(row) {
                break;
            }
            left -= here;
            row += 1;
        }
        (row, left.min(self.cols))
    }
}
