//! Cells of a pane that are drawn in a way of their own: a character
//! two cells wide, dim text, hidden text, and the cursor on each.

use super::pixels::{assert_pixel, bounds_of, close, has_color, ink_in, renderer, rgba};
use flux_renderer::{CursorStyle, PaneView, Renderer};
use flux_types::{CellData, CellFlags, Color, ResolvedTheme, TerminalGrid, num, tinted};

pub(super) const INK: Color = Color::new(0.0, 1.0, 0.0, 1.0);
pub(super) const PAPER: Color = Color::new(0.8, 0.2, 0.2, 1.0);
pub(super) const CURSOR: Color = Color::new(0.0, 0.0, 1.0, 1.0);
pub(super) const CURSOR_TEXT: Color = Color::new(1.0, 1.0, 0.0, 1.0);

/// A grid 10 wide and 4 high, every cell blank, `INK` on `PAPER`.
pub(super) fn paper_grid() -> TerminalGrid {
    let mut grid = TerminalGrid::new(10, 4);
    grid.cells.fill(cell(' ', CellFlags::empty()));
    grid
}

pub(super) const fn cell(character: char, flags: CellFlags) -> CellData {
    CellData {
        character,
        fg: INK,
        bg: PAPER,
        flags,
    }
}

/// A wide character at (`row`, `col`) and its second half after it.
fn set_wide(grid: &mut TerminalGrid, row: usize, col: usize, character: char) {
    grid.set(row, col, cell(character, CellFlags::WIDE_CHAR));
    grid.set(row, col + 1, cell(' ', CellFlags::WIDE_SPACER));
}

/// A renderer whose cursor is `CURSOR`, the text under it
/// `CURSOR_TEXT`.
pub(super) fn renderer_with_cursor() -> Option<Renderer> {
    let mut renderer = renderer()?;
    let mut ui = ResolvedTheme::default().ui;
    ui.cursor = CURSOR;
    ui.cursor_text = CURSOR_TEXT;
    renderer.set_ui_theme(ui);
    Some(renderer)
}

/// The headings' colors: the bottom row's, the time cyan, a failure
/// red.
pub(super) const fn heading_look() -> flux_renderer::HeadingLook {
    flux_renderer::HeadingLook {
        chips: super::footer::look(),
        time: Color::new(0.49, 0.81, 1.0, 1.0),
        failed: Color::new(0.97, 0.46, 0.56, 1.0),
        line: Color::new(0.61, 0.76, 1.0, 0.5),
        dots: Color::new(0.75, 0.79, 0.96, 1.0),
    }
}

/// No room past a pane's text: a scroll bar hugs its last column.
pub(super) const NO_ROOM: f32 = 0.0;

pub(super) const fn view(show_cursor: bool) -> PaneView {
    PaneView {
        origin: [0.0, 0.0],
        bottom_anchor: false,
        show_cursor,
        drives_clear_color: false,
        headings: heading_look(),
        edge: NO_ROOM,
    }
}

/// The pixel box of `span` cells from (`col`, `row`).
pub(super) fn cells_box(
    renderer: &Renderer,
    col: usize,
    row: usize,
    span: usize,
) -> ([f32; 2], [f32; 2]) {
    let metrics = renderer.cell_metrics();
    let origin = [
        num::f32_from_usize(col) * metrics.width,
        num::f32_from_usize(row) * metrics.height,
    ];
    let size = [num::f32_from_usize(span) * metrics.width, metrics.height];
    (origin, size)
}

/// `text` weakened as dim text is: 0.66 of it, the rest `behind`.
pub(super) fn dimmed(text: Color, behind: Color) -> Color {
    let mix = |a: f32, b: f32| a * 0.66 + b * 0.34;
    Color::new(
        mix(text.r, behind.r),
        mix(text.g, behind.g),
        mix(text.b, behind.b),
        1.0,
    )
}

/// A wide character on a painted background is whole: its right half
/// is in the cell after it. That cell's background used to be drawn
/// over it. The cell after a character of one cell is still painted.
#[test]
fn a_wide_character_keeps_its_right_half_on_a_painted_background() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let mut grid = paper_grid();
    set_wide(&mut grid, 1, 2, '日');
    grid.set(2, 2, cell('x', CellFlags::empty()));
    renderer.set_pane_grid(1, &grid, view(false));
    let frame = renderer.capture().unwrap();
    let (left, size) = cells_box(&renderer, 2, 1, 1);
    let (right, _) = cells_box(&renderer, 3, 1, 1);
    assert!(ink_in(&frame, left, size, PAPER), "the left half");
    assert!(ink_in(&frame, right, size, PAPER), "the right half");
    // Nothing of the theme shows through: both cells are painted.
    let (both, two) = cells_box(&renderer, 2, 1, 2);
    let behind = ResolvedTheme::default().background;
    assert!(!has_color(&frame, both, two, behind), "both cells painted");
    let (after_x, _) = cells_box(&renderer, 3, 2, 1);
    assert!(!ink_in(&frame, after_x, size, PAPER), "blank after `x`");
}

