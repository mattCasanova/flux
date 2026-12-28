use flux_paneframe::{BlockId, BlockOffers, BlockPart, BlockText};

use super::PaneShell;

// What a block's menu asks of its pane's shell. A block is named by its
// prompt, as its header is.

pub(crate) fn offers(pane: &PaneShell, prompt: BlockId) -> Option<BlockOffers> {
    pane.shell.block_offers(prompt)
}

// Read as it is asked for, so a command that runs still gives what it has
// written by then.
pub(crate) fn text(pane: &PaneShell, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
    pane.shell.block_text(prompt, part)
}
