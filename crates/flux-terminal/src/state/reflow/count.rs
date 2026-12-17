//! Where a block is after a change of width: counted in logical
//! lines from the cursor's, never searched for by its text.
//!
//! alacritty's reflow joins and splits rows only inside a logical
//! line. So the number of logical lines between a block's first and
//! the cursor's line is the same after the change as before, unless
//! the oldest rows are thrown away or rows under the cursor are cut.
//! The cursor itself is not always left on its line, so its line is
//! found again by the count the change keeps ([`FoundBy`]):
//!
//! - A narrower screen keeps every logical line but those thrown
//!   away at the top: the cursor's line is as many lines from the
//!   grid's bottom as before. The cursor may not be: alacritty moves
//!   it up a row for each row made under it, and stops it at the
//!   screen's top (a program that moved it up, text under it).
//! - A wider screen joins rows, so the history only shrinks and no
//!   line is thrown away at the top: the cursor's line is as many
//!   lines from the top as before. The cursor may not be: in a
//!   wrapped line with text after it, or past the text of its row,
//!   alacritty leaves it on a blank row of its own, and the lines
//!   under it move down.
//! - A change of rows moves no line: it is made first, on its own,
//!   and the blocks read after it (`TerminalState::resize`).
//! - After a full-screen program the width may have changed more
//!   than once, and the main screen could not be read between: its
//!   own cursor is taken, which sits at the start of a blank line
//!   after the command's echo, where neither case arises.
//!
//! Each block captured has one outcome. One not placed is lost
//! whole: no span, no exit code, no line, never another's rows.
//!
//! - **Placed**: its count is on the grid and it reads there as it
//!   did (its first line, its whole header, its text's hash).
//! - **Past the grid** (debug): its count is above the grid's top
//!   (its header left the scrollback in this change) or below its
//!   end (the rows it was on were cut).
//! - **No offset** (debug): it started inside a logical line, as
//!   after zsh's mark for output with no final newline, so it has no
//!   count to be found by. It alone is lost.
//! - **Cut at the top** (debug): its count is the grid's top line and
//!   it does not read as it did there: the head rows of that wrapped
//!   line were thrown away, the tail left.
//! - **Cut below the cursor** (debug): its count is under the
//!   cursor's line and it does not read as it did: a wider screen can
//!   delete rows at the grid's foot under the cursor (alacritty's
//!   `grow_columns`).
//! - **Mismatch** (error): it does not read as it did anywhere else.
//!   The count is wrong.
//!
//! A block that holds the cursor's line (a running command) is
//! hashed down to the line above it and no further, before and after
//! alike: a wider screen can split the cursor's line, and deletes
//! rows under it.

use super::super::{Dimensions, TerminalState, num};
use super::{FoundBy, SpanFingerprint};

/// Where the cursor's logical line was among the grid's when the
/// blocks were read: its index from the top, and how many there were.
#[derive(Debug, Clone, Copy)]
pub(super) struct CursorLine {
    index: usize,
    lines: usize,
}

/// Where each logical line of the grid starts, top to bottom, and
/// which of them holds the cursor.
pub(super) struct LineStarts {
    starts: Vec<i64>,
    cursor: usize,
}

/// A block's place by count, with what it must read as there.
pub(super) struct Place {
    /// Logical lines from the block's first to the cursor's;
    /// negative for a block under the cursor's line.
    offset: i64,
    /// How many of the block's logical lines its hash reads; none
    /// for every one to the screen's bottom.
    hashed: Option<usize>,
    /// A hash of that text ([`TerminalState::text_hash`]).
    text: u64,
}

/// Why a block captured before a change of width is not placed after
/// it (the module head says when each comes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lost {
    PastTheGrid,
    NoOffset,
    CutAtTheTop,
    CutBelowTheCursor,
    Mismatch,
}

/// How many blocks one change of width lost, by why.
#[derive(Debug, Default)]
pub(super) struct Losses {
    past_the_grid: usize,
    no_offset: usize,
    cut_at_the_top: usize,
    cut_below_the_cursor: usize,
    mismatch: usize,
}

impl Losses {
    pub(super) const fn add(&mut self, lost: Lost) {
        let count = match lost {
            Lost::PastTheGrid => &mut self.past_the_grid,
            Lost::NoOffset => &mut self.no_offset,
            Lost::CutAtTheTop => &mut self.cut_at_the_top,
            Lost::CutBelowTheCursor => &mut self.cut_below_the_cursor,
            Lost::Mismatch => &mut self.mismatch,
        };
        *count += 1;
    }

    /// One line at debug for all the losses of a change; each
    /// mismatch was logged at error where it was found.
    pub(super) fn log(&self) {
        let Self {
            past_the_grid,
            no_offset,
            cut_at_the_top,
            cut_below_the_cursor,
            mismatch,
        } = self;
        let lost = past_the_grid + no_offset + cut_at_the_top + cut_below_the_cursor + mismatch;
        if lost > 0 {
            log::debug!(
                "a change of width lost {lost} blocks: past the grid {past_the_grid}, no offset {no_offset}, cut at the top {cut_at_the_top}, cut below the cursor {cut_below_the_cursor}, mismatch {mismatch}"
            );
        }
    }
}

