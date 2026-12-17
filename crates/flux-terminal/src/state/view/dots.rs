//! The block under the pointer, and its dots: an icon at the right end
//! of its first header row (its heading's, when Flux heads it), or of
//! the header that sticks to the top. The snapshot blanks the last
//! cell there and says which row; the renderer draws the icon. The app
//! says which block is hovered; the snapshot says where the dots are.

use alacritty_terminal::grid::Dimensions;
use flux_types::{CellData, CellFlags, TerminalGrid, num};

use super::heading::header_top;
use crate::spans::Span;
use crate::state::{BlockId, TerminalState};

/// The narrowest pane that shows the dots: four columns, the two kept
/// for them at a header's end (`decorate.rs`) and two more.
const DOTS_LEAST_COLS: usize = 4;

/// Where the last snapshot painted a block's dots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dots {
    /// The viewport row: the block's first header row (its heading's,
    /// when Flux heads it), or 0 for the header that sticks to the
    /// top, which is drawn over that row.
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

    /// Put the hovered block's dots on its first header row, if that
    /// row is in view (`offset`: the view's offset), and say where. The
    /// last cell there is blanked for them and made plain: no wide
    /// flag, no spacer flag, no joined mark; when it was half of a wide
    /// character, the other half is blanked so too.
    pub(super) fn paint_dots(&self, grid: &mut TerminalGrid, offset: usize) -> Option<Dots> {
        let block = self.hovered_block?;
        let span = self.live_entry(block)?.span;
        if !self.blocks_enabled || !self.dots_on(&span) {
            return None;
        }
        let history = self.term.grid().history_size();
        let top = self.tracker.abs(history, -num::i32_from_usize(offset));
        let row = header_top(&span) - top;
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
        grid.set(row, col, plain(cell, ' '));
        grid.dots = Some(row);
        Some(Dots {
            row,
            col,
            on_bar: false,
            block,
        })
    }

    /// Where the dots are on the header that sticks to the top, when
    /// it is shown with them. On a block Flux heads, whose header rows
    /// are pinned in the grid, they are on its first row as on any
    /// block's.
    pub(super) fn dots_on_bar(&self, grid: &mut TerminalGrid) -> Option<Dots> {
        let sticky = grid.sticky_header.as_ref()?;
        let block = self.hovered_block.filter(|_| sticky.dots)?;
        if sticky.heading.is_some() {
            grid.dots = Some(0);
        }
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
