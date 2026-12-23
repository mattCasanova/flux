use crate::constants::BLANK;

// One character's room on a terminal's screen, with what a program
// wrote there. The screen makes cells, the blocks keep them and the
// views draw them, and this crate is the one thing all three name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    character: char,
}

impl Cell {
    pub const BLANK: Self = Self::new(BLANK);

    // A cell is made here and not field by field, so the style a
    // later step adds changes no cell already written.
    #[must_use]
    pub const fn new(character: char) -> Self {
        Self { character }
    }

    #[must_use]
    pub const fn character(self) -> char {
        self.character
    }

    // Nothing to draw: a program that writes a space and one that
    // writes nothing leave the same cell.
    #[must_use]
    pub const fn is_blank(self) -> bool {
        self.character == BLANK
    }
}
