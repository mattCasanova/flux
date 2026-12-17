//! A wide character (CJK) where Flux lays text out itself, a cell a
//! character: the input box and the sticky header. It takes two
//! cells there as it does in the grid.

use super::cells::{CURSOR, paper_grid, renderer_with_cursor, view};
use super::pixels::{WIDTH, bounds_of};
use flux_renderer::{CursorStyle, Frame, InputBar, Renderer};
use flux_types::{StickyHeader, num};

/// Columns before the text in both: the prompt, or the header's mark.
const PREFIX: usize = 2;

/// The pixels of `cells` cells from column `col` of the row whose
/// top is `y`.
#[cfg(test)]
fn cells_of(renderer: &Renderer, frame: &Frame, col: usize, cells: usize, y: f32) -> Vec<[u8; 4]> {
    let metrics = renderer.cell_metrics();
    let x0 = num::u32_from_f32((num::f32_from_usize(col) * metrics.width).ceil());
    let x1 = num::u32_from_f32((num::f32_from_usize(col + cells) * metrics.width).floor());
    let rows = num::u32_from_f32(y.ceil())..num::u32_from_f32((y + metrics.height).floor());
    rows.flat_map(|py| (x0..x1).map(move |px| frame.pixel(px, py)))
        .collect()
}

/// A frame with an input bar holding `text`, its top at 100.
#[cfg(test)]
fn bar_frame(renderer: &mut Renderer, text: &str, cursor: Option<(usize, usize)>) -> Frame {
    renderer.set_input_bars(&[InputBar {
        origin: [0.0, 100.0],
        width: num::f32_from_u32(WIDTH),
        text: text.into(),
        cursor,
        paint: Vec::new(),
        suggestion: None,
    }]);
    renderer.capture().unwrap()
}

/// A frame with a pane under a sticky header for `command`.
#[cfg(test)]
fn header_frame(renderer: &mut Renderer, command: &str) -> Frame {
    let mut grid = paper_grid();
    grid.sticky_header = Some(StickyHeader {
        command: command.into(),
        failed: false,
        running: false,
        dots: false,
        heading: None,
        lift: 0,
    });
    renderer.set_pane_grid(1, &grid, view(false));
    renderer.capture().unwrap()
}

/// In the input box and in the sticky header, the character after a
/// wide one is drawn two cells on, where it is after two plain
/// ones, and the wide character is in the two cells before it. (It
/// was drawn one cell on, over the wide character's right half.)
#[test]
fn the_character_after_a_wide_one_is_two_cells_on() {
    type Draw = fn(&mut Renderer, &str) -> Frame;
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    let height = renderer.cell_metrics().height;
    let bar: Draw = |renderer, text| bar_frame(renderer, text, None);
    let header: Draw = header_frame;
    for (what, draw, y) in [("input box", bar, 100.0 + height), ("header", header, 0.0)] {
        let plain = draw(&mut renderer, "  x  ");
        let wide = draw(&mut renderer, "\u{65e5}x\u{672c}");
        let blank = draw(&mut renderer, "     ");
        let at = |frame: &Frame, col, cells| cells_of(&renderer, frame, PREFIX + col, cells, y);
        assert!(
            at(&plain, 2, 1) != at(&blank, 2, 1),
            "{what}: an x is drawn"
        );
        assert!(at(&wide, 2, 1) == at(&plain, 2, 1), "{what}: x in its cell");
        assert!(at(&wide, 0, 2) != at(&blank, 0, 2), "{what}: the wide one");
        assert!(
            at(&wide, 3, 2) != at(&blank, 3, 2),
            "{what}: the next wide one"
        );
        assert!(at(&wide, 5, 3) == at(&blank, 5, 3), "{what}: nothing after");
    }
}

/// A block cursor on a wide character that starts on the bar's last
/// column, which does not fit and is not drawn, stays inside the bar:
/// one cell, not two. So it does at the end of the line, where what
/// is offered after it starts with a wide character.
#[test]
fn the_input_cursor_stays_inside_the_bar() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    renderer.set_cursor(CursorStyle::Block, true);
    let width = renderer.cell_metrics().width;
    // The prompt and four cells; half a cell more is no cell.
    let edge = num::f32_from_usize(PREFIX + 4) * width;
    let cases = [
        ("abc\u{65e5}", None),
        ("abc", Some("\u{65e5}\u{672c}".to_string())),
    ];
    for (text, suggestion) in cases {
        renderer.set_input_bars(&[InputBar {
            origin: [0.0, 100.0],
            width: edge + width * 0.5,
            text: text.into(),
            cursor: Some((0, 3)),
            paint: Vec::new(),
            suggestion,
        }]);
        let frame = renderer.capture().unwrap();
        let (_, _, x1, _) = bounds_of(&frame, CURSOR).expect("a cursor");
        let x1 = num::f32_from_u32(x1);
        assert!(
            x1 < edge + 1.0,
            "{text:?}: the block ends at {x1}, past {edge}"
        );
    }
}

/// The input box's cursor is told where it is in characters. It is
/// drawn at that character's cells: two cells on after a wide
/// character, and two cells wide on one, block or underline.
#[test]
fn the_input_cursor_counts_a_wide_character_as_two_cells() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    let width = renderer.cell_metrics().width;
    let text = "\u{65e5}x\u{672c}";
    for style in [CursorStyle::Block, CursorStyle::Underline] {
        renderer.set_cursor(style, true);
        // On the first wide character, on the x, on the second wide
        // character, and past the end: (character, first cell, cells).
        for (character, col, cells) in [(0, 0, 2), (1, 2, 1), (2, 3, 2), (3, 5, 1)] {
            let frame = bar_frame(&mut renderer, text, Some((0, character)));
            let (x0, _, x1, _) = bounds_of(&frame, CURSOR).expect("a cursor");
            let (x0, x1) = (num::f32_from_u32(x0), num::f32_from_u32(x1) + 1.0);
            let from = num::f32_from_usize(PREFIX + col) * width;
            let to = from + num::f32_from_usize(cells) * width;
            let what = format!("{style:?} on character {character}");
            assert!((x0 - from).abs() <= 1.0, "{what}: from {x0}, not {from}");
            assert!((x1 - to).abs() <= 1.5, "{what}: to {x1}, not {to}");
        }
    }
}