impl LineStarts {
    /// Where the cursor's line is among them.
    pub(super) const fn cursor_line(&self) -> CursorLine {
        CursorLine {
            index: self.cursor,
            lines: self.starts.len(),
        }
    }
}

impl TerminalState {
    /// Where every logical line starts, from the scrollback's top row
    /// to the screen's bottom, and which is the cursor's: found by its
    /// cursor, or from where it was `before` by the count `by` keeps.
    /// None, said, if it is not among them.
    pub(super) fn line_starts(
        &self,
        by: FoundBy,
        before: Option<CursorLine>,
    ) -> Option<LineStarts> {
        let top = -num::i64_from_usize(self.term.grid().history_size());
        let bottom = num::i64_from_usize(self.rows);
        let mut starts = Vec::new();
        let mut l = top;
        while l < bottom {
            starts.push(l);
            l = self.logical_line_end(l);
        }
        let cursor = match (by, before) {
            (FoundBy::Cursor, _) => {
                let cursor_line = self.cursor_line_start(top);
                let Ok(cursor) = starts.binary_search(&cursor_line) else {
                    log::error!(
                        "the cursor's line starts at grid line {cursor_line}, which no line read from the top starts at: no block is counted from it"
                    );
                    return None;
                };
                cursor
            }
            (FoundBy::Top, Some(before)) => before.index,
            (FoundBy::Bottom, Some(before)) => {
                let under = before.lines - before.index;
                let Some(cursor) = starts.len().checked_sub(under) else {
                    log::error!(
                        "a narrower screen holds {} logical lines, fewer than the {under} from the cursor's down before it: no block is counted from it",
                        starts.len()
                    );
                    return None;
                };
                cursor
            }
            (FoundBy::Top | FoundBy::Bottom, None) => {
                log::debug!(
                    "no line was read before the change of width (the read said why): no block is counted"
                );
                return None;
            }
        };
        if cursor >= starts.len() {
            log::error!(
                "the cursor's line, found by {by:?}, is line {cursor} of {}: no block is counted from it",
                starts.len()
            );
            return None;
        }
        Some(LineStarts { starts, cursor })
    }

    /// The grid line the cursor's logical line starts on: its row,
    /// walked up while the row above wraps onto it.
    fn cursor_line_start(&self, top: i64) -> i64 {
        let mut l = i64::from(self.term.grid().cursor.point.line.0);
        while l > top && self.row_wraps(l - 1) {
            l -= 1;
        }
        l
    }

    /// The place of a block that starts at grid line `start`, `total`
    /// logical lines long when it has ended: none when it starts
    /// inside a logical line. Its text is hashed here, to the line
    /// above the cursor's at most when it holds it.
    pub(super) fn count_place(
        &self,
        lines: &LineStarts,
        start: i64,
        total: Option<usize>,
    ) -> Option<Place> {
        let Ok(index) = lines.starts.binary_search(&start) else {
            log::debug!(
                "a block starts inside a logical line, at grid line {start}: it has no count to be found by after the change of width"
            );
            return None;
        };
        let offset = num::i64_from_usize(lines.cursor) - num::i64_from_usize(index);
        let hashed = if offset >= 0 {
            let above_cursor = num::usize_from_i64(offset);
            Some(match total {
                Some(total) => total.min(above_cursor),
                None => above_cursor,
            })
        } else {
            total
        };
        Some(Place {
            offset,
            hashed,
            text: self.text_hash(start, hashed),
        })
    }

    /// The grid line where the block of `fp` starts now, or why it
    /// has none.
    pub(super) fn place_of(&self, fp: &SpanFingerprint, lines: &LineStarts) -> Result<i64, Lost> {
        let Some(place) = &fp.place else {
            return Err(Lost::NoOffset);
        };
        let index = num::i64_from_usize(lines.cursor) - place.offset;
        if index < 0 {
            return Err(Lost::PastTheGrid);
        }
        let Some(&start) = lines.starts.get(num::usize_from_i64(index)) else {
            return Err(Lost::PastTheGrid);
        };
        if self.reads_as_before(fp, place, start) {
            return Ok(start);
        }
        if index == 0 {
            Err(Lost::CutAtTheTop)
        } else if index > num::i64_from_usize(lines.cursor) {
            Err(Lost::CutBelowTheCursor)
        } else {
            log::error!(
                "a block counted to grid line {start}, {} logical lines above the cursor's, does not read there as it did before the change of width: the count is wrong, and the block is lost with its exit code",
                place.offset
            );
            Err(Lost::Mismatch)
        }
    }

    /// Whether the block of `fp` reads at grid line `start` as it did:
    /// its first line, its whole header, its text.
    fn reads_as_before(&self, fp: &SpanFingerprint, place: &Place, start: i64) -> bool {
        fp.header.first() == Some(&self.logical_line_text(start))
            && self.logical_lines(start, fp.header.len()) == fp.header
            && self.text_hash(start, place.hashed) == place.text
    }
}
