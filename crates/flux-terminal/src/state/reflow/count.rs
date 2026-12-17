//! Where a block is after a change of width: counted in logical
//! lines from the cursor's, never searched for by its text.
//!
//! alacritty's reflow joins and splits rows only inside a logical
//! line. So the number of logical lines between a block's first and
//! the cursor's line is the same after the change as before, unless
//! the oldest rows are thrown away or rows under the cursor are cut.
//! But for stray marks. alacritty's reflow can leave a row's wrap
//! mark, or the spacer that says a wide character went on to the
//! next row, short of the row's last cell: a narrower screen does so
//! with a line cut short at the grid's foot (rows cut under the
//! cursor), a wider one at the cursor's row. Every reader of the grid
//! takes a row to wrap by its last cell only, but alacritty's next
//! narrowing joins at such a mark, and the row's line takes in the
//! next. Such marks are taken off before each change
//! ([`TerminalState::clear_stray_wraps`]).
//!
//! The cursor itself is not always left on its line, so its line is
//! found again by the count the change keeps ([`FoundBy`]):
//!
//! - A narrower screen keeps every logical line but those thrown
//!   away at the top: the cursor's line is as many lines from the
//!   grid's bottom as before. The cursor may not be: alacritty moves
//!   it up a row for each row made under it, and stops it at the
//!   screen's top (a program that moved it up, text under it). Its
//!   line may itself be thrown away, cut from the history above: its
//!   count is then above the grid, and the blocks under it are
//!   counted from there all the same.
//! - A wider screen joins rows, so the history only shrinks and no
//!   line is thrown away at the top: the cursor's line is as many
//!   lines from the top as before, until the history is settled back
//!   to its cap. It is found so before the settle and kept as a count
//!   from the bottom, which the settle does not move. The cursor may
//!   not be on it: on the screen's top row in a wrapped line, text
//!   after it, alacritty leaves it on a blank row of its own, and the
//!   lines under it move down by as many as the split makes. Then no
//!   block under the cursor's line is placed: each is cut below the
//!   cursor, for a count that may land on another block of the same
//!   text cannot be checked by it.
//! - A change of rows joins and splits no line: it is made first, on
//!   its own and with no settle, as alacritty makes it inside one
//!   call, and the blocks are read after it
//!   (`TerminalState::change_width`).
//! - After a full-screen program the width may have changed more
//!   than once, and the main screen could not be read between
//!   ([`super::program`] says which count holds then).
//!
//! Each block captured has one outcome. One not placed is lost
//! whole: no span, no exit code, no line, never another's rows.
//!
//! - **Placed**: its count is on the grid and it reads there as it
//!   did (its first line, its whole header, its text's hash).
//! - **Past the grid** (debug): its count is above the grid's top
//!   (its header left the scrollback) or below its end (the rows it
//!   was on were cut, by this change's fewer rows among them).
//! - **No offset** (debug): it started inside a logical line, as
//!   after zsh's mark for output with no final newline, so it has no
//!   count to be found by. It alone is lost. (Every block is lost so
//!   when the cursor's line is not found; that is said where.)
//! - **Erased** (debug): its first line is blank, as a program that
//!   erased it leaves it: there is nothing to read it by.
//! - **Cut at the top** (debug): its count is the grid's top line and
//!   it does not read as it did there: the head rows of that wrapped
//!   line were thrown away, the tail left.
//! - **Cut below the cursor** (debug): its count is the cursor's
//!   line on the grid or under it and it does not read as it did
//!   there, or it
//!   holds the cursor's line and its rows from there down do not: a
//!   wider screen can split the cursor's line and delete rows at the
//!   grid's foot under the cursor (alacritty's `grow_columns`). After
//!   such a split, every block under the cursor's line.
//! - **Mismatch** (error): it does not read as it did anywhere else.
//!   The count is wrong.
//!
//! A block that holds the cursor's line is hashed down to the line
//! above it, before and after alike, and placed when that part reads
//! as it did: a wider screen can split the cursor's line, and deletes
//! rows under it. A running command's block goes no further; one that
//! has ended (a program moved the cursor up into it) is hashed whole
//! as well, for its end is counted too: it is cut below the cursor
//! unless the whole reads as it did.

