//! Struck-through text (SGR 9): the line through the middle of it.
//! (That it is two cells long through a wide character is tested
//! with the line under one, in `cells.rs`.)

use super::cells::{INK, PAPER, cell, cells_box, dimmed, paper_grid, view};
use super::pixels::{bounds_of, has_color, ink_in, renderer};
use flux_types::{CellFlags, num};

/// A line is drawn through a struck cell, in the text's color, from
/// one side of the cell to the other. At this line height the
/// middle of the small letters, where it goes, is near the cell's.
#[test]
fn a_struck_cell_has_a_line_through_its_middle() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let metrics = renderer.cell_metrics();
    let mut grid = paper_grid();
    // No character, so the only ink is the line.
    grid.set(1, 2, cell(' ', CellFlags::STRIKE));
    renderer.set_pane_grid(1, &grid, view(false));
    let frame = renderer.capture().unwrap();
    let line = bounds_of(&frame, INK).expect("a line");
    let [x0, y0, x1, y1] = <[u32; 4]>::from(line).map(num::f32_from_u32);
    assert!((x0 - 2.0 * metrics.width).abs() <= 1.0, "from cell 2: {x0}");
    assert!((x1 - 3.0 * metrics.width).abs() <= 1.5, "to its end: {x1}");
    let middle = metrics.height * 1.5;
    let line = f32::midpoint(y0, y1 + 1.0);
    assert!((line - middle).abs() <= 1.5, "at {line}, middle {middle}");
    assert!(y1 - y0 < 3.0, "a thin line: rows {y0} to {y1}");
}

/// The line through dim text is dim as the text is, and hidden text
/// has no line: it shows its background and nothing else.
#[test]
fn the_line_is_dim_with_dim_text_and_absent_from_hidden_text() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let mut grid = paper_grid();
    grid.set(0, 2, cell(' ', CellFlags::STRIKE | CellFlags::DIM));
    grid.set(2, 2, cell('g', CellFlags::STRIKE | CellFlags::HIDDEN));
    renderer.set_pane_grid(1, &grid, view(false));
    let frame = renderer.capture().unwrap();
    let (dim, size) = cells_box(&renderer, 2, 0, 1);
    assert!(has_color(&frame, dim, size, dimmed(INK, PAPER)), "dim line");
    assert!(!has_color(&frame, dim, size, INK), "no full line");
    let (hidden, size) = cells_box(&renderer, 2, 2, 1);
    assert!(!ink_in(&frame, hidden, size, PAPER), "hidden: no line");
}
