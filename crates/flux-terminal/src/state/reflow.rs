//! Carrying blocks through a change of width. Before the reflow each
//! block is fingerprinted: its header, its length in logical lines,
//! a hash of its text, and its place, counted in logical lines from
//! the cursor's. After it, each is put back at that count from the
//! cursor's line, found again by the count the change keeps, and
//! only if it reads there as it did ([`count`] says why the count
//! holds, and what becomes of a block that does not read so). No
//! block is searched for by its text: a search is fooled by text (a
//! prompt of two lines starts the same in one folder; a command can
//! print a prompt's first line), and one block found on the wrong
//! rows pushes every later one along.
//!
//! A block placed keeps its exit code, duration and selection; one
//! not placed is lost whole, never put on other rows. It keeps its
//! line too, unless another block in the change has its whole header
//! and ran something else ([`doubtful`]). The text is hashed just
//! before the reflow and checked just after it, never kept across
//! output.
//!
//! The cost: every block's text is read twice at each change of
//! width, and every cell's marks once. On a full scrollback of 10,000
//! lines (920 blocks, a release build), the read takes 3.0 ms at 80
//! columns and 4.0 ms at 120; the whole change of width, 7.9 ms from
//! 80 to 120 columns and 9.2 ms back.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use alacritty_terminal::term::cell::Flags;

use super::{Dimensions, Span, TerminalState, num};
use crate::spans::{Entry, Ran};
use count::{CursorLine, Losses, Lost, Place};

mod count;
mod program;

pub(super) use program::WidthUnderAProgram;

/// The blocks as read before a change of width, where the cursor's
/// logical line was among the grid's then (none when it was not
/// found: no block has a place), and the blocks the read itself lost;
/// after a wider screen, whether it split the cursor's line.
pub(super) struct BlocksRead {
    pub(super) blocks: Vec<SpanFingerprint>,
    cursor: Option<CursorLine>,
    losses: Losses,
    cursor_line_split: bool,
}

impl BlocksRead {
    /// No block read.
    pub(super) fn none() -> Self {
        Self {
            blocks: Vec::new(),
            cursor: None,
            losses: Losses::default(),
            cursor_line_split: false,
        }
    }
}

/// How the cursor's logical line is found again after a change of
/// width: by the count of lines the change keeps ([`count`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FoundBy {
    /// As many lines from the grid's top as before: a wider screen,
    /// before its history is settled.
    Top,
    /// As many lines from the grid's bottom as before: a narrower.
    Bottom,
    /// The main screen's own cursor: after a full-screen program.
    Cursor,
}

