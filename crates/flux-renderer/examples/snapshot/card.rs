use flux_color::Color;
use std::ops::{Range, RangeInclusive};

use flux_drawlist::{Cell, CellGrid, CellRow, DrawList, Fill, Outline};
use flux_font::CellSize;
use flux_math::{Rect, Size};

use crate::{Scene, TERMINAL_SIZE};

// A terminal's test card: every cell of an 80 by 24 grid, each
// character and each fill placed by its column and its row alone, so
// a column that slips or a row that does not meet the next is plain
// to see. The paper is the grid's own, a fill a row: a gap between
// two rows would show the page through it.
const COLUMNS: u16 = 80;
const ROWS: u16 = 24;
const MARGIN: f32 = 20.0;
const PAGE: Color = Color::new(0.74, 0.77, 0.82, 1.0);
const PAPER: Color = Color::new(0.99, 0.98, 0.95, 1.0);
const INK: Color = Color::new(0.16, 0.17, 0.21, 1.0);
const RULER: Color = Color::new(0.8, 0.1, 0.1, 1.0);
const ROW_NUMBER: Color = Color::new(0.45, 0.47, 0.52, 1.0);
const LOOK: Color = Color::new(0.1, 0.45, 0.2, 1.0);
const BLOCK: Color = Color::new(0.2, 0.5, 1.0, 1.0);
// Under every tenth column's left edge, from the cell alone: the
// ruler's figure and every character under it start on this line.
const TENTH_COLUMN: Color = Color::new(0.8, 0.1, 0.1, 0.35);
const TENTH: u16 = 10;
// Two points, and the margin, are whole pixels at scales 1, 1.5 and
// 2, so this line of the view's does not lie over the grid's edge.
const EDGE: Outline = Outline {
    width: 2.0,
    color: RULER,
};
// One row of full blocks, and under it every block element in turn,
// from the first again after the last: each is to fill its part of
// its cell, so no paper shows in the first row, nor between it and
// what reaches the top of the second. And one column of fills, a
// cell each, which the full blocks are to match.
const BLOCK_ROW: u16 = 12;
const EVERY_BLOCK_ROW: u16 = 13;
const BLOCK_ELEMENTS: RangeInclusive<char> = '\u{2580}'..='\u{259f}';
const FILLED_COLUMN: u16 = 45;
// Two rows of every box drawing character in turn, from the first
// again after the last. The three diagonals are the font's.
const EVERY_LINE_ROWS: Range<u16> = 21..23;
const BOX_DRAWING: RangeInclusive<char> = '\u{2500}'..='\u{257f}';
// Behind a run of characters, as a selection is: one fill.
const SELECTED: Color = Color::new(1.0, 0.85, 0.3, 1.0);
const SELECTED_ROW: u16 = 6;
const SELECTED_COLUMNS: Range<u16> = 10..30;
// Behind every other character of a row, a cell each.
const MARKED: Color = Color::new(0.55, 0.85, 0.6, 1.0);
const MARKED_ROW: u16 = 8;
const MARKED_COLUMNS: Range<u16> = 10..30;
// Squares of two colors by turns, a cell each: every one meets four
// others.
const CHECKED: [Color; 2] = [
    Color::new(0.2, 0.5, 1.0, 1.0),
    Color::new(0.95, 0.6, 0.2, 1.0),
];
const CHECKED_ROWS: Range<u16> = 15..21;
const CHECKED_COLUMNS: Range<u16> = 56..74;
// Rows 2, 3 and 4 hold ten columns of each of the other three looks.
const LOOK_ROWS: Range<u16> = 2..5;
const BOLD_COLUMNS: Range<u16> = 10..20;
const ITALIC_COLUMNS: Range<u16> = 30..40;
const BOLD_ITALIC_COLUMNS: Range<u16> = 50..60;
const FIGURES: [char; 10] = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
const LETTERS: [char; 10] = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j'];
// The card is cut half a cell short of its last column and its last
// row, to show the clip: the line round it is where it would end.
const CUT: f32 = 0.5;

