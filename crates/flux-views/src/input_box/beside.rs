use std::ops::Range;

use flux_cells::{Ansi, Cell, CellKind};
use flux_color::Color;
use flux_theme::Theme;

use super::CellsOf;
use crate::constants::CUT_MARK;

// What a part of a line is, for its color: whoever knows the shell and the
// disk says so (`BoxShown`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    // A command there is, and one there is not.
    Runs,
    Missing,
    Option,
    Quoted,
    Variable,
    // What joins two commands, or names a file for one.
    Sign,
    Comment,
    // The box's own.
    Plain,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Painted {
    // In bytes of the text.
    pub at: Range<usize>,
    pub ink: Ink,
    // It names something on the disk, and has a line under it.
    pub is_there: bool,
}

impl Ink {
    // The old Flux's.
    pub(super) fn color(self, theme: &Theme) -> Color {
        let ansi = |color: Ansi| theme.indexed(color.number());
        match self {
            Self::Runs => ansi(Ansi::Green),
            Self::Missing => ansi(Ansi::Red),
            Self::Option => ansi(Ansi::Cyan),
            Self::Quoted => ansi(Ansi::Yellow),
            Self::Variable => ansi(Ansi::Magenta),
            Self::Sign => theme.ui.accent,
            Self::Comment => theme.ui.input_dim,
            Self::Plain => theme.ui.input_text,
        }
    }
}

// As much of the first line of what is offered as so many columns hold, with a
// mark after it where that is not all.
pub(super) fn offered_cells(offered: &str, columns: usize, cells_of: CellsOf) -> Vec<Cell> {
    let (first, goes_on) = offered
        .split_once('\n')
        .map_or((offered, false), |(first, _)| (first, true));
    let some: String = first.chars().take(columns + 1).collect();
    let mut cells = cells_of(&some.replace('\t', " "));
    if cells.len() <= columns && !goes_on {
        return cells;
    }
    let Some(before_the_mark) = columns.checked_sub(1) else {
        return Vec::new();
    };
    cells.truncate(before_the_mark);
    let _half = cells.pop_if(|last| last.kind() == CellKind::Wide);
    cells.push(Cell::new(CUT_MARK));
    cells
}