/// A wide character whose second half was erased has only its own
/// cell: the cell after it is a blank that is no spacer, and shows
/// in the background it was erased with, with nothing of the
/// character or of the character's background on it. A cursor on
/// that cell is one cell wide.
#[test]
fn an_erased_second_half_is_not_drawn_over() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    let erased_with = Color::new(0.0, 0.0, 0.0, 1.0);
    let mut grid = paper_grid();
    grid.set(1, 2, cell('日', CellFlags::WIDE_CHAR));
    let erased = CellData {
        character: ' ',
        fg: INK,
        bg: erased_with,
        flags: CellFlags::empty(),
    };
    grid.set(1, 3, erased);
    renderer.set_pane_grid(1, &grid, view(false));
    let frame = renderer.capture().unwrap();
    let (first, one) = cells_box(&renderer, 2, 1, 1);
    let (second, _) = cells_box(&renderer, 3, 1, 1);
    assert!(ink_in(&frame, first, one, PAPER), "the first half");
    assert!(!ink_in(&frame, second, one, erased_with), "the erased cell");

    grid.cursor = Some((3, 1));
    renderer.set_cursor(CursorStyle::Block, true);
    renderer.set_pane_grid(1, &grid, view(true));
    let frame = renderer.capture().unwrap();
    assert!(!ink_in(&frame, second, one, CURSOR), "a cursor of one cell");
    assert!(!has_color(&frame, first, one, CURSOR), "not on the first");

    // Erased with the window's own color, in the pane that decides
    // it: such a cell is not painted as a rule, and is here, or the
    // character's right half would stay on it.
    let theme = ResolvedTheme::default();
    grid.cells.fill(CellData {
        bg: theme.background,
        ..cell(' ', CellFlags::empty())
    });
    grid.set(1, 2, cell('日', CellFlags::WIDE_CHAR));
    grid.cursor = None;
    let mut driving = view(false);
    driving.drives_clear_color = true;
    renderer.set_pane_grid(1, &grid, driving);
    let frame = renderer.capture().unwrap();
    assert!(ink_in(&frame, first, one, PAPER), "the first half, driving");
    assert!(!ink_in(&frame, second, one, theme.background), "driving");
}

/// A block cursor on a wide character covers both its cells, from
/// either half, with the character on it in the cursor's text color;
/// an underline cursor runs under both.
#[test]
fn the_cursor_on_a_wide_character_covers_both_its_cells() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    let width = renderer.cell_metrics().width;
    let mut grid = paper_grid();
    set_wide(&mut grid, 1, 2, '日');
    let (both, two) = cells_box(&renderer, 2, 1, 2);
    let (right, one) = cells_box(&renderer, 3, 1, 1);
    for (style, col) in [
        (CursorStyle::Block, 2),
        (CursorStyle::Block, 3),
        (CursorStyle::Underline, 2),
        (CursorStyle::Underline, 3),
    ] {
        grid.cursor = Some((col, 1));
        renderer.set_cursor(style, true);
        renderer.set_pane_grid(1, &grid, view(true));
        let frame = renderer.capture().unwrap();
        let what = format!("{style:?} at column {col}");
        let (x0, _, x1, _) = bounds_of(&frame, CURSOR).expect("a cursor");
        let (x0, x1) = (num::f32_from_u32(x0), num::f32_from_u32(x1));
        assert!((x0 - 2.0 * width).abs() <= 1.0, "{what}: from {x0}");
        assert!((x1 - 4.0 * width).abs() <= 1.5, "{what}: to {x1}");
        if style == CursorStyle::Block {
            assert!(!has_color(&frame, both, two, PAPER), "{what}: all block");
            assert!(ink_in(&frame, right, one, CURSOR), "{what}: right half");
            assert!(!has_color(&frame, both, two, INK), "{what}: text inverted");
        }
    }
}

