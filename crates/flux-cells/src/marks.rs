use std::fmt;

// What a program asked of a cell's text besides its colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    Bold,
    Italic,
    Dim,
    // Its two colors, each in the other's place.
    Inverse,
    // Its character is there, to be copied, and is not to be seen.
    Hidden,
    // A line through its text.
    Struck,
}

impl Mark {
    pub const ALL: [Self; 6] = [
        Self::Bold,
        Self::Italic,
        Self::Dim,
        Self::Inverse,
        Self::Hidden,
        Self::Struck,
    ];

    const fn bit(self) -> u8 {
        match self {
            Self::Bold => 1,
            Self::Italic => 1 << 1,
            Self::Dim => 1 << 2,
            Self::Inverse => 1 << 3,
            Self::Hidden => 1 << 4,
            Self::Struck => 1 << 5,
        }
    }

    // Whether a space shows the mark. A space has no ink, so a mark
    // that only changes the ink shows nothing on one. Swapped
    // colors do: they put the text's color behind the space. And
    // a line through the text does: it is drawn across the gaps
    // between words as across the words. The one place that says
    // so, for whoever asks whether a cell is blank and for whoever
    // draws one.
    const fn shows_on_a_space(self) -> bool {
        match self {
            Self::Bold | Self::Italic | Self::Dim | Self::Hidden => false,
            Self::Inverse | Self::Struck => true,
        }
    }

    // Whether the mark keeps a cell's character from being drawn.
    const fn hides_the_character(self) -> bool {
        match self {
            Self::Bold | Self::Italic | Self::Dim | Self::Inverse | Self::Struck => false,
            Self::Hidden => true,
        }
    }
}

// A cell's marks, a bit each: six of them in one byte, so that a
// cell with its colors is sixteen bytes and not twenty.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Marks(u8);

impl Marks {
    pub(crate) const NONE: Self = Self(0);

    pub(crate) const fn with(self, mark: Mark) -> Self {
        Self(self.0 | mark.bit())
    }

    pub(crate) const fn has(self, mark: Mark) -> bool {
        self.0 & mark.bit() != 0
    }

    pub(crate) fn show_on_a_space(self) -> bool {
        self.held().any(Mark::shows_on_a_space)
    }

    pub(crate) fn hide_the_character(self) -> bool {
        self.held().any(Mark::hides_the_character)
    }

    fn held(self) -> impl Iterator<Item = Mark> {
        Mark::ALL.into_iter().filter(move |mark| self.has(*mark))
    }
}

// By name, as a failed test is read by a person.
impl fmt::Debug for Marks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.held()).finish()
    }
}
