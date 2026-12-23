use crate::color::CellColor;
use crate::constants::BLANK;
use crate::kind::CellKind;
use crate::marks::{Mark, Marks};

// One character's room on a terminal's screen, with what a program
// wrote there and how it asked for it to look. The screen makes
// cells, the blocks keep them and the views draw them, and this
// crate is the one thing all three name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    character: char,
    foreground: CellColor,
    background: CellColor,
    marks: Marks,
    kind: CellKind,
}

impl Cell {
    pub const BLANK: Self = Self::new(BLANK);

    // In the default colors, with no mark and a cell wide, as most
    // of a screen is; a cell that is not says so after
    // (`with_foreground`, `with`, `of_kind`). A cell is made here
    // and not field by field, so what a later step adds changes no
    // cell already written.
    #[must_use]
    pub const fn new(character: char) -> Self {
        Self {
            character,
            foreground: CellColor::Default,
            background: CellColor::Default,
            marks: Marks::NONE,
            kind: CellKind::Ordinary,
        }
    }

    #[must_use]
    pub const fn with_foreground(self, foreground: CellColor) -> Self {
        Self { foreground, ..self }
    }

    #[must_use]
    pub const fn with_background(self, background: CellColor) -> Self {
        Self { background, ..self }
    }

    #[must_use]
    pub const fn with(self, mark: Mark) -> Self {
        Self {
            marks: self.marks.with(mark),
            ..self
        }
    }

    #[must_use]
    pub const fn of_kind(self, kind: CellKind) -> Self {
        Self { kind, ..self }
    }

    #[must_use]
    pub const fn character(self) -> char {
        self.character
    }

    #[must_use]
    pub const fn foreground(self) -> CellColor {
        self.foreground
    }

    #[must_use]
    pub const fn background(self) -> CellColor {
        self.background
    }

    #[must_use]
    pub const fn has(self, mark: Mark) -> bool {
        self.marks.has(mark)
    }

    #[must_use]
    pub const fn kind(self) -> CellKind {
        self.kind
    }

    // Nothing to draw: a space on the screen's own background. A
    // space with a background of its own is a part of a colored
    // bar, and so is one with a mark a space shows (swapped colors,
    // which stand it on the text's color). A space's foreground and
    // its other marks show nothing, so a program that writes such a
    // space and one that writes nothing leave cells that are both
    // blank. A spacer is the space it holds, and is blank or not as
    // any space is: what it is of a wide character is asked of its
    // kind.
    #[must_use]
    pub fn is_blank(self) -> bool {
        self.character == BLANK
            && matches!(self.background, CellColor::Default)
            && !self.marks.show_on_a_space()
    }

    // Whether its character is drawn: a space has none to draw, and
    // hidden text is not to be seen. What is behind such a cell
    // still shows.
    #[must_use]
    pub fn shows_its_character(self) -> bool {
        self.character != BLANK && !self.marks.hide_the_character()
    }
}
