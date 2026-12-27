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

// A prompt and where it was drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnPrompt {
    // Its own block, so it is the same from the prompt's start until its
    // command has ended, and after.
    pub block: BlockId,
    // The shell's as it drew the prompt, where it has said one.
    pub folder: Option<HiddenBytes>,
    // Its repository's then, as whoever looked it up said
    // (`Scrollback::branch_is`). Until they have, and while no prompt has
    // started after it, it is a guess: what they said of the one before,
    // where that was drawn in the same folder.
    pub branch: Option<HiddenBytes>,
    // How much was changed in its repository as its command began, where
    // git had said by then (`Scrollback::changes_are`). None at a prompt
    // that waits still, until git has said.
    pub changes: Option<Changed>,
}

// How much is changed in a repository: files, and the lines added to them
// and removed. Plain numbers, as a branch is plain bytes: nothing here
// knows of git.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    pub files: usize,
    pub added: usize,
    pub removed: usize,
    // There are more than this: not all of it was read.
    pub and_more: bool,
}

// What was found of the branch a prompt was drawn on. It says of which
// folder that is: a prompt drawn again in another keeps its block, and is
// not what was asked about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchTold {
    pub prompt: BlockId,
    pub folder: HiddenBytes,
    // None where the folder is in no repository, or git's own files do
    // not say.
    pub branch: Option<HiddenBytes>,
}

// What git said is changed in the repository a prompt was drawn in, and of
// which folder, as a branch told says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangesTold {
    pub prompt: BlockId,
    pub folder: HiddenBytes,
    // None where the folder is in no repository, or git did not say.
    pub changes: Option<Changed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Headed {
    pub prompt: DrawnPrompt,
    // None until one is started at the prompt: for ever where Ctrl+C or
    // an empty line left it.
    pub command: Option<Command>,
}
