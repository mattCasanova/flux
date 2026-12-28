use flux_blocks::{Beside, BlockId, By};
use flux_math::RowsDown;

// A place in a pane as it shows its rows: so far down from its top, and a
// column. By characters it is between two columns, the one before it and this.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub down: RowsDown,
    pub column: u16,
}

// What a person does to what they have selected of a pane's output.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Selecting {
    Begins { at: Spot, by: By },
    // It goes from where it began to here: a drag, or a press with Shift. With
    // nothing begun it is nothing.
    GoesTo(Spot),
    Ends,
}

// What a person does to the block they have picked out of a pane's, which
// is told by its prompt's name.
#[expect(
    variant_size_differences,
    reason = "a block's name is eight bytes and a way one: each is all its pick needs"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picking {
    Block(BlockId),
    // From the one picked, or the newest with none. Above the oldest it
    // stays, and below the newest none is picked.
    Beside(Beside),
    Nothing,
}

// Why a pane was not cleared down to its shell's prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoClear {
    // It has no shell: none started, or one that has ended.
    NoShell,
    // A program has the whole screen.
    FullScreen,
    CommandRuns,
    // Its shell is at no prompt it marked, or that prompt starts above the
    // screen.
    NoPrompt,
}
