//! The line under underlined text and the line through struck
//! text: placed from the text's baseline, whatever the line height,
//! whole under a letter's tail, and drawn under the cursor too.

use super::cells::{CURSOR_TEXT, INK, cell, cells_box, paper_grid, view};
use super::pixels::{HEIGHT, WIDTH, bounds_of, close, menlo, rgba};
use flux_renderer::{CursorStyle, GlyphStyle, Renderer, TerminalFont};
use flux_types::{CellFlags, Color, ResolvedTheme, num};

/// The size of the text in these tests, in pixels.
const SIZE: f32 = 20.0;

/// A renderer whose lines are `line_height` times the text's size,
/// its cursor in the colors of `cells.rs`.
#[cfg(test)]
fn renderer_with_lines(line_height: f32) -> Option<Renderer> {
    let font = TerminalFont {
        line_height,
        ..menlo(SIZE)
    };
    match Renderer::new_headless(WIDTH, HEIGHT, font, GlyphStyle::Regular) {
        Ok(mut renderer) => {
            let mut ui = ResolvedTheme::default().ui;
            ui.cursor = super::cells::CURSOR;
            ui.cursor_text = CURSOR_TEXT;
            renderer.set_ui_theme(ui);
            Some(renderer)
        }
        Err(e) => {
            assert!(
                std::env::var("FLUX_REQUIRE_GPU").as_deref() != Ok("1"),
                "FLUX_REQUIRE_GPU is set but no headless renderer could be built: {e:#}"
            );
            eprintln!("SKIPPED: no headless renderer ({e:#})");
            None
        }
    }
}

/// The first and last row of pixels of `color` in a frame of one
/// blank cell (column 2 of row 1) with `flags`, measured from that
/// cell's top.
#[cfg(test)]
fn line_rows(renderer: &mut Renderer, flags: CellFlags, color: Color) -> (f32, f32) {
    let mut grid = paper_grid();
    grid.set(1, 2, cell(' ', flags));
    renderer.set_pane_grid(1, &grid, view(true));
    let frame = renderer.capture().unwrap();
    let (_, y0, _, y1) = bounds_of(&frame, color).expect("a line");
    let top = renderer.cell_metrics().height;
    (num::f32_from_u32(y0) - top, num::f32_from_u32(y1) - top)
}

/// At any line height the underline is just under the baseline and
/// the strike is through the middle of the small letters, which is
/// about a quarter of the text's size above the baseline. (Both were
/// placed from the cell: in tall lines the underline was far below
/// the text and the strike above it, and in tight ones the underline
/// cut through the letters.) Both stay inside the cell.
#[test]
fn the_lines_follow_the_baseline_at_any_line_height() {
    for line_height in [0.5, 1.0, 1.2, 2.0, 4.0] {
        let Some(mut renderer) = renderer_with_lines(line_height) else {
            return;
        };
        let metrics = renderer.cell_metrics();
        let (baseline, cell_h) = (metrics.baseline_offset, metrics.height);
        let (under, under_end) = line_rows(&mut renderer, CellFlags::UNDERLINE, INK);
        let (strike, strike_end) = line_rows(&mut renderer, CellFlags::STRIKE, INK);
        let what = format!("line height {line_height}, baseline {baseline}, cell {cell_h}");
        // Not thicker than a tenth of the text, whatever the cell.
        for (from, to) in [(under, under_end), (strike, strike_end)] {
            assert!(to - from < SIZE * 0.1, "{what}: rows {from} to {to}");
            assert!(
                from >= 0.0 && to < cell_h,
                "{what}: {from} to {to} in the cell"
            );
        }
        // Where the font puts them, when the cell has the room.
        if line_height >= 1.0 {
            let below = under - baseline;
            assert!((0.5..=SIZE * 0.2).contains(&below), "{what}: under {under}");
            let above = baseline - f32::midpoint(strike, strike_end + 1.0);
            let quarter = SIZE * 0.2..=SIZE * 0.35;
            assert!(quarter.contains(&above), "{what}: strike {strike}");
        }
    }
}

/// The line under a letter with a tail is whole: it is drawn after
/// the letter, whose box would cut it. Under the block cursor both
/// lines are drawn, in the cursor's text color.
#[test]
fn the_underline_is_whole_under_a_tail_and_drawn_under_the_cursor() {
    let Some(mut renderer) = renderer_with_lines(1.2) else {
        return;
    };
    let (under, _) = line_rows(&mut renderer, CellFlags::UNDERLINE, INK);
    let mut grid = paper_grid();
    grid.set(1, 2, cell('g', CellFlags::UNDERLINE));
    renderer.set_pane_grid(1, &grid, view(false));
    let frame = renderer.capture().unwrap();
    let ([x, y], [w, _]) = cells_box(&renderer, 2, 1, 1);
    let row = num::u32_from_f32(y + under);
    let across = num::u32_from_f32(x.ceil())..num::u32_from_f32((x + w).floor());
    for px in across {
        let pixel = frame.pixel(px, row);
        assert!(close(pixel, rgba(INK)), "pixel {px} of the line: {pixel:?}");
    }

    renderer.set_cursor(CursorStyle::Block, true);
    for flags in [CellFlags::UNDERLINE, CellFlags::STRIKE] {
        let plain = line_rows(&mut renderer, flags, INK);
        let mut grid = paper_grid();
        grid.set(1, 2, cell(' ', flags));
        grid.cursor = Some((2, 1));
        renderer.set_pane_grid(1, &grid, view(true));
        let frame = renderer.capture().unwrap();
        let (_, y0, _, y1) = bounds_of(&frame, CURSOR_TEXT).expect("a line on the cursor");
        let top = renderer.cell_metrics().height;
        let on_cursor = (num::f32_from_u32(y0) - top, num::f32_from_u32(y1) - top);
        assert_eq!(
            on_cursor, plain,
            "{flags:?}: where it is without the cursor"
        );
    }
}