use std::cmp::Ordering;

use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::Flags;

use super::super::{Dimensions, TerminalState, num};
use super::{FoundBy, SpanFingerprint};

/// Where the cursor's logical line was among the grid's when the
/// blocks were read: its index from the top, and how many there were.
#[derive(Debug, Clone, Copy)]
pub(super) struct CursorLine {
    index: i64,
    lines: i64,
}

/// Where each logical line of the grid starts, top to bottom, and
/// which of them is the cursor's (counted on above the grid when the
/// cursor's line was thrown away at the top).
pub(super) struct LineStarts {
    starts: Vec<i64>,
    cursor: i64,
    /// The counts under the cursor's line hold: not when a wider
    /// screen split it.
    under_the_cursor: bool,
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
    /// For an ended block that holds the cursor's line: how many
    /// logical lines it has, and a hash of all of them.
    whole: Option<(usize, u64)>,
}

/// Why a block captured before a change of width is not placed after
/// it (the module head says when each comes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lost {
    PastTheGrid,
    NoOffset,
    Erased,
    CutAtTheTop,
    CutBelowTheCursor,
    Mismatch,
}

/// How many blocks one change of width lost, by why.
#[derive(Debug, Default)]
pub(super) struct Losses {
    past_the_grid: usize,
    no_offset: usize,
    erased: usize,
    cut_at_the_top: usize,
    cut_below_the_cursor: usize,
    mismatch: usize,
}

impl Losses {
    pub(super) const fn add(&mut self, lost: Lost) {
        let count = match lost {
            Lost::PastTheGrid => &mut self.past_the_grid,
            Lost::NoOffset => &mut self.no_offset,
            Lost::Erased => &mut self.erased,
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
            erased,
            cut_at_the_top,
            cut_below_the_cursor,
            mismatch,
        } = self;
        let lost =
            past_the_grid + no_offset + erased + cut_at_the_top + cut_below_the_cursor + mismatch;
        if lost > 0 {
            log::debug!(
                "a change of width lost {lost} blocks: past the grid {past_the_grid}, no offset {no_offset}, erased {erased}, cut at the top {cut_at_the_top}, cut below the cursor {cut_below_the_cursor}, mismatch {mismatch}"
            );
        }
    }
}

impl LineStarts {
    /// No block under the cursor's line is placed: that line was
    /// split, and every line under it is further down than its count.
    pub(super) const fn refuse_under_the_cursor(&mut self) {
        self.under_the_cursor = false;
    }

    /// Where the cursor's line is among them.
    pub(super) fn cursor_line(&self) -> CursorLine {
        CursorLine {
            index: self.cursor,
            lines: num::i64_from_usize(self.starts.len()),
        }
    }
}

