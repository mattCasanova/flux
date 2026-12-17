//! The block under the pointer, and its dots: `⋮` in the last cell of
//! its first header row, or of the header that sticks to the top,
//! painted by the snapshot over whatever is there. The app says which
//! block is hovered; the snapshot paints its dots and says where.

use alacritty_terminal::grid::Dimensions;
use flux_types::{CellData, CellFlags, TerminalGrid, num};

use super::decorate::KEPT_FOR_DOTS;
use crate::spans::Span;
use crate::state::{BlockId, TerminalState};

/// The dots' character.
const DOTS: char = '⋮';

/// The narrowest pane that shows the dots: no fewer columns than the
/// two kept for them and two more.
const DOTS_LEAST_COLS: usize = KEPT_FOR_DOTS + 2;

/// Where the last snapshot painted a block's dots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dots {
    /// The viewport row: the block's first header row, or 0 for the
    /// header that sticks to the top, which is drawn over that row.
    pub row: usize,
    /// The column: the last.
    pub col: usize,
    /// On the header that sticks to the top.
    pub on_bar: bool,
    /// The block whose dots they are.
    pub block: BlockId,
}

impl TerminalState {
    /// The block under the pointer from now on, or none: the next
    /// snapshot paints its dots. True when that is a change.
    pub fn set_hovered_block(&mut self, block: Option<BlockId>) -> bool {
        let changed = self.hovered_block != block;
        self.hovered_block = block;
        changed
    }

    /// The block under the pointer, as last told.
    #[must_use]
    pub const fn hovered_block(&self) -> Option<BlockId> {
        self.hovered_block
    }

    /// Where the last snapshot painted the dots, if it did.
    #[must_use]
    pub const fn dots(&self) -> Option<Dots> {
        self.dots
    }

    /// Whether the dots go on `span`'s header: it is the hovered block
    /// and the pane is wide enough for them.
    pub(super) fn dots_on(&self, span: &Span) -> bool {
        self.cols >= DOTS_LEAST_COLS
            && self
                .hovered_block
                .is_some_and(|id| self.is_block(id, span.prompt_start))
    }

    /// Paint the hovered block's dots on its first header row, if that
    /// row is in view (`offset`: the view's offset), and say where. The
    /// cell is made plain: no wide flag, no spacer flag, no joined mark;
    /// when it was half of a wide character, the other half is blanked
    /// so too.
    pub(super) fn paint_dots(&self, grid: &mut TerminalGrid, offset: usize) -> Option<Dots> {
        let block = self.hovered_block?;
        let span = self.live_entry(block)?.span;
        if !self.blocks_enabled || !self.dots_on(&span) {
            return None;
        }
        let history = self.term.grid().history_size();
        let top = self.tracker.abs(history, -num::i32_from_usize(offset));
        let row = span.prompt_start - top;
        if row < 0 || row >= num::i64_from_usize(self.rows) {
            return None;
        }
        let row = num::usize_from_i64(row);
        let col = self.cols.checked_sub(1)?;
        let cell = *grid.get(row, col);
        if cell.flags.contains(CellFlags::WIDE_SPACER)
            && let Some(first) = col.checked_sub(1)
        {
            let half = *grid.get(row, first);
            grid.set(row, first, plain(half, ' '));
        }
        grid.set(
            row,
            col,
            CellData {
                fg: self.theme.foreground,
                ..plain(cell, DOTS)
            },
        );
        Some(Dots {
            row,
            col,
            on_bar: false,
            block,
        })
    }

    /// Where the dots are on the header that sticks to the top, when
    /// it is shown with them.
    pub(super) fn dots_on_bar(&self, grid: &TerminalGrid) -> Option<Dots> {
        let shown = grid.sticky_header.as_ref()?.dots;
        let block = self.hovered_block.filter(|_| shown)?;
        Some(Dots {
            row: 0,
            col: self.cols.checked_sub(1)?,
            on_bar: true,
            block,
        })
    }
}

/// `cell` holding `character` alone: of its flags only the selection
/// is kept, so it is neither half of a wide character nor joined.
fn plain(cell: CellData, character: char) -> CellData {
    CellData {
        character,
        flags: cell.flags & CellFlags::SELECTION,
        ..cell
    }
}
