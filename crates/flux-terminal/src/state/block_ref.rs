//! A block held from outside the terminal (by a menu, by the pointer):
//! the row its prompt started on, and the tracker's count of the times
//! the spans were rewritten or removed when it was taken. The row
//! alone is not enough: after a change of width, a clear, a reset or
//! tracking lost, another block may start on that row.

use super::{AbsRow, TerminalState};
use crate::domain::PaneId;
use crate::spans::Entry;

/// One block of one terminal, as it was when it was taken. Made only
/// by the terminal; compared, kept and handed back by its holder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockId {
    anchoring: u64,
    prompt_start: AbsRow,
}

/// One block of one pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockRef {
    /// The pane whose terminal the block is in.
    pub pane: PaneId,
    /// The block in that terminal.
    pub block: BlockId,
}

impl TerminalState {
    /// The block whose rows, header or output, take viewport `row` as
    /// painted by the last snapshot, when it has something to copy or
    /// run (`block_text.rs`). The header includes the blank row Flux
    /// heads the block on. None at the waiting prompt, off every
    /// block, on the alternate screen and with blocks off.
    #[must_use]
    pub fn block_at_row(&self, row: usize) -> Option<BlockId> {
        let entry = self.entry_at_row(row)?;
        self.offers_anything(entry).then(|| self.id_of(entry))
    }

    /// The block whose rows take viewport `row`, header or output, the
    /// waiting prompt's left out. None on the alternate screen and with
    /// blocks off.
    pub(super) fn entry_at_row(&self, row: usize) -> Option<&Entry> {
        self.entry_at_row_before(row, |span| span.end)
    }

    /// How `entry` is held from outside.
    pub(super) const fn id_of(&self, entry: &Entry) -> BlockId {
        BlockId {
            anchoring: self.tracker.anchoring(),
            prompt_start: entry.span.prompt_start,
        }
    }

    /// Whether `id` is still a block here: the main screen is in front,
    /// the spans have not been rewritten or removed since it was taken
    /// (but for the scrollback's limit), and a block starts on its row.
    #[must_use]
    pub fn is_live(&self, id: BlockId) -> bool {
        self.live_entry(id).is_some()
    }

    /// The block `id` stands for, if it is live ([`Self::is_live`]).
    pub(super) fn live_entry(&self, id: BlockId) -> Option<&Entry> {
        if self.is_alt_screen() || id.anchoring != self.tracker.anchoring() {
            return None;
        }
        self.tracker
            .entries()
            .find(|entry| entry.span.prompt_start == id.prompt_start && !entry.span.at_prompt())
    }

    /// Whether `id` is the block that starts on scrollback row
    /// `prompt_start` now.
    pub(super) const fn is_block(&self, id: BlockId, prompt_start: AbsRow) -> bool {
        id.anchoring == self.tracker.anchoring() && id.prompt_start == prompt_start
    }
}
