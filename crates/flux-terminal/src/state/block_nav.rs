//! Blocks as things to act on: which block a row belongs to, the
//! selected block, stepping between blocks, and their text.

use super::{AbsRow, Dimensions, Rerun, Scroll, Span, TerminalState, num};
use crate::spans::{Entry, Ran};

impl TerminalState {
    /// What "Re-run block" finds for the block whose header is at
    /// viewport `row` (the row as painted by the last snapshot), as
    /// [`Self::block_to_rerun`] does for the block picked out. None
    /// when the row is no block's header, or the block there ran
    /// nothing (a blank Enter's). The grid's echo is never read.
    #[must_use]
    pub fn block_to_rerun_at_row(&self, row: usize) -> Option<Rerun> {
        let Entry { ran, .. } = self.header_entry_at_row(row)?;
        (*ran != Ran::Nothing).then(|| ran.rerun())
    }

    /// The block whose header is at viewport `row`, told by the row
    /// of the scrollback it starts on: the same for every row of that
    /// header, for as long as the block stays on its rows. Two presses
    /// can so be told to be on one header. None on any other row.
    #[must_use]
    pub fn header_at_row(&self, row: usize) -> Option<i64> {
        self.header_entry_at_row(row)
            .map(|entry| entry.span.prompt_start)
    }

    /// The block whose header is at viewport `row`, the waiting
    /// prompt's left out.
    fn header_entry_at_row(&self, row: usize) -> Option<&Entry> {
        self.entry_at_row_before(row, |span| Some(span.header_end()))
    }

    /// The block one of whose rows from its first to the one before
    /// `end` (to the last, for none) is at viewport `row`, the waiting
    /// prompt's left out. The first row is the blank one Flux heads
    /// the block on, when it does. None on the alternate screen and
    /// with blocks off.
    pub(super) fn entry_at_row_before(
        &self,
        row: usize,
        end: fn(&Span) -> Option<AbsRow>,
    ) -> Option<&Entry> {
        if !self.blocks_enabled || self.is_alt_screen() {
            return None;
        }
        let abs = self.painted_row(row);
        self.tracker.entries().find(|entry| {
            let span = &entry.span;
            !span.at_prompt()
                && self.starts_at_or_before(span, abs)
                && end(span).is_none_or(|end| abs < end)
        })
    }

    /// Whether absolute row `abs` is `span`'s prompt row or a later
    /// one, or the blank row over the prompt when Flux heads the
    /// block there. A row that still shows output (a command that
    /// printed no newline) is not that blank row.
    fn starts_at_or_before(&self, span: &Span, abs: AbsRow) -> bool {
        if span.prompt_start <= abs {
            return true;
        }
        span.heads_itself() && abs == span.header_top() && self.row_is_blank(abs)
    }

    /// The row of the scrollback that the last snapshot painted at
    /// viewport `row`.
    pub(super) fn painted_row(&self, row: usize) -> AbsRow {
        let history = self.term.grid().history_size();
        let offset = self.display_offset() + self.view_bump;
        self.tracker.abs(
            history,
            num::i32_from_usize(row) - num::i32_from_usize(offset),
        )
    }

    /// Select the block covering viewport `row` (header OR output) —
    /// the single-click gesture. The whole block gets the highlight
    /// tint; identity is the span's `prompt_start`, so it survives
    /// scrolling. Returns false when the row is in no block (the
    /// caller clears any existing selection then).
    pub fn select_block_at_row(&mut self, row: usize) -> bool {
        let Some(start) = self.entry_at_row(row).map(|entry| entry.span.prompt_start) else {
            return false;
        };
        self.selected_block = Some(start);
        true
    }

    /// Select no block.
    pub const fn clear_block_selection(&mut self) {
        self.selected_block = None;
    }

    /// Whether a block is selected.
    #[must_use]
    pub const fn has_block_selection(&self) -> bool {
        self.selected_block.is_some()
    }

    /// Move the block selection to the previous (`-1`) / next (`+1`)
    /// block, scrolling it into view. With nothing selected, selects
    /// the newest block. Clamps at both ends.
    pub fn select_block_step(&mut self, step: i32) -> bool {
        if !self.blocks_enabled || self.is_alt_screen() {
            return false;
        }
        let starts: Vec<AbsRow> = self
            .tracker
            .spans()
            .filter(|s| !s.at_prompt())
            .map(|s| s.prompt_start)
            .collect();
        if starts.is_empty() {
            return false;
        }
        let target = match self
            .selected_block
            .and_then(|id| starts.iter().position(|&s| s == id))
        {
            None => starts.len() - 1,
            Some(idx) => {
                let next = num::i64_from_usize(idx) + i64::from(step);
                if next < 0 || next >= num::i64_from_usize(starts.len()) {
                    return false; // clamp — no wrap, edges are edges
                }
                num::usize_from_i64(next)
            }
        };
        let Some(&start) = starts.get(target) else {
            return false; // no such block
        };
        self.selected_block = Some(start);
        self.ensure_block_visible(start);
        true
    }

    /// Scroll so the selected block's header is on screen (top-aligned
    /// when it was off-screen; no scroll when already visible).
    pub(super) fn ensure_block_visible(&mut self, prompt_start: AbsRow) {
        let history = self.term.grid().history_size();
        let offset = num::i64_from_usize(self.display_offset());
        let line = self.tracker.line(history, prompt_start);
        let top = -offset;
        let bottom = top + num::i64_from_usize(self.rows);
        if line >= top && line < bottom {
            return;
        }
        let want = (-line).clamp(0, num::i64_from_usize(history));
        self.scroll_view(Scroll::Delta(num::i32_from_i64(want - offset)));
    }
}
