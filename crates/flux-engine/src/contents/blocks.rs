use flux_mux::PaneId;
use flux_paneframe::{BlockId, BlockOffers, BlockPart, BlockText, Headed};
use flux_views::Frames as _;

use super::Contents;

// What a block's menu asks of the pane its block is in. Each is None of a
// block that is gone: its lines were dropped, or its pane's program has the
// whole screen.

pub(crate) fn offers(contents: &Contents, pane: PaneId, block: BlockId) -> Option<BlockOffers> {
    contents.panes.get(&pane)?.fills().block_offers(block)
}

pub(crate) fn text(
    contents: &Contents,
    pane: PaneId,
    (block, part): (BlockId, BlockPart),
) -> Option<BlockText> {
    contents.panes.get(&pane)?.fills().block_text(block, part)
}

// What its header says of it, in the frame that is drawn: a menu opens only
// from a block in view.
pub(crate) fn heads(contents: &Contents, pane: PaneId, block: BlockId) -> Option<&Headed> {
    let frame = contents.frame(pane)?;
    let stuck = frame.stuck().map(|stuck| &stuck.heads);
    let strips = frame.strips().iter().map(|strip| &strip.heads);
    let mut all = stuck.into_iter().chain(strips);
    all.find(|heads| heads.prompt.block == block)
}
