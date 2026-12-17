//! Carrying blocks through a width change: fingerprint each block by
//! its logical lines before the reflow, find it again after.
//!
//! A block is found again by its header's first line, and that can
//! be another block's: a prompt of two lines starts the same in one
//! folder, and the oldest header can leave the scrollback as the
//! lines grow taller. Where the block lands stands; what it ran goes
//! with it only when the place found is certainly its own (see
//! [`SpanFingerprint::ran`]). A block put on the wrong rows leaves
//! its own rows with no block, and no fingerprint speaks for them
//! at the next change: so the place is checked by the block's whole
//! text, not by its header alone. The text is hashed just before
//! the reflow and checked just after it, never kept across output.
//!
//! Still open: rows with no block whose first lines are, line for
//! line, a block's whole text while they ran something else (a
//! command that prints a block as it was drawn). The cost: the same
//! command with other output, found one place off, keeps nothing;
//! and every kept block's text is read twice at each change of
//! width. On a full scrollback of 10,000 lines (920 blocks, a release
//! build, 80 to 120 columns), the fingerprints and the finding take
//! 4.9 ms with the hash and 1.8 ms without; the whole change of
//! width, 6.7 ms and 3.5 ms.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use alacritty_terminal::term::cell::Flags;

use super::{Dimensions, Span, TerminalState, num};
use crate::spans::{Entry, Ran};

/// What a block looks like independent of row numbers — captured
/// before a column reflow, re-located after. Reflow preserves LOGICAL
/// lines (text between hard newlines) exactly; only the wrapping
/// changes, so header text + logical-line counts identify a block on
/// both sides of the resize.
pub(super) struct SpanFingerprint {
    /// Trimmed text of each logical line of the header (prompt and
    /// echo); the first is never empty.
    header: Vec<String>,
    /// Logical lines in the whole block (closed spans only).
    total_lines: Option<usize>,
    /// Where the prompt ends and the command echo begins: see
    /// [`TerminalState::echo_place`].
    echo: Option<(usize, usize)>,
    exit_code: Option<i32>,
    started_at: Option<std::time::Instant>,
    duration: Option<std::time::Duration>,
    /// This block held the block-selection highlight.
    selected: bool,
    /// What the block ran. It goes where the block is found only
    /// when the place is certainly the block's: its whole text is
    /// there ([`SpanFingerprint::text`]), and no other block in the
    /// change has its header and ran something else. In any doubt
    /// the block keeps no line (`NotKept`): a line on the wrong block
    /// is worse than none.
    ran: Ran,
    /// For a block with something to carry, a hash of its text
    /// ([`TerminalState::text_hash`]). `Nothing` is carried too: it
    /// says which block "Re-run block" passes over.
    text: Option<u64>,
}

/// For each fingerprint, whether another has the same whole header
/// and ran something else: then which of them a place found is
/// cannot say which ran what.
fn doubtful(fingerprints: &[SpanFingerprint]) -> Vec<bool> {
    let mut seen: HashMap<&[String], (&Ran, bool)> = HashMap::new();
    for fp in fingerprints {
        seen.entry(&fp.header)
            .and_modify(|(ran, mixed)| *mixed |= **ran != fp.ran)
            .or_insert((&fp.ran, false));
    }
    fingerprints
        .iter()
        .map(|fp| {
            let Some((_, mixed)) = seen.get(fp.header.as_slice()) else {
                log::error!("a block's header was not counted; its line is not kept");
                return true;
            };
            *mixed
        })
        .collect()
}

