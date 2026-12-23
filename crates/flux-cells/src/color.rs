// A color as a program asked for it, and not yet one to draw: what
// the default is, and what each of the first sixteen is, is the
// theme's to say when the cell is drawn. So a theme changed later
// recolors what is already on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CellColor {
    // The text's own color where it is a foreground, the screen's
    // where it is a background.
    #[default]
    Default,
    // One of the 256, by its number. A program that asks for red by
    // its name (`CSI 31 m`) and one that asks for color 1 of the
    // 256 ask for one color, so there is one way to say it.
    Indexed(u8),
    Rgb {
        red: u8,
        green: u8,
        blue: u8,
    },
}

// Names for the first sixteen of the 256: eight, and the bright one
// of each. No cell holds one: a name is turned into its color
// (`color`, or `CellColor::from`), for whoever writes a color by
// hand and reads it better by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ansi {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
}

impl Ansi {
    pub const ALL: [Self; 16] = [
        Self::Black,
        Self::Red,
        Self::Green,
        Self::Yellow,
        Self::Blue,
        Self::Magenta,
        Self::Cyan,
        Self::White,
        Self::BrightBlack,
        Self::BrightRed,
        Self::BrightGreen,
        Self::BrightYellow,
        Self::BrightBlue,
        Self::BrightMagenta,
        Self::BrightCyan,
        Self::BrightWhite,
    ];

    #[must_use]
    pub const fn color(self) -> CellColor {
        CellColor::Indexed(self.number())
    }

    // Which of the 256 it is, and its place among a theme's
    // sixteen: a bright color is eight after its plain one.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Black => 0,
            Self::Red => 1,
            Self::Green => 2,
            Self::Yellow => 3,
            Self::Blue => 4,
            Self::Magenta => 5,
            Self::Cyan => 6,
            Self::White => 7,
            Self::BrightBlack => 8,
            Self::BrightRed => 9,
            Self::BrightGreen => 10,
            Self::BrightYellow => 11,
            Self::BrightBlue => 12,
            Self::BrightMagenta => 13,
            Self::BrightCyan => 14,
            Self::BrightWhite => 15,
        }
    }
}

impl From<Ansi> for CellColor {
    fn from(ansi: Ansi) -> Self {
        ansi.color()
    }
}
