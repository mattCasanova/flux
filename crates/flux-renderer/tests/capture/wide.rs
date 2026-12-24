use flux_drawlist::{Cell, CellRow, Fill};
use flux_math::PixelSize;
use flux_renderer::Frame;

use crate::helpers::{
    BLACK, BLUE, BLUE_INK, NEAREST, WHITE, area, drawn, faces, has_wide, in_cell, is_inked, row_of,
};

// Every Mac has a font with it, though none that is monospace.
const WIDE: char = '世';

fn row(cells: Vec<Cell>) -> Vec<CellRow> {
    vec![CellRow { row: 0, cells }]
}

// The grid's one row from top to foot, `columns` of it from `first`.
fn cells_of(frame: &Frame, cell: PixelSize, first: u32, columns: u32) -> Vec<Option<[u8; 4]>> {
    let left = NEAREST + first * cell.width;
    area(
        frame,
        left..left + columns * cell.width,
        NEAREST..NEAREST + cell.height,
    )
}

fn is_blank(pixels: &[Option<[u8; 4]>]) -> bool {
    pixels.iter().all(|pixel| *pixel == Some(WHITE))
}

// Beside its cells there is no ink above or below them either.
#[track_caller]
fn assert_ink_only_in(frame: &Frame, cell: PixelSize, columns: u32, what: &str) {
    for y in 0..frame.height() {
        for x in 0..frame.width() {
            let inside = in_cell(x, y, cell).is_some_and(|at| at.column < columns && at.row == 0);
            if !inside {
                assert_eq!(frame.pixel(x, y), Some(WHITE), "{what}: pixel {x}, {y}");
            }
        }
    }
}

#[test]
fn a_wide_character_s_ink_is_in_its_two_cells_and_nowhere_else() {
    if !has_wide(WIDE) {
        return;
    }
    for face in faces() {
        for look in [|cell: Cell| cell, |cell: Cell| cell.bold().italic()] {
            let cells = row(vec![look(Cell::new(0, WIDE, BLACK).within(2))]);
            let Some((frame, cell)) = drawn(face, (3, 1), cells, Vec::new()) else {
                return;
            };
            assert_ink_only_in(&frame, cell, 2, &format!("{face:?}"));
            for column in 0..2 {
                let ink = cells_of(&frame, cell, column, 1);
                assert!(!is_blank(&ink), "column {column}, {face:?}");
            }
        }
    }
}

// `世` leaves room in its two cells, so it does not show that they
// cut it. No character every Mac has is wider, so two stand in for
// one: shaped as one cell's text, they are four cells of ink.
#[test]
fn ink_wider_than_its_two_cells_is_cut_at_their_edge() {
    if !has_wide(WIDE) {
        return;
    }
    for face in faces() {
        let two = Cell::new(0, format!("{WIDE}{WIDE}").as_str(), BLACK);
        let Some((free, cell)) = drawn(face, (5, 1), row(vec![two.clone()]), Vec::new()) else {
            return;
        };
        let Some((cut, _)) = drawn(face, (5, 1), row(vec![two.within(2)]), Vec::new()) else {
            return;
        };
        assert!(!is_blank(&cells_of(&free, cell, 2, 1)), "{face:?}");
        assert_ink_only_in(&cut, cell, 2, &format!("{face:?}"));
        assert_eq!(
            cells_of(&cut, cell, 0, 2),
            cells_of(&free, cell, 0, 2),
            "{face:?}"
        );
    }
}

#[test]
fn the_letter_after_a_wide_character_is_where_it_is_after_two_letters() {
    if !has_wide(WIDE) {
        return;
    }
    for face in faces() {
        let after_a_wide_one = row(vec![
            Cell::new(0, WIDE, BLACK).within(2),
            Cell::new(2, 'x', BLACK),
        ]);
        let after_two = vec![row_of(0, "abx", BLACK)];
        let Some((wide, cell)) = drawn(face, (3, 1), after_a_wide_one, Vec::new()) else {
            return;
        };
        let Some((letters, _)) = drawn(face, (3, 1), after_two, Vec::new()) else {
            return;
        };
        let letter = cells_of(&wide, cell, 2, 1);
        assert!(!is_blank(&letter), "{face:?}");
        assert_eq!(letter, cells_of(&letters, cell, 2, 1), "{face:?}");
    }
}

#[test]
fn a_cut_wide_character_is_its_first_half_and_nothing_past_its_cell() {
    if !has_wide(WIDE) {
        return;
    }
    for face in faces() {
        let of = |columns| row(vec![Cell::new(0, WIDE, BLACK).within(columns)]);
        let Some((cut, cell)) = drawn(face, (3, 1), of(1), Vec::new()) else {
            return;
        };
        let Some((whole, _)) = drawn(face, (3, 1), of(2), Vec::new()) else {
            return;
        };
        assert_ink_only_in(&cut, cell, 1, &format!("{face:?}"));
        let half = cells_of(&cut, cell, 0, 1);
        assert!(!is_blank(&half), "{face:?}");
        assert_eq!(half, cells_of(&whole, cell, 0, 1), "{face:?}");
    }
}

// The character in the block's own color, so that ink of it past
// the block would show, and a pixel the block missed too.
#[test]
fn a_block_of_two_cells_under_a_wide_character_is_every_pixel_of_both_and_no_more() {
    for face in faces() {
        let cells = row(vec![Cell::new(1, WIDE, BLUE_INK).within(2)]);
        let block = vec![Fill::new(0, 1..3, BLUE_INK)];
        let Some((frame, cell)) = drawn(face, (4, 1), cells, block) else {
            return;
        };
        let both = cells_of(&frame, cell, 1, 2);
        assert!(both.iter().all(|pixel| *pixel == Some(BLUE)), "{face:?}");
        assert!(is_blank(&cells_of(&frame, cell, 0, 1)), "{face:?}");
        assert!(is_blank(&cells_of(&frame, cell, 3, 1)), "{face:?}");
        let below = NEAREST + cell.height;
        assert!(!is_inked(&frame, 0..frame.width(), 0..NEAREST), "{face:?}");
        assert!(
            !is_inked(&frame, 0..frame.width(), below..frame.height()),
            "{face:?}"
        );
    }
}
