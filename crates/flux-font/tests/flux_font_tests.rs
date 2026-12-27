// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_font::{CellSize, Face, Font, Measure, Slant, Weight};
use flux_math::{GridSize, Size};

const CELL: CellSize = CellSize {
    width: 8.0,
    height: 16.0,
};

const fn grid(columns: u16, rows: u16) -> GridSize {
    GridSize { columns, rows }
}

#[test]
fn a_plain_word_is_as_heavy_as_the_plain_words_are_and_one_that_stood_out_a_step_heavier() {
    use Weight::{Bold, Regular, Semibold};
    for (word, plain, drawn) in [
        (Regular, Regular, Regular),
        (Semibold, Regular, Semibold),
        (Bold, Regular, Bold),
        (Regular, Semibold, Semibold),
        (Semibold, Semibold, Bold),
        (Bold, Semibold, Bold),
        (Regular, Bold, Bold),
        (Semibold, Bold, Bold),
        (Bold, Bold, Bold),
    ] {
        assert_eq!(word.among(plain), drawn, "{word:?} among {plain:?}");
    }
}

// A measurer whose cell is `CELL` at any size, and nothing else.
#[derive(Debug)]
struct FixedCell;

impl Measure for FixedCell {
    fn width(&self, _content: &str, _font: Font) -> f32 {
        0.0
    }

    fn cell(&self, _size: f32) -> CellSize {
        CELL
    }
}

#[test]
fn a_font_of_flux_s_own_screens_is_upright() {
    assert_eq!(
        Font::ui(13.0, Weight::Semibold),
        Font {
            face: Face::Ui,
            size: 13.0,
            weight: Weight::Semibold,
            slant: Slant::Upright,
        }
    );
}

#[test]
fn a_line_of_flux_s_own_screens_is_three_tenths_taller_than_its_font() {
    let font = Font::ui(13.0, Weight::Regular);
    assert!((FixedCell.line_height(font) - 16.9).abs() < 1e-4);
}

// 1.3 times the size would be 18.2: the settings say how far apart
// the terminal's lines are, and the cell holds that.
#[test]
fn a_line_in_the_terminal_s_face_is_as_tall_as_the_cell_whatever_its_look() {
    for (weight, slant) in [
        (Weight::Regular, Slant::Upright),
        (Weight::Bold, Slant::Italic),
    ] {
        let font = Font {
            face: Face::Mono,
            size: 14.0,
            weight,
            slant,
        };
        assert!((FixedCell.line_height(font) - CELL.height).abs() < f32::EPSILON);
    }
}

#[test]
fn a_room_holds_its_whole_cells_and_no_part_of_one() {
    assert_eq!(CELL.fit(Size::new(640.0, 384.0)), grid(80, 24));
    assert_eq!(CELL.fit(Size::new(647.9, 399.9)), grid(80, 24));
    assert_eq!(CELL.fit(Size::new(639.0, 383.0)), grid(79, 23));
}

#[test]
fn a_room_smaller_than_one_cell_holds_none() {
    assert_eq!(CELL.fit(Size::new(7.9, 15.9)), grid(0, 0));
    assert_eq!(CELL.fit(Size::new(100.0, 15.9)), grid(12, 0));
    assert_eq!(CELL.fit(Size::new(0.0, 0.0)), grid(0, 0));
}

#[test]
fn a_room_of_no_size_or_less_than_none_holds_no_cells() {
    assert_eq!(CELL.fit(Size::new(-640.0, -384.0)), grid(0, 0));
    assert_eq!(CELL.fit(Size::new(f32::NAN, f32::NAN)), grid(0, 0));
}

#[test]
fn a_cell_of_no_size_fits_nowhere() {
    let room = Size::new(640.0, 384.0);
    for width in [0.0, -8.0, f32::NAN, f32::INFINITY] {
        let cell = CellSize {
            width,
            height: 16.0,
        };
        assert_eq!(cell.fit(room), grid(0, 24), "a cell {width} wide");
    }
    let flat = CellSize {
        width: 8.0,
        height: 0.0,
    };
    assert_eq!(flat.fit(room), grid(80, 0));
}

#[test]
fn a_room_past_what_a_grid_can_count_holds_the_most_it_can() {
    let endless = Size::new(f32::INFINITY, 1.0e9);
    assert_eq!(CELL.fit(endless), grid(u16::MAX, u16::MAX));
}

// Menlo's cell at a scale of 1.5 is 13 pixels, 8.666… points, which
// no f32 holds exactly. A room of whole cells, turned from pixels to
// points as a window's size is, divides to a hair under the count
// for nearly half the counts from 1 to 1000: each must still hold
// them all.
#[test]
fn a_room_of_whole_cells_holds_them_all_where_a_cell_is_no_whole_number_of_points() {
    for (pixels, scale) in [(13.0_f32, 1.5_f32), (17.0, 2.0), (1.0, 1.25), (7.0, 1.75)] {
        let side = pixels / scale;
        let cell = CellSize {
            width: side,
            height: side,
        };
        for count in 1_u16..=1000 {
            let room_side = f32::from(count) * pixels / scale;
            let room = Size::new(room_side, room_side);
            assert_eq!(cell.fit(room), grid(count, count), "{pixels} px at {scale}");
        }
    }
}

#[test]
fn a_room_a_tenth_of_a_cell_short_of_one_more_does_not_hold_it() {
    assert_eq!(CELL.fit(Size::new(639.2, 383.0)), grid(79, 23));
}