pub(crate) fn scene(cell: CellSize) -> Scene {
    let grid = Rect::new(
        MARGIN,
        MARGIN,
        f32::from(COLUMNS) * cell.width,
        f32::from(ROWS) * cell.height,
    );
    let shown = Rect::new(
        MARGIN,
        MARGIN,
        (f32::from(COLUMNS) - CUT) * cell.width,
        (f32::from(ROWS) - CUT) * cell.height,
    );
    let mut list = DrawList::new();
    list.clip(shown, |card| {
        card.cell_grid(CellGrid {
            origin: grid.origin,
            size: TERMINAL_SIZE,
            rows: (0..ROWS).map(row).collect(),
            fills: fills(),
        });
        for column in (0..=COLUMNS).step_by(usize::from(TENTH)) {
            let left = f32::from(column).mul_add(cell.width, grid.origin.x);
            card.rect(
                Rect::new(left, grid.origin.y, 1.0, grid.size.height),
                TENTH_COLUMN,
            );
        }
    });
    let round_the_grid = Rect::new(
        grid.origin.x - EDGE.width,
        grid.origin.y - EDGE.width,
        2.0_f32.mul_add(EDGE.width, grid.size.width),
        2.0_f32.mul_add(EDGE.width, grid.size.height),
    );
    list.outlined(
        round_the_grid,
        0.0,
        Color::new(0.0, 0.0, 0.0, 0.0),
        Some(EDGE),
    );
    Scene {
        size: Size::new(
            2.0_f32.mul_add(MARGIN, grid.size.width),
            2.0_f32.mul_add(MARGIN, grid.size.height),
        ),
        background: PAGE,
        list,
    }
}

fn row(row: u16) -> CellRow {
    CellRow {
        row,
        cells: (0..COLUMNS)
            .filter_map(|column| cell_at(row, column))
            .collect(),
    }
}

// Later fills lie over earlier ones, and all of them under every
// character.
fn fills() -> Vec<Fill> {
    let paper = (0..ROWS).map(|row| Fill::new(row, 0..COLUMNS, PAPER));
    let selected = Fill::new(SELECTED_ROW, SELECTED_COLUMNS, SELECTED);
    let marked = MARKED_COLUMNS
        .step_by(2)
        .map(|column| Fill::new(MARKED_ROW, column..column + 1, MARKED));
    let down = (0..ROWS).map(|row| Fill::new(row, FILLED_COLUMN..FILLED_COLUMN + 1, BLOCK));
    let checked = CHECKED_ROWS.flat_map(|row| {
        CHECKED_COLUMNS.map(move |column| {
            let color = if (row + column).is_multiple_of(2) {
                CHECKED[0]
            } else {
                CHECKED[1]
            };
            Fill::new(row, column..column + 1, color)
        })
    });
    paper
        .chain([selected])
        .chain(marked)
        .chain(down)
        .chain(checked)
        .collect()
}

// None: the cell after a row's number is empty, as is each cell of
// the filled column and of the squares, and so is not in its row at
// all.
fn cell_at(row: u16, column: u16) -> Option<Cell> {
    let in_a_square = CHECKED_ROWS.contains(&row) && CHECKED_COLUMNS.contains(&column);
    if in_a_square || column == FILLED_COLUMN {
        return None;
    }
    if row == BLOCK_ROW {
        return Some(Cell::new(column, '█', BLOCK));
    }
    if row == EVERY_BLOCK_ROW {
        let block = BLOCK_ELEMENTS.cycle().nth(usize::from(column))?;
        return Some(Cell::new(column, block, INK));
    }
    if EVERY_LINE_ROWS.contains(&row) {
        let at = (row - EVERY_LINE_ROWS.start) * COLUMNS + column;
        let line = BOX_DRAWING.cycle().nth(usize::from(at))?;
        return Some(Cell::new(column, line, INK));
    }
    if row == 0 {
        return Some(ruler(column));
    }
    match column {
        0 => Some(Cell::new(column, figure(row / TENTH), ROW_NUMBER)),
        1 => Some(Cell::new(column, figure(row), ROW_NUMBER)),
        2 => None,
        _ => Some(patterned(row, column)),
    }
}

// A figure at every tenth column, which ten it is, and a cross at
// every fifth.
fn ruler(column: u16) -> Cell {
    if column.is_multiple_of(TENTH) {
        Cell::new(column, figure(column / TENTH), RULER).bold()
    } else if column.is_multiple_of(TENTH / 2) {
        Cell::new(column, '+', RULER)
    } else {
        Cell::new(column, '-', RULER)
    }
}

// Each column holds the last figure of its number on every other row,
// and the letter that stands for it on the rows between: down a
// column the same two characters, one above the other.
fn patterned(row: u16, column: u16) -> Cell {
    let character = if row.is_multiple_of(2) {
        figure(column)
    } else {
        one_of(LETTERS, column)
    };
    if !LOOK_ROWS.contains(&row) {
        return Cell::new(column, character, INK);
    }
    let look = Cell::new(column, character, LOOK);
    if BOLD_COLUMNS.contains(&column) {
        look.bold()
    } else if ITALIC_COLUMNS.contains(&column) {
        look.italic()
    } else if BOLD_ITALIC_COLUMNS.contains(&column) {
        look.bold().italic()
    } else {
        Cell::new(column, character, INK)
    }
}

fn figure(number: u16) -> char {
    one_of(FIGURES, number)
}

fn one_of(characters: [char; 10], number: u16) -> char {
    characters
        .get(usize::from(number % TENTH))
        .copied()
        .unwrap_or(' ')
}