/// What a block looks like independent of row numbers, and where it
/// is by count: captured before a column reflow, placed after.
/// Reflow keeps each logical line's text (but for a wide character's
/// spacer, which the read passes over); only the wrapping changes.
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
    /// What the block ran, kept where it is placed unless another
    /// block in the change has its header and ran something else.
    /// In that doubt it keeps no line (`NotKept`): a line on the
    /// wrong block is worse than none. `Nothing` is carried too: it
    /// says which block "Re-run block" passes over.
    ran: Ran,
    /// Its place by count, and the text it must read as there; none
    /// when it started inside a logical line.
    place: Option<Place>,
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

    /// How many logical lines a block's `part` from grid `start` to
    /// `end` holds: one at least. A part that ends where it starts
    /// (output on the prompt's line, as a program run from the line
    /// editor leaves it) is read as that one line, and that is said.
    fn lines_of_part(&self, start: i64, end: i64, part: &str) -> usize {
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

    /// Reads the blocks before a change of width on the main screen,
    /// once stray wrap marks are off the grid ([`count`]).
    pub(super) fn capture_span_fingerprints(&mut self) -> BlocksRead {
        self.clear_stray_wraps();
        let history = self.term.grid().history_size();
        let top = -(num::i64_from_usize(history));
        let lines = self.line_starts(FoundBy::Cursor, None);
        let mut out = Vec::new();
        let mut losses = Losses::default();
        for Entry { span, ran } in self.tracker.entries() {
            if span.at_prompt() {
                continue; // zle re-marks the live prompt on SIGWINCH
            }
            let start = self.tracker.line(history, span.prompt_start);
            let header_end = self.tracker.line(history, span.header_end());
            if let Some(lost) = self.unread(start, header_end, top) {
                losses.add(lost);
                continue;
            }
            let header_lines = self.lines_of_part(start, header_end, "header");
            let total_lines = span.end.map(|end| {
                let end_line = self
                    .tracker
                    .line(history, end)
                    .min(num::i64_from_usize(self.rows));
                self.lines_of_part(start, end_line, "whole")
            });
            let place = lines
                .as_ref()
                .and_then(|lines| self.count_place(lines, start, total_lines));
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
                place,
            });
        }
        BlocksRead {
            blocks: out,
            cursor: lines.as_ref().map(count::LineStarts::cursor_line),
            losses,
            cursor_line_split: false,
        }
    }

    /// Why a block that starts at grid line `start`, its header ending
    /// before `header_end`, cannot be read before a change of width, if
    /// it cannot: its header pruned from the scrollback, or cut with the
    /// rows under the cursor by fewer rows (made first in this change);
    /// or its first line blank.
    fn unread(&self, start: i64, header_end: i64, top: i64) -> Option<Lost> {
        let bottom = num::i64_from_usize(self.rows);
        if !(top..bottom).contains(&start) || header_end > bottom {
            Some(Lost::PastTheGrid)
        } else if self.logical_line_text(start).is_empty() {
            Some(Lost::Erased)
        } else {
            None
        }
    }

    /// A change of width on the main screen, whose count of lines is
    /// kept as `by` says: from the top when wider, from the bottom
    /// when narrower. The rows first, on their own, as alacritty
    /// makes them inside one call (and two calls leave the terminal
    /// as one does): they move no logical line, so the count the
    /// width's change keeps is all there is to follow. Then the
    /// blocks are read, the width changed, and the history settled
    /// once, as after one call. On a wider screen the cursor's line
    /// is found from the top before that settling, which throws
    /// lines away there, and kept as a count from the bottom, which
    /// it cannot move.
    pub(super) fn change_width(&mut self, cols: usize, rows: usize, by: FoundBy) {
        if rows != self.rows {
            self.set_size(self.cols, rows);
        }
        let mut read = self.capture_span_fingerprints();
        self.set_size(cols, rows);
        if by == FoundBy::Top {
            self.count_from_the_top(&mut read);
        }
        self.settle_history();
        self.view_floor = self.screen_top();
        self.reanchor_spans(read, FoundBy::Bottom);
    }

    /// After a wider screen, before its history is settled: the
    /// cursor's line found as many lines from the top as `read` saw
    /// it, and kept as a count from the bottom, which the settling
    /// does not move; and whether the cursor has left it, splitting
    /// it ([`count`]).
    fn count_from_the_top(&self, read: &mut BlocksRead) {
        let lines = read
            .cursor
            .and_then(|before| self.line_starts(FoundBy::Top, Some(before)));
        read.cursor_line_split = lines
            .as_ref()
            .is_some_and(|lines| self.cursor_left_its_line(lines));
        if read.cursor_line_split {
            log::debug!("a wider screen split the cursor's line: no block under it is placed");
        }
        read.cursor = lines.map(|lines| lines.cursor_line());
    }

    /// Put each fingerprinted block back at its count from the
    /// cursor's line, found again as `by` says, if it reads there as
    /// it did, and rebuild the span list at the new rows. A block not
    /// placed is dropped whole; the block selection follows its
    /// block; what a block ran follows it unless [`doubtful`].
    pub(super) fn reanchor_spans(&mut self, read: BlocksRead, by: FoundBy) {
        let BlocksRead {
            blocks: fingerprints,
            cursor,
            mut losses,
            cursor_line_split,
        } = read;
        let doubtful = doubtful(&fingerprints);
        let history = self.term.grid().history_size();
        let mut new_spans: Vec<Entry> = Vec::new();
        let mut selected = None;
        let Some(mut lines) = self.line_starts(by, cursor) else {
            // Said in `line_starts`; no block can be placed.
            for _ in &fingerprints {
                losses.add(Lost::NoOffset);
            }
            losses.log();
            self.tracker.replace_spans(new_spans);
            self.selected_block = None;
            return;
        };
        if cursor_line_split {
            lines.refuse_under_the_cursor();
        }
        for (fp, doubtful) in fingerprints.into_iter().zip(doubtful) {
            let start = match self.place_of(&fp, &lines) {
                Ok(start) => start,
                Err(lost) => {
                    losses.add(lost);
                    continue;
                }
            };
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
            let ran = if doubtful { Ran::NotKept } else { fp.ran };
            new_spans.push(Entry { span, ran });
        }
        losses.log();
        self.tracker.replace_spans(new_spans);
        self.selected_block = selected;
    }
}
