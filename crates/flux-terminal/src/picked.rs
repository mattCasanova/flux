use flux_blocks::{Beside, BlockId, Column, ViewTop};
use flux_paneframe::Picking;

use crate::output::Output;

// The block a person has picked out of a pane's: by a press on it, or by a
// step from the one picked, which brings its strip into view. The old
// Flux's rules (`state/block_nav.rs`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Now {
    pub(crate) picked: Option<BlockId>,
    // The block a step came to, which the view is to show.
    pub(crate) shows: Option<BlockId>,
}

// A block that is not there is not picked, and leaves the pick as it was.
// A step up from the oldest stays on it, and one down from the newest
// leaves none picked: the way back to the prompt.
pub(crate) fn after(column: &Column<'_>, was: Option<BlockId>, what: Picking) -> Now {
    let stays = Now {
        picked: was,
        shows: was,
    };
    let only = |picked| Now {
        picked,
        shows: None,
    };
    match what {
        Picking::Nothing => only(None),
        Picking::Block(block) if column.top_of(block).is_some() => only(Some(block)),
        Picking::Block(_) => only(was),
        Picking::Beside(way) => match (column.block_beside(was, way), way) {
            (Some(block), _) => Now {
                picked: Some(block),
                shows: Some(block),
            },
            (None, Beside::Above) => stays,
            (None, Beside::Below) => only(None),
        },
    }
}

// Where the view's top goes for that block's strip to be in view: its
// top, where the strip is not whole in view now. None where it is.
pub(crate) fn top_to_show(output: &Output, column: &Column<'_>, block: BlockId) -> Option<ViewTop> {
    let frame = output.frame();
    let room = frame.room_for_rows().get();
    let tall = frame.strip_height().get();
    let in_view = frame.strips().iter().any(|strip| {
        let top = strip.top.get();
        strip.heads.prompt.block == block && top >= 0.0 && top + tall <= room
    });
    if in_view { None } else { column.top_of(block) }
}

// A function of its own: the method's lifetimes do not fit where a column
// is lent for the asking.
pub(crate) fn last_ended(column: &Column<'_>) -> Option<BlockId> {
    column.last_ended()
}
