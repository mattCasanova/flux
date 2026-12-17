//! Pane grids: cursors, underlined text, and the focused pane's
//! border.

use super::pixels::{HEIGHT, WIDTH, assert_pixel, bounds_of, close, renderer, rgba};
use flux_renderer::InputBar;
use flux_types::{Color, Rect, ResolvedTheme, num};

/// A grid 10 wide and 4 high, every cell blank in the theme's colors.
fn plain_grid(theme: &ResolvedTheme) -> flux_types::TerminalGrid {
    let mut grid = flux_types::TerminalGrid::new(10, 4);
    grid.cells.fill(flux_types::CellData {
        fg: theme.foreground,
        bg: theme.background,
        ..flux_types::CellData::default()
    });
    grid
}

/// The shell's block cursor in a full-screen program must be visible
/// on ANY cell — including one with its own background color (vim's
/// cursorline, a status bar, a selected menu row). The cell's
/// background used to be painted over the block.
#[test]
fn the_block_cursor_shows_on_a_cell_with_its_own_background() {
    use flux_renderer::PaneView;
    use flux_types::CellData;

    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let metrics = renderer.cell_metrics();
    let highlight = Color::new(0.8, 0.2, 0.2, 1.0);

    let mut grid = plain_grid(&theme);
    // Row 1 is highlighted end to end; the cursor sits at column 3.
    for col in 0..10 {
        grid.set(
            1,
            col,
            CellData {
                character: ' ',
                fg: theme.foreground,
                bg: highlight,
                ..CellData::default()
            },
        );
    }
    grid.cursor = Some((3, 1));
    let view = |show_cursor: bool| PaneView {
        origin: [0.0, 0.0],
        bottom_anchor: false,
        show_cursor,
        drives_clear_color: false,
        headings: super::cells::heading_look(),
        edge: super::cells::NO_ROOM,
    };
    let center = |col: f32, row: f32| ((col + 0.5) * metrics.width, (row + 0.5) * metrics.height);

    renderer.set_pane_grid(1, &grid, view(true));
    let frame = renderer.capture().unwrap();
    let (x, y) = center(3.0, 1.0);
    assert_pixel(&frame, x, y, theme.ui.cursor, "cursor cell");
    let (x, y) = center(4.0, 1.0);
    assert_pixel(&frame, x, y, highlight, "its highlighted neighbour");

    // Cursor off (the prompt owns it): the cell is just highlighted.
    renderer.set_pane_grid(1, &grid, view(false));
    let frame = renderer.capture().unwrap();
    let (x, y) = center(3.0, 1.0);
    assert_pixel(&frame, x, y, highlight, "no cursor drawn");

    // A program that hid its cursor gets none either.
    grid.cursor_hidden = true;
    renderer.set_pane_grid(1, &grid, view(true));
    let frame = renderer.capture().unwrap();
    assert_pixel(&frame, x, y, highlight, "hidden cursor");
}

/// Underlined cells (SGR 4, and links) have a line under them in the
/// text's color; their neighbors do not.
#[test]
fn underlined_text_has_a_line_under_it() {
    use flux_renderer::PaneView;
    use flux_types::{CellData, CellFlags};

    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let ink = Color::new(0.0, 1.0, 1.0, 1.0);
    let metrics = renderer.cell_metrics();
    let mut grid = plain_grid(&theme);
    // Blanks, so the only ink in the color is the line itself.
    for col in 2..5 {
        grid.set(
            1,
            col,
            CellData {
                character: ' ',
                fg: ink,
                bg: theme.background,
                flags: CellFlags::UNDERLINE,
            },
        );
    }
    renderer.set_pane_grid(
        1,
        &grid,
        PaneView {
            origin: [0.0, 0.0],
            bottom_anchor: false,
            show_cursor: false,
            drives_clear_color: false,
            headings: super::cells::heading_look(),
            edge: super::cells::NO_ROOM,
        },
    );
    let frame = renderer.capture().unwrap();
    let (x0, y0, x1, y1) = bounds_of(&frame, ink).expect("a line");
    assert!(
        (num::f32_from_u32(x0) - 2.0 * metrics.width).abs() <= 1.0,
        "from cell 2: {x0}"
    );
    assert!(
        (num::f32_from_u32(x1) - 5.0 * metrics.width).abs() <= 1.5,
        "to cell 4: {x1}"
    );
    assert!(y1 - y0 < 4, "a thin line: {y0}..{y1}");
    assert!(
        num::f32_from_u32(y0) > 1.6 * metrics.height
            && num::f32_from_u32(y1) < 2.0 * metrics.height,
        "under row 1: {y0}..{y1}"
    );
}

