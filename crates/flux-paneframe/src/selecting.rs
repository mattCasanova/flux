use flux_blocks::By;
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
