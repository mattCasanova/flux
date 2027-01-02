use flux_cells::{Cell, CellColor, Underline};
use flux_core_screenbuffer::{Cell as CoreCell, Look, Marks, Paint, Underline as CoreUnderline};

use crate::constants::{MARKS, NAMED_COLORS};
use crate::said_once::SaidOnce;

// A named color past the sixteen a program can ask for. No sequence
// leaves one on a cell, so one found is a bug, of the core's or of
// this file's, and is said: once a screen, as the rows are read at
// every frame.
#[derive(Debug)]
pub(crate) struct Unasked(SaidOnce);

impl Unasked {
    pub(crate) const fn new() -> Self {
        Self(SaidOnce::new())
    }

    fn say(&self, named: u8) {
        self.0.say(|| {
            log::error!(
                "a cell's color is named {named}, which no program can ask for: \
                 such cells are in the default color, and this screen says so no more"
            );
        });
    }
}

// Flux's cell in the colors and the marks of the core's.
pub(crate) fn styled(cell: Cell, theirs: CoreCell, unasked: &Unasked) -> Cell {
    let look = theirs.look();
    if look == Look::default() {
        return cell;
    }
    let colored = cell
        .with_foreground(color(look.foreground, unasked))
        .with_background(color(look.background, unasked));
    let marked = if look.marks == Marks::NONE {
        colored
    } else {
        MARKS
            .iter()
            .filter(|(bit, _)| look.marks.has(*bit))
            .fold(colored, |so_far, (_, mark)| so_far.with(*mark))
    };
    match underline(look.underline) {
        Some(underline) => marked.with_underline(underline),
        None => marked,
    }
}

const fn underline(theirs: CoreUnderline) -> Option<Underline> {
    match theirs {
        CoreUnderline::None => None,
        CoreUnderline::Single => Some(Underline::Single),
        CoreUnderline::Double => Some(Underline::Double),
        CoreUnderline::Curly => Some(Underline::Curly),
        CoreUnderline::Dotted => Some(Underline::Dotted),
        CoreUnderline::Dashed => Some(Underline::Dashed),
    }
}

fn color(asked: Paint, unasked: &Unasked) -> CellColor {
    match asked {
        Paint::Default => CellColor::Default,
        Paint::Named(named) if named < NAMED_COLORS => CellColor::Indexed(named),
        Paint::Named(named) => {
            unasked.say(named);
            CellColor::Default
        }
        Paint::Indexed(index) => CellColor::Indexed(index),
        Paint::Rgb { red, green, blue } => CellColor::Rgb { red, green, blue },
    }
}