impl TerminalState {
    /// Takes the wrap mark, and the spacer of a wide character gone
    /// on to the next row, off every cell of the main grid but a
    /// row's last, where only alacritty's reflow leaves them (the
    /// module's head says why they must go).
    pub(super) fn clear_stray_wraps(&mut self) {
        const STRAY: Flags = Flags::WRAPLINE.union(Flags::LEADING_WIDE_CHAR_SPACER);
        let top = -num::i64_from_usize(self.term.grid().history_size());
        let short_of_last = self.cols.saturating_sub(1);
        let mut cleared = 0usize;
        for line in top..num::i64_from_usize(self.rows) {
            let row = &mut self.term.grid_mut()[Line(num::i32_from_i64(line))];
            for cell in row.into_iter().take(short_of_last) {
                if cell.flags.intersects(STRAY) {
                    cell.flags.remove(STRAY);
                    cleared += 1;
                }
            }
        }
        if cleared > 0 {
            log::debug!("wrap marks taken off cells short of their row's last: {cleared}");
        }
    }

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
        // A line starts on the grid's top row, and on every row the
        // row above does not wrap onto.
        let starts: Vec<i64> = (top..num::i64_from_usize(self.rows))
            .filter(|&l| l == top || !self.row_wraps(l - 1))
            .collect();
        let cursor = match (by, before) {
            (FoundBy::Cursor, _) => {
                let cursor_line = self.cursor_line_start(top);
                let Ok(cursor) = starts.binary_search(&cursor_line) else {
                    log::error!(
                        "the cursor's line starts at grid line {cursor_line}, which no line read from the top starts at: no block is counted from it"
                    );
                    return None;
                };
                num::i64_from_usize(cursor)
            }
            (FoundBy::Top, Some(before)) => before.index,
            (FoundBy::Bottom, Some(before)) => {
                num::i64_from_usize(starts.len()) - (before.lines - before.index)
            }
            (FoundBy::Top | FoundBy::Bottom, None) => {
                log::debug!(
                    "no line was read before the change of width (the read said why): no block is counted"
                );
                return None;
            }
        };
        if cursor >= num::i64_from_usize(starts.len()) {
            log::error!(
                "the cursor's line, found by {by:?}, is line {cursor} of {}: no block is counted from it",
                starts.len()
            );
            return None;
        }
        Some(LineStarts {
            starts,
            cursor,
            under_the_cursor: true,
        })
    }

    /// Whether the cursor has left its line as `lines` counts it: a
    /// wider screen that cannot move the cursor's row up into the
    /// scrollback leaves the cursor a row of its own, which splits its
    /// line (alacritty's `grow_columns`).
    pub(super) fn cursor_left_its_line(&self, lines: &LineStarts) -> bool {
        let top = -num::i64_from_usize(self.term.grid().history_size());
        let own = lines
            .starts
            .binary_search(&self.cursor_line_start(top))
            .map(num::i64_from_usize);
        own != Ok(lines.cursor)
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
    /// above the cursor's at most when it holds it, and whole too
    /// when it holds it and has ended.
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
        let offset = lines.cursor - num::i64_from_usize(index);
        let (hashed, whole) = if offset >= 0 {
            let above_cursor = num::usize_from_i64(offset);
            match total.map(|total| (total, total.cmp(&above_cursor))) {
                // Ended, and holding the cursor's line.
                Some((total, Ordering::Greater)) => (
                    Some(above_cursor),
                    Some((total, self.text_hash(start, Some(total)))),
                ),
                // Ended above the cursor's line.
                Some((total, Ordering::Less | Ordering::Equal)) => (Some(total), None),
                // Running: to the line above the cursor's.
                None => (Some(above_cursor), None),
            }
        } else {
            (total, None)
        };
        Some(Place {
            offset,
            hashed,
            text: self.text_hash(start, hashed),
            whole,
        })
    }

    /// The grid line where the block of `fp` starts now, or why it
    /// has none.
    pub(super) fn place_of(&self, fp: &SpanFingerprint, lines: &LineStarts) -> Result<i64, Lost> {
        let Some(place) = &fp.place else {
            return Err(Lost::NoOffset);
        };
        if place.offset.is_negative() && !lines.under_the_cursor {
            return Err(Lost::CutBelowTheCursor);
        }
        let index = lines.cursor - place.offset;
        if index < 0 {
            return Err(Lost::PastTheGrid);
        }
        let Some(&start) = lines.starts.get(num::usize_from_i64(index)) else {
            return Err(Lost::PastTheGrid);
        };
        if self.reads_as_before(fp, place, start) {
            return match place.whole {
                Some((total, whole)) if self.text_hash(start, Some(total)) != whole => {
                    Err(Lost::CutBelowTheCursor)
                }
                _ => Ok(start),
            };
        }
        // With the cursor's line above the grid, no line on it was
        // split or cut by the change: a block that does not read as it
        // did is counted wrong.
        if index == 0 {
            Err(Lost::CutAtTheTop)
        } else if (0..=index).contains(&lines.cursor) {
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