/// An underline cursor in a pane shows on a cell with a background
/// of its own, and under a letter with a tail; in a blink's off half
/// no cursor of either kind is drawn there.
#[test]
fn the_underline_cursor_shows_on_any_cell_and_blinks_off() {
    use flux_renderer::{CursorStyle, PaneView};
    use flux_types::CellData;

    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let cursor = Color::new(0.0, 1.0, 0.0, 1.0);
    let mut ui = theme.ui.clone();
    ui.cursor = cursor;
    renderer.set_ui_theme(ui);
    let metrics = renderer.cell_metrics();
    let highlight = Color::new(0.8, 0.2, 0.2, 1.0);
    let mut grid = plain_grid(&theme);
    // A highlighted `g` under the cursor: a background to paint over
    // the bar, and a tail to cut it.
    grid.set(
        1,
        3,
        CellData {
            character: 'g',
            fg: theme.foreground,
            bg: highlight,
            ..CellData::default()
        },
    );
    grid.cursor = Some((3, 1));
    let view = PaneView {
        origin: [0.0, 0.0],
        bottom_anchor: false,
        show_cursor: true,
        drives_clear_color: false,
        headings: super::cells::heading_look(),
        edge: super::cells::NO_ROOM,
    };
    let mut shown = |style, on| {
        renderer.set_cursor(style, on);
        renderer.set_pane_grid(1, &grid, view);
        let frame = renderer.capture().unwrap();
        bounds_of(&frame, cursor).map(|(x0, y0, x1, y1)| (x1 - x0 + 1, y1 - y0 + 1))
    };
    let (wide, tall) = shown(CursorStyle::Underline, true).expect("a bar");
    assert!(
        (num::f32_from_u32(wide) - metrics.width).abs() <= 1.0,
        "a whole cell wide, not cut by the letter: {wide}"
    );
    assert!(tall >= 2 && num::f32_from_u32(tall) < metrics.height * 0.25);
    assert_eq!(shown(CursorStyle::Underline, false), None);
    assert_eq!(shown(CursorStyle::Block, false), None);
    assert!(shown(CursorStyle::Block, true).is_some());
}

/// The cursor is a block over its cell or a bar along the cell's
/// foot, and in a blink's off half it is not drawn at all.
#[test]
fn the_cursor_is_a_block_or_an_underline_or_not_there() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let cursor = Color::new(0.0, 1.0, 0.0, 1.0);
    let mut ui = ResolvedTheme::default().ui;
    ui.cursor = cursor;
    renderer.set_ui_theme(ui);
    let cell = renderer.cell_metrics();
    let line_top = 100.0 + renderer.input_bar_measure().line_top(0);
    let mut draw = |style, on| {
        renderer.set_cursor(style, on);
        renderer.set_input_bars(&[InputBar {
            origin: [0.0, 100.0],
            width: num::f32_from_u32(WIDTH),
            text: String::new(),
            cursor: Some((0, 0)),
            paint: Vec::new(),
            suggestion: None,
        }]);
        let frame = renderer.capture().unwrap();
        bounds_of(&frame, cursor).map(|(_, top, _, bottom)| (top, bottom - top + 1))
    };
    let line_y = num::u32_from_f32(line_top);
    let (top, tall) = draw(flux_renderer::CursorStyle::Block, true).expect("a block");
    assert_eq!(top, line_y);
    assert!(
        (num::f32_from_u32(tall) - cell.height).abs() <= 1.0,
        "a cell tall: {tall}"
    );

    let (top, tall) = draw(flux_renderer::CursorStyle::Underline, true).expect("a bar");
    assert!(
        tall <= num::u32_from_f32(cell.height * 0.25),
        "a thin bar: {tall}"
    );
    assert!(
        num::f32_from_u32(top + tall) >= line_top + cell.height - 1.0,
        "at the cell's foot: {top}+{tall}"
    );

    assert_eq!(draw(flux_renderer::CursorStyle::Block, false), None);
}

/// With two panes, the one in focus has a border all the way round,
/// in the pane-accent color; with one pane there is none.
#[test]
fn the_focused_pane_has_a_border_all_round() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let accent = Color::new(1.0, 0.0, 1.0, 1.0);
    let mut ui = ResolvedTheme::default().ui;
    ui.pane_accent = accent;
    renderer.set_ui_theme(ui);
    // The room the panes share sits 10 pixels inside the space under
    // the titlebar (the window's padding).
    let outer = Rect::new(
        0.0,
        50.0,
        num::f32_from_u32(WIDTH),
        num::f32_from_u32(HEIGHT) - 50.0,
    );
    let bounds = Rect::new(
        10.0,
        60.0,
        num::f32_from_u32(WIDTH) - 20.0,
        num::f32_from_u32(HEIGHT) - 70.0,
    );
    let gutter = Rect::new(396.0, 60.0, 8.0, bounds.height);
    let right = Rect::new(404.0, 60.0, 386.0, bounds.height);
    renderer.set_pane_frames(&[gutter], Some(right), bounds, outer);
    let frame = renderer.capture().unwrap();
    let (x0, y0, x1, y1) = bounds_of(&frame, accent).expect("a border");
    // Its left side runs down the middle of the gutter; the others
    // go out to the titlebar and the window's edges, padding inside.
    // (The divider of this 8-pixel gutter is its pixel 399.)
    assert_eq!((x0, y0, x1, y1), (399, 50, WIDTH - 1, HEIGHT - 1));
    // A border, not a filled box.
    assert!(!close(frame.pixel(600, 300), rgba(accent)));
    for (x, y) in [(600, 50), (600, HEIGHT - 1), (399, 300), (WIDTH - 1, 300)] {
        assert!(close(frame.pixel(x, y), rgba(accent)), "no side at {x},{y}");
    }

    // The pane on the other side: its right side is on the same
    // pixels, the divider's.
    let left = Rect::new(10.0, 60.0, 386.0, bounds.height);
    renderer.set_pane_frames(&[gutter], Some(left), bounds, outer);
    let frame = renderer.capture().unwrap();
    let (x0, _, x1, _) = bounds_of(&frame, accent).expect("a border");
    assert_eq!((x0, x1), (0, 399));

    renderer.set_pane_frames(&[], Some(bounds), bounds, outer);
    let frame = renderer.capture().unwrap();
    assert_eq!(bounds_of(&frame, accent), None, "one pane: no border");
}
