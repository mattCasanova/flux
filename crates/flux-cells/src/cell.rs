use crate::color::CellColor;
use crate::constants::BLANK;
use crate::kind::CellKind;
use crate::marks::Mark;
use crate::style::Style;
use crate::underline::Underline;

// One character's room on a terminal's screen, with what a program
// wrote there and how it asked for it to look. The screen makes
// cells, the blocks keep them and the views draw them, and this
// crate is the one thing all three name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    character: char,
    // Its whole look is one value, so the look a line keeps of it
    // (`style`, `styled`) can leave no part of it out.
    style: Style,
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
            style: Style::PLAIN,
            kind: CellKind::Ordinary,
        }
    }

    #[must_use]
    pub const fn with_foreground(self, foreground: CellColor) -> Self {
        self.styled(self.style.with_foreground(foreground))
    }

    #[must_use]
    pub const fn with_background(self, background: CellColor) -> Self {
        self.styled(self.style.with_background(background))
    }

    #[must_use]
    pub const fn with(self, mark: Mark) -> Self {
        self.styled(self.style.with(mark))
    }

    // With a line of this kind under it, in place of any it had.
    #[must_use]
    pub const fn with_underline(self, underline: Underline) -> Self {
        self.styled(self.style.with_underline(underline))
    }

    #[must_use]
    pub const fn of_kind(self, kind: CellKind) -> Self {
        Self { kind, ..self }
    }

    // The cell with another look, its character and its kind as
    // they were.
    #[must_use]
    pub const fn styled(self, style: Style) -> Self {
        Self { style, ..self }
    }

    #[must_use]
    pub const fn character(self) -> char {
        self.character
    }

    #[must_use]
    pub const fn foreground(self) -> CellColor {
        self.style.foreground()
    }

    #[must_use]
    pub const fn background(self) -> CellColor {
        self.style.background()
    }

    #[must_use]
    pub const fn has(self, mark: Mark) -> bool {
        self.style.has(mark)
    }

    #[must_use]
    pub const fn underline(self) -> Option<Underline> {
        self.style.underline()
    }

    #[must_use]
    pub const fn kind(self) -> CellKind {
        self.kind
    }

    #[must_use]
    pub const fn style(self) -> Style {
        self.style
    }

    // Nothing to draw: a space on the screen's own background. A
    // space with a background of its own is a part of a colored
    // bar, and so is one with a mark a space shows (swapped colors,
    // which stand it on the text's color; a line through it) or a
    // line under it. A space's foreground and
    // its other marks show nothing, so a program that writes such a
    // space and one that writes nothing leave cells that are both
    // blank. A spacer is the space it holds, and is blank or not as
    // any space is: what it is of a wide character is asked of its
    // kind.
    #[must_use]
    pub fn is_blank(self) -> bool {
        self.character == BLANK
            && matches!(self.style.background(), CellColor::Default)
            && !self.style.marks().show_on_a_space()
            && self.style.underline().is_none()
    }

    // Whether its character is drawn: a space has none to draw, and
    // hidden text is not to be seen. What is behind such a cell
    // still shows.
    #[must_use]
    pub fn shows_its_character(self) -> bool {
        self.character != BLANK && !self.style.marks().hide_the_character()
    }
}