/// Dim text (SGR 2) is drawn weaker: 0.66 of its color, the rest its
/// background's. So is the line under it. Bold makes no difference;
/// text that is not dim is at full strength, and so is dim text
/// under the block cursor.
#[test]
fn dim_text_is_drawn_weaker_toward_its_background() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    let mut grid = paper_grid();
    let block = '█';
    grid.set(0, 1, cell(block, CellFlags::empty()));
    grid.set(0, 3, cell(block, CellFlags::DIM));
    grid.set(0, 5, cell(block, CellFlags::DIM | CellFlags::BOLD));
    // Reversed: the snapshot hands the two colors over swapped.
    let reversed = CellData {
        character: block,
        fg: PAPER,
        bg: INK,
        flags: CellFlags::DIM,
    };
    grid.set(0, 7, reversed);
    grid.set(2, 1, cell(block, CellFlags::DIM));
    grid.set(2, 5, cell(' ', CellFlags::DIM | CellFlags::UNDERLINE));
    grid.cursor = Some((1, 2));
    renderer.set_cursor(CursorStyle::Block, true);
    renderer.set_pane_grid(1, &grid, view(true));
    let frame = renderer.capture().unwrap();
    let weak = dimmed(INK, PAPER);
    for (col, row, color, what) in [
        (1, 0, INK, "plain"),
        (3, 0, weak, "dim"),
        (5, 0, weak, "dim and bold"),
        (7, 0, dimmed(PAPER, INK), "dim, reversed"),
        (1, 2, CURSOR_TEXT, "dim under the cursor"),
    ] {
        let ([x, y], [w, h]) = cells_box(&renderer, col, row, 1);
        assert_pixel(&frame, x + w / 2.0, y + h / 2.0, color, what);
    }
    let (under, size) = cells_box(&renderer, 5, 2, 1);
    assert!(has_color(&frame, under, size, weak), "a dim line");
    assert!(!has_color(&frame, under, size, INK), "no full line");
}

/// Dim text on a selection goes toward the selection's tint, which
/// is what is behind it, not toward the cell's own background. (The
/// `█` read here is drawn by rule, so the selection is laid over its
/// dimmed color too, as over its background.)
#[test]
fn dim_text_on_a_selection_goes_toward_the_tint() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let mut grid = paper_grid();
    grid.set(0, 1, cell(' ', CellFlags::SELECTION));
    grid.set(0, 3, cell('█', CellFlags::SELECTION | CellFlags::DIM));
    renderer.set_pane_grid(1, &grid, view(false));
    let frame = renderer.capture().unwrap();
    let center = |col| {
        let ([x, y], [w, h]) = cells_box(&renderer, col, 0, 1);
        (x + w / 2.0, y + h / 2.0)
    };
    // The tint as it is drawn, read from a blank selected cell.
    let (x, y) = center(1);
    let [red, green, blue, _] = frame.pixel(num::u32_from_f32(x), num::u32_from_f32(y));
    let part = |byte: u8| f32::from(byte) / 255.0;
    let tint = Color::new(part(red), part(green), part(blue), 1.0);
    assert!(!close(rgba(tint), rgba(PAPER)), "the selection has a tint");
    let (x, y) = center(3);
    let selection = ResolvedTheme::default().ui.selection;
    let want = tinted(dimmed(INK, tint), selection);
    assert_pixel(&frame, x, y, want, "dim on the tint");
}

/// The line under a wide character runs under both its cells, and
/// so does the line through one that is struck.
#[test]
fn the_line_under_or_through_a_wide_character_is_two_cells_long() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let width = renderer.cell_metrics().width;
    for line in [CellFlags::UNDERLINE, CellFlags::STRIKE] {
        let mut grid = paper_grid();
        // No character, so the only ink is the line.
        grid.set(1, 2, cell(' ', CellFlags::WIDE_CHAR | line));
        grid.set(1, 3, cell(' ', CellFlags::WIDE_SPACER));
        renderer.set_pane_grid(1, &grid, view(false));
        let frame = renderer.capture().unwrap();
        let (x0, _, x1, _) = bounds_of(&frame, INK).expect("a line");
        let (x0, x1) = (num::f32_from_u32(x0), num::f32_from_u32(x1));
        assert!((x0 - 2.0 * width).abs() <= 1.0, "{line:?} from {x0}");
        assert!((x1 - 4.0 * width).abs() <= 1.5, "{line:?} to {x1}");
    }
}

/// Hidden text (SGR 8) is not drawn, nor a line under it: its cell
/// is its background, or the cursor's block when the cursor is on
/// it.
#[test]
fn hidden_text_shows_only_its_background() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    let mut grid = paper_grid();
    let hidden = CellFlags::HIDDEN;
    grid.set(0, 1, cell('█', hidden));
    grid.set(0, 3, cell('g', hidden | CellFlags::UNDERLINE));
    grid.set(0, 5, cell('g', hidden | CellFlags::DIM | CellFlags::BOLD));
    grid.set(0, 7, cell('g', CellFlags::empty()));
    grid.set(2, 1, cell('█', hidden));
    grid.cursor = Some((1, 2));
    renderer.set_cursor(CursorStyle::Block, true);
    renderer.set_pane_grid(1, &grid, view(true));
    let frame = renderer.capture().unwrap();
    for col in [1, 3, 5] {
        let (origin, size) = cells_box(&renderer, col, 0, 1);
        assert!(!ink_in(&frame, origin, size, PAPER), "column {col}");
    }
    let (shown, size) = cells_box(&renderer, 7, 0, 1);
    assert!(ink_in(&frame, shown, size, PAPER), "text not hidden");
    let (under_cursor, size) = cells_box(&renderer, 1, 2, 1);
    assert!(!ink_in(&frame, under_cursor, size, CURSOR), "a bare block");
}
