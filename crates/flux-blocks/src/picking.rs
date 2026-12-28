use flux_math::RowsDown;

use crate::block::{BlockId, Walked};
use crate::column::Column;
use crate::place::Place;
use crate::view_top::ViewTop;

// Which way a pick goes among a pane's blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    Above,
    Below,
}

// A block is picked by its prompt's name, as it is headed and copied by it.
// The old Flux's steps (`state/block_nav.rs`), over the blocks a column
// heads with a strip: so never the prompt that waits under a box. A column
// gives these as its own.

fn headed<'a>(column: &'a Column<'_>) -> impl DoubleEndedIterator<Item = Walked> + 'a {
    let all = column.chunks().kept().walked();
    all.filter(|block| column.heads(block.id))
}

// From none picked, or one that has gone, it is the newest. None where
// there is no further that way, and with no block at all.
pub(crate) fn beside(column: &Column<'_>, picked: Option<BlockId>, way: Beside) -> Option<BlockId> {
    let all: Vec<BlockId> = headed(column).map(|block| block.id).collect();
    let at = picked.and_then(|picked| all.iter().position(|id| *id == picked));
    let to = match (at, way) {
        (None, _) => all.len().checked_sub(1),
        (Some(at), Beside::Above) => at.checked_sub(1),
        (Some(at), Beside::Below) => Some(at + 1),
    };
    to.and_then(|to| all.get(to).copied())
}

// A view with its top at the top of that block's strip.
pub(crate) fn top_of(column: &Column<'_>, prompt: BlockId) -> Option<ViewTop> {
    let block = headed(column).find(|block| block.id == prompt)?;
    Some(ViewTop {
        place: Place::new(block.first, 0),
        strip: Some(prompt),
        off: RowsDown::NONE,
    })
}

pub(crate) fn last_ended(column: &Column<'_>) -> Option<BlockId> {
    let mut newest_first = headed(column).rev();
    newest_first
        .find(|block| block.has_ended)
        .map(|block| block.id)
}