impl TerminalState {
    /// The flags of the last cell of grid `line`: they say whether
    /// the row runs on into the next, and whether its last cell was
    /// left empty by a wide character.
    fn last_cell_flags(&self, line: i64) -> Flags {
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
    pub(super) fn row_wraps(&self, line: i64) -> bool {
        self.last_cell_flags(line).contains(Flags::WRAPLINE)
    }

    /// How many cells of grid `line` hold its text: all of them, but
    /// for the last when a wide character did not fit there and went
    /// to the next row. That cell is not there at another width.
    fn row_cells(&self, line: i64) -> usize {
        let spare = self
            .last_cell_flags(line)
            .contains(Flags::LEADING_WIDE_CHAR_SPACER);
        self.cols - usize::from(spare)
    }

    /// Text of the logical line starting at grid `line` (joined across
    /// soft wraps, trailing blanks trimmed). The cell a wide character
    /// left empty at a row's edge, when it went to the next row, is
    /// not text: at another width it is not there, or is elsewhere.
    pub(super) fn logical_line_text(&self, line: i64) -> String {
        let mut text = String::new();
        self.read_logical_line(line, &mut text);
        text
    }

    /// [`Self::logical_line_text`] into `text`, which is emptied
    /// first: a caller that reads many lines needs one buffer. The
    /// grid line one past the end of the line read.
    fn read_logical_line(&self, line: i64, text: &mut String) -> i64 {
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
    fn logical_lines(&self, line: i64, n: usize) -> Vec<String> {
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
    fn text_hash(&self, from: i64, lines: Option<usize>) -> u64 {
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
    pub(super) fn logical_line_end(&self, line: i64) -> i64 {
        let bottom = num::i64_from_usize(self.rows);
        let mut l = line;
        while l + 1 < bottom && self.row_wraps(l) {
            l += 1;
        }
        l + 1
    }

    /// Count logical-line starts in grid lines `[from, to)`.
    pub(super) fn count_logical_lines(&self, from: i64, to: i64) -> usize {
        let mut count = 0;
        let mut l = from;
        while l < to {
            count += 1;
            l = self.logical_line_end(l);
        }
        count
    }

    /// Grid line after skipping `n` logical lines from `line`.
    pub(super) fn advance_logical_lines(&self, line: i64, n: usize) -> i64 {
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
    fn echo_place(&self, start: i64, end_line: i64, col: usize) -> (usize, usize) {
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
    pub(super) fn place_in_line(&self, line: i64, cells: usize) -> (i64, usize) {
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

    pub(super) fn capture_span_fingerprints(&self) -> Vec<SpanFingerprint> {
        let history = self.term.grid().history_size();
        let top = -(num::i64_from_usize(history));
        let bottom = num::i64_from_usize(self.rows);
        let mut out = Vec::new();
        let mut below_screen = 0usize;
        for Entry { span, ran } in self.tracker.entries() {
            if span.at_prompt() {
                continue; // zle re-marks the live prompt on SIGWINCH
            }
            let start = self.tracker.line(history, span.prompt_start);
            if start < top {
                continue; // header already pruned from scrollback
            }
            // No block starts under the screen. One that claims to
            // has no row to read, and is not carried over. (Counted
            // and said once: this runs for every block.)
            if start >= bottom {
                below_screen += 1;
                continue;
            }
            if self.logical_line_text(start).is_empty() {
                continue;
            }
            let header_end = self.tracker.line(history, span.header_end());
            let header_lines = self.count_logical_lines(start, header_end).max(1);
            let total_lines = span.end.map(|end| {
                let end_line = self
                    .tracker
                    .line(history, end)
                    .min(num::i64_from_usize(self.rows));
                self.count_logical_lines(start, end_line).max(1)
            });
            let text = (*ran != Ran::NotKept).then(|| self.text_hash(start, total_lines));
            let echo = span
                .prompt_end
                .map(|(row, col)| self.echo_place(start, self.tracker.line(history, row), col));
            out.push(SpanFingerprint {
                header: self.logical_lines(start, header_lines),
                total_lines,
                echo,
                exit_code: span.exit_code,
                started_at: span.started_at,
                duration: span.duration,
                selected: self.selected_block == Some(span.prompt_start),
                ran: ran.clone(),
                text,
            });
        }
        if below_screen > 0 {
            log::error!(
                "{below_screen} blocks start below the screen's {bottom} rows (scrollback {history}); they are not carried through the change of width"
            );
        }
        out
    }

    /// Walk the reflowed buffer top-to-bottom re-locating each
    /// fingerprinted header in order, and rebuild the span list at the
    /// new rows. Unfound blocks (pruned) are dropped; the block
    /// selection follows its block; what a block ran follows it only
    /// to a place certainly its own.
    pub(super) fn reanchor_spans(&mut self, fingerprints: Vec<SpanFingerprint>) {
        let doubtful = doubtful(&fingerprints);
        let history = self.term.grid().history_size();
        let top = -(num::i64_from_usize(history));
        let bottom = num::i64_from_usize(self.rows);
        let mut new_spans: Vec<Entry> = Vec::new();
        let mut selected = None;
        let mut search_from = top;
        for (fp, doubtful) in fingerprints.into_iter().zip(doubtful) {
            let mut found = None;
            let mut l = search_from;
            while l < bottom {
                if fp.header.first() == Some(&self.logical_line_text(l)) {
                    found = Some(l);
                    break;
                }
                l = self.logical_line_end(l);
            }
            let Some(start) = found else { continue };
            let after_header = self.advance_logical_lines(start, fp.header.len());
            let end_line = fp.total_lines.map(|n| self.advance_logical_lines(start, n));
            let prompt_start = self.tracker.abs(history, num::i32_from_i64(start));
            let prompt_end = fp.echo.map(|(lines_before, cells)| {
                let line = self.advance_logical_lines(start, lines_before);
                let (row, col) = self.place_in_line(line, cells);
                (self.tracker.abs(history, num::i32_from_i64(row)), col)
            });
            let span = Span {
                prompt_start,
                prompt_end,
                output_start: Some(self.tracker.abs(history, num::i32_from_i64(after_header))),
                end: end_line.map(|e| self.tracker.abs(history, num::i32_from_i64(e))),
                exit_code: fp.exit_code,
                started_at: fp.started_at,
                duration: fp.duration,
            };
            if fp.selected {
                selected = Some(prompt_start);
            }
            search_from = end_line.unwrap_or(after_header);
            let certain = !doubtful
                && self.logical_lines(start, fp.header.len()) == fp.header
                && fp
                    .text
                    .is_some_and(|text| self.text_hash(start, fp.total_lines) == text);
            let ran = if certain { fp.ran } else { Ran::NotKept };
            new_spans.push(Entry { span, ran });
        }
        self.tracker.replace_spans(new_spans);
        self.selected_block = selected;
    }
}
