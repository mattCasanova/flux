use flux_math::RowsDown;

use crate::block::BlockId;
use crate::command::{Command, HiddenBytes};

// Room above a prompt for what Flux says of it and of the command
// typed at it, among the rows a view shows. It is no row: its height is
// a part of one, or one and a part, and no program knows of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    // Counted from the first row in view: as many as there are, where
    // it is under the last.
    pub above_row: usize,
    // Down from the view's top. Less than none is off it.
    pub top: RowsDown,
    pub heads: Headed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Headed {
    // The prompt's own block, so it is the same from the prompt's start
    // until its command has ended, and after.
    pub block: BlockId,
    // The shell's as it drew the prompt, where it has said one.
    pub folder: Option<HiddenBytes>,
    // None until one is started at the prompt: for ever where Ctrl+C or
    // an empty line left it.
    pub command: Option<Command>,
}
