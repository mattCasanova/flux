//! Color emoji in a pane: drawn, in their own colors, two cells wide.

use super::cells::{CURSOR, INK, PAPER, cell, cells_box, paper_grid, renderer_with_cursor, view};
use super::pixels::{close, ink_in, rgba};
use flux_renderer::{CursorStyle, Frame, Renderer};
use flux_types::{CellFlags, Color, TerminalGrid, num};

/// A grid with the smiling face U+1F642 at row 1, columns 2 and 3.
fn face_grid(flags: CellFlags) -> TerminalGrid {
    let mut grid = paper_grid();
    grid.set(1, 2, cell('\u{1F642}', flags | CellFlags::WIDE_CHAR));
    grid.set(1, 3, cell(' ', flags | CellFlags::WIDE_SPACER));
    grid
}

/// How many pixels of the cell (`col`, row 1) are the yellow of the
/// face: much red, much green, little blue. Neither the text's
/// color (green), the background's (red) nor the cursor's (blue)
/// counts.
fn yellow_in(renderer: &Renderer, frame: &Frame, col: usize) -> usize {
    let ([x, y], [w, h]) = cells_box(renderer, col, 1, 1);
    let across = num::u32_from_f32(x.ceil())..num::u32_from_f32((x + w).floor());
    let down = num::u32_from_f32(y.ceil())..num::u32_from_f32((y + h).floor());
    down.flat_map(|py| across.clone().map(move |px| (px, py)))
        .filter(|&(px, py)| {
            let [red, green, blue, _] = frame.pixel(px, py);
            red > 200 && green > 150 && blue < 120
        })
        .count()
}

/// Whether any pixel of the frame is `color`.
fn anywhere(frame: &Frame, color: Color) -> bool {
    (0..frame.height).any(|y| (0..frame.width).any(|x| close(frame.pixel(x, y), rgba(color))))
}

/// A color emoji is drawn, in its own colors and not the text's, in
/// both its cells. (It used to draw nothing: the atlas held one
/// channel and a color glyph was left out.)
#[test]
fn a_color_emoji_is_drawn_in_its_own_colors_two_cells_wide() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    renderer.set_pane_grid(1, &face_grid(CellFlags::empty()), view(false));
    let frame = renderer.capture().unwrap();
    let (left, one) = cells_box(&renderer, 2, 1, 1);
    let (right, _) = cells_box(&renderer, 3, 1, 1);
    assert!(ink_in(&frame, left, one, PAPER), "the left half");
    assert!(ink_in(&frame, right, one, PAPER), "the right half");
    // The face is as wide as the text is high, like any wide
    // character: most of its first cell and part of its second.
    let area = num::usize_from_f32(one[0] * one[1]);
    let (first, second) = (
        yellow_in(&renderer, &frame, 2),
        yellow_in(&renderer, &frame, 3),
    );
    assert!(first * 4 > area, "the first cell: {first} of {area}");
    assert!(second * 8 > area, "the second cell: {second} of {area}");
    assert!(!anywhere(&frame, INK), "not in the text's color");
    // The cells beside it hold nothing of it.
    let (before, _) = cells_box(&renderer, 1, 1, 1);
    let (after, _) = cells_box(&renderer, 4, 1, 1);
    assert!(!ink_in(&frame, before, one, PAPER), "the cell before");
    assert!(!ink_in(&frame, after, one, PAPER), "the cell after");
}

/// Under the block cursor, and bold, italic or dim, the emoji keeps
/// its own colors: it has no text color to invert or weaken.
#[test]
fn a_color_emoji_keeps_its_colors_under_the_cursor_and_in_every_style() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    let plain = {
        renderer.set_pane_grid(1, &face_grid(CellFlags::empty()), view(false));
        let frame = renderer.capture().unwrap();
        yellow_in(&renderer, &frame, 2)
    };
    assert!(plain > 0, "the plain face is yellow");
    for flags in [CellFlags::BOLD, CellFlags::ITALIC, CellFlags::DIM] {
        renderer.set_pane_grid(1, &face_grid(flags), view(false));
        let frame = renderer.capture().unwrap();
        assert_eq!(yellow_in(&renderer, &frame, 2), plain, "{flags:?}");
    }
    let mut grid = face_grid(CellFlags::empty());
    grid.cursor = Some((2, 1));
    renderer.set_cursor(CursorStyle::Block, true);
    renderer.set_pane_grid(1, &grid, view(true));
    let frame = renderer.capture().unwrap();
    assert_eq!(yellow_in(&renderer, &frame, 2), plain, "under the cursor");
    let (corner, _) = cells_box(&renderer, 2, 1, 1);
    let at = [corner[0] + 1.0, corner[1] + 1.0].map(num::u32_from_f32);
    assert!(
        close(frame.pixel(at[0], at[1]), rgba(CURSOR)),
        "on the block"
    );
}
