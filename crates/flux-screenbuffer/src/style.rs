use alacritty_terminal::term::cell::{Cell as LibraryCell, Flags};
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use flux_cells::{Ansi, Cell, CellColor};

use crate::constants::{MARKED, MARKS, UNDERLINES};
use crate::said_once::SaidOnce;

// A cell's color that no program can ask for is a bug, of the
// library's or of this file's, and is said: once a screen, by the
// first such cell. The rows are read at every frame, so a line for
// each cell each time would be thousands of lines a frame.
#[derive(Debug)]
pub(crate) struct Unasked(SaidOnce);

impl Unasked {
    pub(crate) const fn new() -> Self {
        Self(SaidOnce::new())
    }

    fn say(&self, named: NamedColor) {
        self.0.say(|| {
            log::error!(
                "a cell's color is the library's {named:?}, which no program can ask for: \
                 such cells are in the default color, and this screen says so no more"
            );
        });
    }
}

// The cell with the colors, the marks and the line under it that the
// library's has, each as the program asked for it. The library's names for the two default
// colors are not colors of the sixteen: text is in `Foreground`
// until a program colors it, and stands on `Background`.
pub(crate) fn styled(cell: Cell, theirs: &LibraryCell, unasked: &Unasked) -> Cell {
    let foreground = match theirs.fg {
        Color::Named(NamedColor::Foreground) => CellColor::Default,
        asked => color(asked, unasked),
    };
    let background = match theirs.bg {
        Color::Named(NamedColor::Background) => CellColor::Default,
        asked => color(asked, unasked),
    };
    let colored = cell.with_foreground(foreground).with_background(background);
    if !theirs.flags.intersects(MARKED) {
        return colored;
    }
    let marked = MARKS
        .iter()
        .filter(|(flag, _)| theirs.flags.contains(*flag))
        .fold(colored, |so_far, (_, mark)| so_far.with(*mark));
    underlined(marked, theirs.flags)
}

fn underlined(cell: Cell, flags: Flags) -> Cell {
    UNDERLINES
        .iter()
        .find(|(flag, _)| flags.contains(*flag))
        .map_or(cell, |(_, underline)| cell.with_underline(*underline))
}

// A color of the sixteen asked for by its name is the color of that
// number: one color, said one way.
fn color(asked: Color, unasked: &Unasked) -> CellColor {
    match asked {
        Color::Named(named) => sixteen(named).map_or_else(
            || {
                unasked.say(named);
                CellColor::Default
            },
            Ansi::color,
        ),
        Color::Indexed(index) => CellColor::Indexed(index),
        Color::Spec(rgb) => CellColor::Rgb {
            red: rgb.r,
            green: rgb.g,
            blue: rgb.b,
        },
    }
}

// The rest of the library's names are for whoever draws its cells
// (the cursor's color, a dim one of each), and no sequence puts one
// in a cell (`terminal_attribute`, `term/mod.rs`).
const fn sixteen(named: NamedColor) -> Option<Ansi> {
    match named {
        NamedColor::Black => Some(Ansi::Black),
        NamedColor::Red => Some(Ansi::Red),
        NamedColor::Green => Some(Ansi::Green),
        NamedColor::Yellow => Some(Ansi::Yellow),
        NamedColor::Blue => Some(Ansi::Blue),
        NamedColor::Magenta => Some(Ansi::Magenta),
        NamedColor::Cyan => Some(Ansi::Cyan),
        NamedColor::White => Some(Ansi::White),
        NamedColor::BrightBlack => Some(Ansi::BrightBlack),
        NamedColor::BrightRed => Some(Ansi::BrightRed),
        NamedColor::BrightGreen => Some(Ansi::BrightGreen),
        NamedColor::BrightYellow => Some(Ansi::BrightYellow),
        NamedColor::BrightBlue => Some(Ansi::BrightBlue),
        NamedColor::BrightMagenta => Some(Ansi::BrightMagenta),
        NamedColor::BrightCyan => Some(Ansi::BrightCyan),
        NamedColor::BrightWhite => Some(Ansi::BrightWhite),
        NamedColor::Foreground
        | NamedColor::Background
        | NamedColor::Cursor
        | NamedColor::DimBlack
        | NamedColor::DimRed
        | NamedColor::DimGreen
        | NamedColor::DimYellow
        | NamedColor::DimBlue
        | NamedColor::DimMagenta
        | NamedColor::DimCyan
        | NamedColor::DimWhite
        | NamedColor::BrightForeground
        | NamedColor::DimForeground => None,
    }
}
