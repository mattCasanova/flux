use std::error::Error;
use std::fmt;
use std::path::Path;

use flux_math::{RowsUp, TerminalSize};
use flux_mux::PaneId;
use flux_paneframe::{
    BlockId, BlockOffers, BlockPart, BlockText, BranchTold, ChangesTold, Latest, NoClear, Picking,
    Selecting,
};
use flux_shell::LineKeys;
use flux_terminal::TerminalSetup;

// What the engine asks of one running shell, and no more: a trait,
// as the window and the renderer are, so the engine's own rules are
// tested with a stand-in that notes what it was asked.
pub trait EngineShell: fmt::Debug {
    // How many columns and rows it has from now on, and how many
    // pixels one cell of them is: one telling for both, so a
    // program is told once of a size that differs in both. A size
    // that differs from the last in a cell's pixels alone changes
    // no row of its screen.
    fn resize(&mut self, size: TerminalSize);
    // Whether its pane is on screen. A shell is shown from its
    // making until it is told otherwise. One that is not need not
    // wake the engine for each change to its screen: the engine
    // takes what is new when the pane is shown again. It wakes it
    // for its end, and for new facts, which a tab's row may say.
    fn show(&mut self, shown: bool);
    // What is new of it since the last take. It is taken, not
    // read: what happened since then is to come with the frame,
    // once. There is a frame at the first take and at the take
    // after a new size in cells. At any other there may be none,
    // which says the screen shows what the last frame given did.
    fn latest(&mut self) -> Latest;
    // The branch one of its prompts was drawn on, once it has been
    // read. The take after gives a frame where the prompt had another.
    // One that has gone takes none, nor one drawn again in another
    // folder.
    fn branch_is(&mut self, told: BranchTold);
    // What git said is changed where one of its prompts was drawn, told as
    // the branch is. A prompt whose command has begun takes none.
    fn changes_are(&mut self, told: ChangesTold);
    // Bytes for its program: what was typed. They are queued, and
    // this never waits on the program reading them. What became of
    // them is said, for whoever has more to say of it than the log
    // does: a key refused is the log's alone, and a paste refused
    // is told to the person.
    #[must_use]
    fn send(&mut self, bytes: Vec<u8>) -> Sent;
    // The two keys its program takes a line by: one for a line the box
    // submits, one to have its own handed back. Asked once, as it is made,
    // and the same from then on: a pane keeps the shell it started.
    fn line_keys(&self) -> LineKeys;
    // Its pane's view goes this many rows through what its program
    // wrote and Flux kept: up toward older lines, no further than
    // the oldest, and down no further than where the view rests.
    // Where the view moved, the take after gives a frame from the
    // place it is at. A program on the alternate screen has nothing
    // to scroll to, and its view stays.
    fn scroll(&mut self, by: RowsUp);
    // The view is put back at rest, where it follows what the
    // program writes. The take after gives a frame where it was
    // elsewhere.
    fn rest(&mut self);
    // What a person selects of what its pane shows. The take after gives
    // a frame where that is another.
    fn select(&mut self, what: Selecting);
    // The text selected, wherever its view is. None where nothing is.
    fn selected_text(&self) -> Option<String>;
    // What the block of one of its prompts has to copy, as it is now, for
    // the block's menu. None where the prompt has gone.
    fn block_offers(&self, prompt: BlockId) -> Option<BlockOffers>;
    // A part of that block's text, read as it is asked for: of a command
    // that runs, what it has written so far. None where the prompt has
    // gone, and empty where that part has nothing in it.
    fn block_text(&self, prompt: BlockId, part: BlockPart) -> Option<BlockText>;
    // The block a person picks out of those its pane shows, or steps to:
    // a step brings the block's header into view. The take after gives a
    // frame where the pick is another or the view moved.
    fn pick(&mut self, what: Picking);
    // The newest block whose command has ended. None where there is none.
    fn last_ended_block(&self) -> Option<BlockId>;
    // Its pane is cleared down to its shell's prompt, which is sent
    // nothing: the lines kept and the blocks go. The take after gives a
    // frame. Why not, where nothing is cleared.
    fn clear(&mut self) -> Result<(), NoClear>;
    // What can be told of its program from outside, shown or not, for the
    // guess at whether it is at work or waits for the person. It waits on
    // nothing and wakes nobody.
    fn signs(&self) -> Signs;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signs {
    // How many reads of what the program wrote there have been. It only
    // grows.
    pub reads: u64,
    // Whether the program reads keys as they are pressed, as an editor or
    // an agent does and a compiler does not.
    pub reads_keys: bool,
    // Whether the program reads a line and echoes nothing, as a password
    // prompt does. A line editor is not this.
    pub asks_for_a_line: bool,
}

// What became of bytes sent a shell's program. Taken is queued,
// whole, to be written in their turn, and no more than that: a
// program may never read them. Refused is dropped, whole, with
// nothing tried again: too much waits for a program that is not
// reading, or its shell takes no more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Taken,
    Refused,
}

// What a new shell needs to start: which pane it is for, the folder
// to start in, if the pane has one, its first size, cells and a
// cell's pixels, and what its terminal is made with: the colors its
// program is answered with when it asks what a color is, the
// theme's, as its cells are drawn, and how many lines it keeps of
// what has left its screen's top, as the settings say. That is one
// value, so what a terminal comes to be made with changes nothing
// here. A maker whose shells have no terminal leaves it where it
// is, so it is lent and not copied for each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellStart<'a> {
    pub pane: PaneId,
    pub folder: Option<&'a Path>,
    pub size: TerminalSize,
    pub setup: &'a TerminalSetup,
}

// Who makes the shell for a new pane. The state is handed one when
// it is made, so a test hands it one that makes stand-ins.
pub trait MakeShell: fmt::Debug {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell>;
}

// A shell that could not be made. Why is its cause, in the words of
// whatever failed: the engine says them on screen and knows none of
// the ways a start can fail.
#[derive(Debug, thiserror::Error)]
#[error("no shell could be started")]
pub struct NoShell(#[source] Box<dyn Error + Send + Sync>);

impl NoShell {
    pub fn new<E>(cause: E) -> Self
    where
        E: Into<Box<dyn Error + Send + Sync>>,
    {
        Self(cause.into())
    }
}
