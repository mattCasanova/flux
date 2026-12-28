use flux_mux::PaneId;
use flux_paneframe::{BlockId, BlockOffers, BlockPart, BlockText, Headed, NoClear, Picking};
use flux_views::Frames as _;

use super::Contents;
use crate::pane_shell::picks::NoRerun;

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

// The block a person has picked out of a pane's, which its frame says, and
// what picks another: true where what is drawn changed.
pub(crate) fn picked(contents: &Contents, pane: PaneId) -> Option<BlockId> {
    contents.frame(pane)?.picked()
}

pub(crate) fn pick(contents: &mut Contents, pane: PaneId, what: Picking) -> bool {
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.pick(what))
}

// The one picked, and with none picked the newest whose command has ended.
pub(crate) fn to_act_on(contents: &Contents, pane: PaneId) -> Option<BlockId> {
    contents.panes.get(&pane)?.block_to_act_on()
}

// The line of that block, or of the one above with none named, goes back in
// the pane's box.
pub(crate) fn run_again(
    contents: &mut Contents,
    pane: PaneId,
    block: Option<BlockId>,
) -> Result<(), NoRerun> {
    let content = contents.panes.get_mut(&pane).ok_or(NoRerun::Gone)?;
    content.run_again(block)
}

// The pane is cleared down to its shell's prompt, and its blocks go.
pub(crate) fn clear(contents: &mut Contents, pane: PaneId) -> Result<(), NoClear> {
    let content = contents.panes.get_mut(&pane).ok_or(NoClear::NoShell)?;
    content.clear()
}
