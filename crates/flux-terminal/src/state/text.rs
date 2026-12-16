//! The text on the live screen, read for an accessibility client: no
//! colors, no links, no blocks drawn over it.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::cell::Flags;

use super::{Cell, TerminalState, num};

/// The text on the live screen, and where the next character typed
/// goes in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenText {
    /// The rows of the live screen, top to bottom: where the program
    /// writes and a key lands, whatever the user has scrolled to. A
    /// row that runs on into the next (a long line the terminal
    /// wrapped) is one line with it. Trailing blanks are cut, but not
    /// those before the cursor.
    pub lines: Vec<String>,
    /// Where the next character typed goes: its line, and how many
    /// characters come before it on that line.
    pub cursor: (usize, usize),
}

impl TerminalState {
    /// The text on the live screen and the cursor in it, from the
    /// grid itself. Cheaper than [`Self::grid_snapshot`]: no colors,
    /// links or block marks are worked out, and nothing is moved.
    ///
    /// The second half of a wide character is left out, and hidden
    /// text (SGR 8) reads as blanks. While a full-screen program is
    /// up it is its screen that is read. Rows of history are not
    /// read, whether scrolled to or pulled in above a short screen
    /// where the view is drawn.
    #[must_use]
    pub fn screen_text(&self) -> ScreenText {
        let grid = self.term.grid();
        let rows = grid.screen_lines();
        let cursor_line = i64::from(grid.cursor.point.line.0);
        let column = self.insertion_column();
        let mut lines = Vec::new();
        let mut caret = None;
        let mut line = String::new();
        for row in 0..rows {
            let at = num::i64_from_usize(row);
            let caret_col = (at == cursor_line).then_some(column);
            // The last row ends its line: what it ran on into has
            // been pushed off the screen.
            let runs_on = row + 1 < rows && self.row_wraps(at);
            if let Some(before) = self.read_row(at, caret_col, runs_on, &mut line) {
                caret = Some((lines.len(), before));
            }
            if !runs_on {
                lines.push(std::mem::take(&mut line));
            }
        }
        let Some(cursor) = caret else {
            log::error!(
                "the cursor's line {cursor_line} is not on the screen of {rows} lines; the caret is put at the start"
            );
            return ScreenText {
                lines,
                cursor: (0, 0),
            };
        };
        ScreenText { lines, cursor }
    }

    /// Add the text of the row at grid `line` to `out`. Its trailing
    /// blanks are cut, unless it `runs_on` into the next row or the
    /// caret stands past them. When the caret is on the row, before
    /// the cell at `caret_col` (or past the last cell), the count of
    /// characters of `out` before it.
    fn read_row(
        &self,
        line: i64,
        caret_col: Option<usize>,
        runs_on: bool,
        out: &mut String,
    ) -> Option<usize> {
        let Some(row) = self.grid_row(line) else {
            log::error!("the grid has no line {line} on screen; it reads as empty");
            return None;
        };
        // How much of `out` is kept: what came before this row, then
        // up to the last cell that shows something, or the caret if
        // it is further on.
        let mut kept = out.len();
        let mut before = None;
        for (col, cell) in row.into_iter().take(self.cols).enumerate() {
            if caret_col == Some(col) {
                before = Some(out.chars().count());
                kept = out.len();
            }
            if push_cell(cell, out) {
                kept = out.len();
            }
        }
        // A character has just filled the row: the caret is after it
        // (after a wide one's spacer, which adds nothing).
        if caret_col == Some(self.cols) {
            before = Some(out.chars().count());
            kept = out.len();
        }
        if !runs_on {
            out.truncate(kept);
        }
        before
    }
}

/// Add the text of `cell` to `out`: nothing for the second half of a
/// wide character (or the cell a wide character left empty at the end
/// of a row), a blank for hidden text. Whether the cell shows
/// something other than a blank.
fn push_cell(cell: &Cell, out: &mut String) -> bool {
    let spacer = cell.flags.contains(Flags::WIDE_CHAR_SPACER);
    if spacer || cell.flags.contains(Flags::LEADING_WIDE_CHAR_SPACER) {
        return false;
    }
    if cell.flags.contains(Flags::HIDDEN) {
        out.push(' ');
        return false;
    }
    out.push(cell.c);
    if let Some(more) = cell.zerowidth() {
        out.extend(more);
    }
    !cell.c.is_whitespace()
}
