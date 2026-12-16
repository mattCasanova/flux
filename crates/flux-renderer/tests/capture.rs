//! Pixel tests against a headless renderer: draw real frames on the
//! GPU, read them back, assert on what is actually on screen.
//!
//! These need a GPU. Where a headless renderer cannot be built (a
//! sandbox, a CI runner without a driver) each test prints `SKIPPED`
//! with the reason and passes; set `FLUX_REQUIRE_GPU=1` to turn that
//! into a failure. CI sets it on the macOS job.

use flux_renderer::{
    CompletionMenu, Frame, GlyphStyle, InputBar, NoticeTone, OverlayPanel, OverlayRow,
    OverlaySection, PopupKind, Renderer, TerminalFont,
};
use flux_types::{Color, Rect, ResolvedTheme, num};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 600;

/// Menlo at `size` pixels, its lines 1.2 times that.
const fn menlo(size: f32) -> TerminalFont<'static> {
    TerminalFont {
        family: "Menlo",
        size,
        line_height: 1.2,
    }
}

#[cfg(test)]
fn renderer() -> Option<Renderer> {
    match Renderer::new_headless(WIDTH, HEIGHT, menlo(20.0), GlyphStyle::Regular) {
        Ok(mut renderer) => {
            let theme = ResolvedTheme::default();
            renderer.set_clear_color(theme.background);
            renderer.set_ui_theme(theme.ui);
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

fn rgba(color: Color) -> [u8; 4] {
    let channel = |v: f32| num::u8_from_f32((v.clamp(0.0, 1.0) * 255.0).round());
    [
        channel(color.r),
        channel(color.g),
        channel(color.b),
        channel(color.a),
    ]
}

/// Equal within one step per channel (float → u8 rounding on the GPU).
fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 1)
}

/// Whether any pixel of the rectangle differs from `bg`: something
/// was drawn there.
fn ink_in(frame: &Frame, origin: [f32; 2], size: [f32; 2], bg: Color) -> bool {
    let (x0, y0) = (
        num::u32_from_f32(origin[0].ceil()),
        num::u32_from_f32(origin[1].ceil()),
    );
    let (x1, y1) = (
        num::u32_from_f32((origin[0] + size[0]).floor()),
        num::u32_from_f32((origin[1] + size[1]).floor()),
    );
    (y0..y1).any(|y| (x0..x1).any(|x| !close(frame.pixel(x, y), rgba(bg))))
}

#[track_caller]
/// True if any pixel of the box is `color`.
fn has_color(frame: &Frame, origin: [f32; 2], size: [f32; 2], color: Color) -> bool {
    let (x0, y0) = (
        num::u32_from_f32(origin[0].ceil()),
        num::u32_from_f32(origin[1].ceil()),
    );
    let (x1, y1) = (
        num::u32_from_f32((origin[0] + size[0]).floor()),
        num::u32_from_f32((origin[1] + size[1]).floor()),
    );
    (y0..y1).any(|y| (x0..x1).any(|x| close(frame.pixel(x, y), rgba(color))))
}

fn assert_pixel(frame: &Frame, x: f32, y: f32, expected: Color, what: &str) {
    let got = frame.pixel(num::u32_from_f32(x), num::u32_from_f32(y));
    assert!(
        close(got, rgba(expected)),
        "{what}: pixel ({x}, {y}) is {got:?}, expected {:?}",
        rgba(expected)
    );
}

#[test]
fn an_empty_frame_is_the_clear_color() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let frame = renderer.capture().unwrap();
    assert_eq!((frame.width, frame.height), (WIDTH, HEIGHT));
    assert_eq!(frame.rgba.len(), num::usize_from_u32(WIDTH * HEIGHT * 4));
    for (x, y) in [(0.0, 0.0), (400.0, 300.0), (799.0, 599.0)] {
        assert_pixel(&frame, x, y, theme.background, "empty frame");
    }
}

#[test]
fn capture_follows_a_resize() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    // A width that is not a multiple of wgpu's 256-byte row alignment.
    renderer.resize(333, 211);
    let frame = renderer.capture().unwrap();
    assert_eq!((frame.width, frame.height), (333, 211));
    assert_eq!(frame.rgba.len(), 333 * 211 * 4);
    assert_pixel(
        &frame,
        332.0,
        210.0,
        ResolvedTheme::default().background,
        "last pixel",
    );
}

#[test]
fn an_oversize_frame_is_an_error_not_a_panic() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.resize(100_000, 1);
    let error = renderer.capture().unwrap_err().to_string();
    assert!(error.contains("100000x1"), "{error}");
}

#[test]
fn rects_land_where_they_are_asked_to() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    // A vertical split divider: 1px line centered in a 17px gutter,
    // so it covers pixel column 400 exactly (an even gutter would put
    // the line on a pixel boundary and leave the pick to the driver).
    let gutter = Rect::new(392.0, 0.0, 17.0, num::f32_from_u32(HEIGHT));
    renderer.set_pane_frames(
        &[gutter],
        None,
        Rect::new(
            0.0,
            0.0,
            num::f32_from_u32(WIDTH),
            num::f32_from_u32(HEIGHT),
        ),
        Rect::new(
            0.0,
            0.0,
            num::f32_from_u32(WIDTH),
            num::f32_from_u32(HEIGHT),
        ),
    );
    let frame = renderer.capture().unwrap();
    assert_pixel(&frame, 400.0, 300.0, theme.ui.divider, "divider line");
    assert_pixel(&frame, 402.0, 300.0, theme.background, "just right of it");
    assert_pixel(&frame, 394.0, 300.0, theme.background, "gutter beside it");
    assert_pixel(&frame, 100.0, 300.0, theme.background, "far from it");
}

/// The shell's block cursor in a full-screen program must be visible
/// on ANY cell — including one with its own background color (vim's
/// cursorline, a status bar, a selected menu row). The cell's
/// background used to be painted over the block.
#[test]
fn the_block_cursor_shows_on_a_cell_with_its_own_background() {
    use flux_renderer::PaneView;
    use flux_types::{CellData, TerminalGrid};

    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let metrics = renderer.cell_metrics();
    let highlight = Color::new(0.8, 0.2, 0.2, 1.0);

    let mut grid = TerminalGrid::new(10, 4);
    grid.cells.fill(CellData {
        fg: theme.foreground,
        bg: theme.background,
        ..CellData::default()
    });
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

/// True if any pixel in the rect differs from `background`.
fn has_ink(frame: &Frame, rect: Rect, background: Color) -> bool {
    let bg = rgba(background);
    let across = num::u32_from_f32(rect.x)..num::u32_from_f32(rect.x + rect.width);
    let mut down = num::u32_from_f32(rect.y)..num::u32_from_f32(rect.y + rect.height);
    down.any(|py| across.clone().any(|px| !close(frame.pixel(px, py), bg)))
}

/// Underlined cells (SGR 4, and links) have a line under them in the
/// text's color; their neighbors do not.
#[test]
fn underlined_text_has_a_line_under_it() {
    use flux_renderer::PaneView;
    use flux_types::{CellData, CellFlags, TerminalGrid};

    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let ink = Color::new(0.0, 1.0, 1.0, 1.0);
    let metrics = renderer.cell_metrics();
    let mut grid = TerminalGrid::new(10, 4);
    grid.cells.fill(CellData {
        fg: theme.foreground,
        bg: theme.background,
        ..CellData::default()
    });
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
    use flux_types::{CellData, TerminalGrid};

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
    let mut grid = TerminalGrid::new(10, 4);
    grid.cells.fill(CellData {
        fg: theme.foreground,
        bg: theme.background,
        ..CellData::default()
    });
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
    let mut draw = |style, on| {
        renderer.set_cursor(style, on);
        renderer.set_input_bars(&[InputBar {
            origin: [0.0, 100.0],
            width: num::f32_from_u32(WIDTH),
            text: String::new(),
            cursor: Some((0, 0)),
            paint: Vec::new(),
        }]);
        let frame = renderer.capture().unwrap();
        bounds_of(&frame, cursor).map(|(_, top, _, bottom)| (top, bottom - top + 1))
    };
    let line_y = num::u32_from_f32(100.0 + cell.height);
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
        num::f32_from_u32(top + tall) >= 100.0 + 2.0 * cell.height - 1.0,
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

/// The input bar draws each character in the color it is handed, on
/// the right line of a text of several, and only in the bar being
/// typed in.
#[test]
fn the_input_bar_paints_its_text_as_told() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let red = Color::new(1.0, 0.0, 0.0, 1.0);
    let cell = renderer.cell_metrics();
    let bar = |cursor| InputBar {
        origin: [0.0, 100.0],
        width: num::f32_from_u32(WIDTH),
        text: "MM\nMMMM".into(),
        cursor,
        // The second and third M of the second line.
        paint: vec![flux_renderer::InputPaint {
            start: 4,
            end: 6,
            color: Some(red),
            underline: false,
        }],
    };
    renderer.set_input_bars(&[bar(Some((0, 0)))]);
    let frame = renderer.capture().unwrap();
    let (left, top, right, bottom) = bounds_of(&frame, red).expect("red text");
    let second_line = 100.0 + 2.0 * cell.height;
    assert!(
        num::f32_from_u32(top) >= second_line
            && num::f32_from_u32(bottom) < second_line + cell.height,
        "on the second line: {top}..{bottom}"
    );
    assert!(
        num::f32_from_u32(left) >= 3.0 * cell.width
            && num::f32_from_u32(right) < 5.0 * cell.width + 1.0,
        "its second and third characters: {left}..{right}"
    );

    // A bar nobody is typing in is drawn dim, whatever paint it has.
    renderer.set_input_bars(&[bar(None)]);
    let frame = renderer.capture().unwrap();
    assert_eq!(bounds_of(&frame, red), None);
}

/// The text-size keys and monitor changes rebuild the glyph atlas in
/// place. Text drawn afterwards must come from the new atlas: right
/// size, real glyphs, and nothing where the smaller text stopped.
#[test]
fn text_is_redrawn_at_the_new_size_after_a_font_rebuild() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let draw = |renderer: &mut Renderer| {
        renderer.set_input_bars(&[InputBar {
            origin: [0.0, 100.0],
            width: num::f32_from_u32(WIDTH),
            text: "MMMM".into(),
            cursor: None,
            paint: Vec::new(),
        }]);
        renderer.capture().unwrap()
    };

    let small = renderer.cell_metrics();
    let before = draw(&mut renderer);
    // Prompt is 2 cells; the four Ms fill cells 2..6 of the row below
    // the bar's top rule.
    let text_y = 100.0 + small.height;
    let typed = Rect::new(2.0 * small.width, text_y, 4.0 * small.width, small.height);
    assert!(has_ink(&before, typed, theme.background));

    renderer.rebuild_font(menlo(40.0)).unwrap();
    let big = renderer.cell_metrics();
    assert!(
        big.width > small.width * 1.8 && big.height > small.height * 1.8,
        "20px → 40px should about double the cell"
    );
    let after = draw(&mut renderer);
    let text_y = 100.0 + big.height;
    // The last M now sits well right of where the small text ended.
    let last = Rect::new(5.0 * big.width, text_y, big.width, big.height);
    assert!(has_ink(&after, last, theme.background));
    // And past the text there is nothing — no garbage quads from
    // regions that pointed into the old atlas.
    let past = Rect::new(
        7.0 * big.width,
        text_y + 2.0,
        num::f32_from_u32(WIDTH) - 8.0 * big.width,
        big.height - 4.0,
    );
    assert!(!has_ink(&after, past, theme.background));

    // Many rebuilds in a row (a held key) keep working.
    for size in [22.0, 24.0, 26.0, 28.0, 30.0, 20.0] {
        renderer.rebuild_font(menlo(size)).unwrap();
    }
    let back = renderer.cell_metrics();
    assert_eq!((back.width, back.height), (small.width, small.height));
    assert_eq!(draw(&mut renderer), before, "same size, same pixels");

    assert!(renderer.rebuild_font(menlo(0.0)).is_err());
    assert!(renderer.rebuild_font(menlo(f32::NAN)).is_err());
}

/// The overlay dims the window, draws its panel in the middle over
/// everything, and leaves nothing behind when hidden.
#[test]
fn overlay_dims_the_window_and_goes_away_cleanly() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let panel = OverlayPanel {
        title: "Keyboard shortcuts".into(),
        sections: vec![OverlaySection {
            heading: Some("Tabs".into()),
            rows: vec![OverlayRow {
                label: "New tab".into(),
                hint: "Cmd+T".into(),
            }],
        }],
        columns: 1,
        ..OverlayPanel::default()
    };
    renderer.set_overlay(Some(&panel));
    let frame = renderer.capture().unwrap();

    // Corner: the theme background under a 45% black scrim.
    let dimmed = Color::new(
        theme.background.r * 0.55,
        theme.background.g * 0.55,
        theme.background.b * 0.55,
        1.0,
    );
    assert_pixel(&frame, 3.0, 3.0, dimmed, "dimmed corner");
    // Middle of the window: inside the panel, on its bottom padding
    // row or between glyphs — find the panel background nearby.
    let center_row: Vec<[u8; 4]> = (300..500).map(|x| frame.pixel(x, 300)).collect();
    let panel_bg = rgba(theme.ui.popup_bg);
    assert!(
        center_row.iter().any(|p| close(*p, panel_bg)),
        "no panel background along the window's middle row"
    );

    renderer.set_overlay(None);
    let frame = renderer.capture().unwrap();
    assert_pixel(&frame, 3.0, 3.0, theme.background, "corner after hiding");
    assert_pixel(
        &frame,
        400.0,
        300.0,
        theme.background,
        "middle after hiding",
    );
}

/// Regression for the popup drawing at the window's left edge instead
/// of over the pane that owns it (wrong with the sidebar shown, or in
/// a right-hand split).
#[test]
fn autocomplete_popup_is_drawn_over_its_own_pane() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let metrics = renderer.cell_metrics();
    let (cell_w, cell_h) = (metrics.width, metrics.height);

    // A pane occupying the right half of the window.
    let pane = Rect::new(400.0, 0.0, 400.0, num::f32_from_u32(HEIGHT));
    let bar_y = num::f32_from_u32(HEIGHT) - 3.0 * cell_h;
    renderer.set_input_bars(&[InputBar {
        origin: [pane.x, bar_y],
        width: pane.width,
        text: "cd s".into(),
        cursor: Some((0, 4)),
        paint: Vec::new(),
    }]);
    let cursor_row_y = bar_y + cell_h;
    let anchor_col = 4 + flux_renderer::INPUT_PREFIX_COLS;
    renderer.set_autocomplete_popup(&CompletionMenu {
        candidates: &[
            ("src/".into(), PopupKind::Directory),
            ("scripts/".into(), PopupKind::Directory),
        ],
        selected: 0,
        pane_x: pane.x,
        pane_w: pane.width,
        col: anchor_col,
        row_y: cursor_row_y,
        detail: None,
    });
    let (rows, row_h, count) = renderer.autocomplete_rows().expect("the menu");
    let frame = renderer.capture().unwrap();

    // Two rows, standing above the cursor's row, their left edge at
    // the cursor's column inside the pane.
    assert_eq!(count, 2);
    assert!((rows.x - (pane.x + num::f32_from_usize(anchor_col) * cell_w)).abs() <= 1.0);
    assert!(rows.y + rows.height <= cursor_row_y);
    assert!(rows.y + rows.height > cursor_row_y - cell_h);
    let sample_x = rows.x + rows.width - 8.0;
    let (lit_y, plain_y) = (rows.y + row_h * 0.5, rows.y + row_h * 1.5);
    // Where the popup used to be drawn: the same column measured from
    // the window's left edge.
    let old_x = num::f32_from_usize(anchor_col) * cell_w + cell_w * 0.5;
    for (x, y, color, what) in [
        // The end of each row, past its words: the lit one and the plain.
        (sample_x, lit_y, theme.ui.popup_selected_bg, "selected row"),
        (sample_x, plain_y, theme.ui.popup_bg, "second row"),
        // Nothing may be there now.
        (old_x, lit_y, theme.background, "left pane stays clear"),
        // It is a card and no wider: nothing but its shadow beside it,
        // and the pane's own color well clear of it.
        (
            rows.x + rows.width + 120.0,
            lit_y,
            theme.background,
            "right of the card",
        ),
    ] {
        assert_pixel(&frame, x, y, color, what);
    }
}

/// An input bar along the foot of the window with `cd ` typed in
/// it. Says where the completion menu for it is anchored: the
/// cursor's column, and the top of its row.
fn bar_to_complete_in(renderer: &mut Renderer) -> (usize, f32) {
    let cell_h = renderer.cell_metrics().height;
    let bar_y = num::f32_from_u32(HEIGHT) - 3.0 * cell_h;
    renderer.set_input_bars(&[InputBar {
        origin: [0.0, bar_y],
        width: num::f32_from_u32(WIDTH),
        text: "cd ".into(),
        cursor: Some((0, 3)),
        paint: Vec::new(),
    }]);
    (3 + flux_renderer::INPUT_PREFIX_COLS, bar_y + cell_h)
}

/// Show a menu of four names, one of each kind but the last, with
/// the second lit and a card about it.
fn show_a_menu_of_kinds(renderer: &mut Renderer, anchor_col: usize, cursor_row_y: f32) {
    let detail = flux_renderer::MenuDetail {
        path: "plans/laravel-rust/".into(),
        facts: vec!["Directory · 12 items".into(), "Changed 2 days ago".into()],
        mode: Some("rwxr-xr-x".into()),
    };
    renderer.set_autocomplete_popup(&CompletionMenu {
        candidates: &[
            ("audits/".into(), PopupKind::Directory),
            ("laravel-rust/".into(), PopupKind::Directory),
            ("plan-2026-10-22.md".into(), PopupKind::File),
            ("current".into(), PopupKind::Symlink),
        ],
        selected: 1,
        pane_x: 0.0,
        pane_w: num::f32_from_u32(WIDTH),
        col: anchor_col,
        row_y: cursor_row_y,
        detail: Some(&detail),
    });
}

/// With no card asked for none is drawn, and a hidden menu has no
/// rows.
fn assert_the_card_and_the_menu_go_away(
    renderer: &mut Renderer,
    anchor_col: usize,
    cursor_row_y: f32,
) {
    renderer.set_autocomplete_popup(&CompletionMenu {
        candidates: &[("audits/".into(), PopupKind::Directory)],
        selected: 0,
        pane_x: 0.0,
        pane_w: num::f32_from_u32(WIDTH),
        col: anchor_col,
        row_y: cursor_row_y,
        detail: None,
    });
    assert_eq!(renderer.autocomplete_detail_rect(), None);
    renderer.hide_autocomplete_popup();
    assert_eq!(renderer.autocomplete_rows(), None);
}

/// Each row carries an icon in its kind's color, the name, and the
/// kind in words. With `FLUX_SNAPSHOT_DIR` set the frame is also
/// saved for a look by eye.
#[test]
fn autocomplete_popup_rows_show_an_icon_per_kind() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    let (anchor_col, cursor_row_y) = bar_to_complete_in(&mut renderer);
    show_a_menu_of_kinds(&mut renderer, anchor_col, cursor_row_y);
    let (rows, row_h, count) = renderer.autocomplete_rows().expect("the menu");
    let card = renderer.autocomplete_detail_rect().expect("its card");
    let frame = renderer.capture().unwrap();
    if let Some(dir) = std::env::var_os("FLUX_SNAPSHOT_DIR") {
        let path = std::path::PathBuf::from(dir).join("popup-kinds.png");
        frame.write_png(&path).unwrap();
    }
    assert_eq!(count, 4);

    // The first part of each row holds its icon, then its name.
    let lead = |row: usize| {
        [
            rows.x + 6.0,
            rows.y + num::f32_from_usize(row) * row_h + 2.0,
        ]
    };
    let lead_size = [rows.width * 0.5, row_h - 4.0];
    for (row, bg, ink) in [
        (0, ui.popup_bg, ui.popup_directory),
        (1, ui.popup_selected_bg, ui.popup_selected_text),
        (2, ui.popup_bg, ui.popup_file),
        (3, ui.popup_bg, ui.popup_symlink),
    ] {
        assert!(
            ink_in(&frame, lead(row), lead_size, bg),
            "row {row}: an icon and a name"
        );
        assert!(
            has_color(&frame, lead(row), lead_size, ink),
            "row {row}: in its kind's color"
        );
    }
    // The card is beside the menu, ends no lower than it, and has
    // words in it.
    assert!(card.x >= rows.x + rows.width);
    assert!(card.y + card.height <= rows.y + rows.height + 8.0);
    assert!(ink_in(
        &frame,
        [card.x + 6.0, card.y + 6.0],
        [card.width - 12.0, card.height - 12.0],
        ui.popup_bg
    ));

    assert_the_card_and_the_menu_go_away(&mut renderer, anchor_col, cursor_row_y);
}

/// Regression (review): in a narrow split the popup kept its full
/// width and drew over the neighboring pane. It now stops inside its
/// own pane and cuts the name.
#[test]
fn autocomplete_popup_stays_inside_a_narrow_pane() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let metrics = renderer.cell_metrics();
    let (cell_w, cell_h) = (metrics.width, metrics.height);

    // A left-hand pane 30 cells wide; the rest belongs to a neighbor.
    let pane_w = 30.0 * cell_w + 1.0;
    let bar_y = num::f32_from_u32(HEIGHT) - 3.0 * cell_h;
    renderer.set_input_bars(&[InputBar {
        origin: [0.0, bar_y],
        width: pane_w,
        text: "cd ".into(),
        cursor: Some((0, 3)),
        paint: Vec::new(),
    }]);
    let cursor_row_y = bar_y + cell_h;
    let name = "a-directory-with-a-very-long-name-indeed/";
    let show = |renderer: &mut Renderer, width: f32| {
        renderer.set_autocomplete_popup(&CompletionMenu {
            candidates: &[(name.into(), PopupKind::Directory)],
            selected: 0,
            pane_x: 0.0,
            pane_w: width,
            col: 3 + flux_renderer::INPUT_PREFIX_COLS,
            row_y: cursor_row_y,
            detail: None,
        });
    };
    show(&mut renderer, pane_w);
    let (rows, row_h, _) = renderer.autocomplete_rows().expect("the menu");
    let frame = renderer.capture().unwrap();

    let ui = theme.ui;
    // The card is inside the pane, edge to edge of what it has.
    assert!(rows.x >= 0.0 && rows.x + rows.width <= pane_w);
    assert!(rows.width > pane_w * 0.8, "it uses the room: {rows:?}");
    assert_pixel(
        &frame,
        // Inside the lit row's end, past the last word.
        rows.x + rows.width - 8.0,
        rows.y + row_h * 0.5,
        ui.popup_selected_bg,
        "row end",
    );
    // Well clear of its shadow, the neighbor is untouched.
    assert!(
        !has_color(
            &frame,
            [pane_w + 2.0, rows.y],
            [10.0 * cell_w, row_h],
            ui.popup_selected_bg
        ),
        "nothing of the row is drawn over the neighboring pane"
    );

    // A pane too narrow for an icon and one letter: no menu at all.
    show(&mut renderer, 40.0);
    assert_eq!(renderer.autocomplete_rows(), None);
}

/// The leftmost and rightmost pixel of `color` anywhere in `frame`.
fn span_of(frame: &Frame, color: Color) -> Option<(u32, u32)> {
    let want = rgba(color);
    let mut span: Option<(u32, u32)> = None;
    for y in 0..frame.height {
        for x in 0..frame.width {
            if close(frame.pixel(x, y), want) {
                span = Some(span.map_or((x, x), |(lo, hi)| (lo.min(x), hi.max(x))));
            }
        }
    }
    span
}

/// A notice sits in the middle of the strip it is given (the window
/// less the sidebar), not the middle of the window, and each tone
/// has its own colors. Seen by eye first: a warning ran over the
/// sidebar, and "zoomed" was drawn in the warning's red.
#[test]
fn a_notice_is_centered_in_its_area_in_its_tone() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    let (left, width) = (300.0, num::f32_from_u32(WIDTH) - 300.0);
    renderer.set_notice_area(left, width);

    renderer.set_notice("hi", NoticeTone::Warning);
    let frame = renderer.capture().unwrap();
    let (lo, hi) = span_of(&frame, ui.notice_bg).expect("a warning-colored box");
    assert!(
        num::f32_from_u32(lo) >= left,
        "starts at {lo}, left of its area"
    );
    let middle = num::f32_from_u32(lo + hi) / 2.0;
    assert!(
        (middle - (left + width / 2.0)).abs() < 2.0,
        "centered at {middle}, not in the middle of its area"
    );

    renderer.set_notice("hi", NoticeTone::Info);
    let frame = renderer.capture().unwrap();
    assert_eq!(span_of(&frame, ui.notice_bg), None, "no warning color");
    let info = span_of(&frame, ui.popup_selected_bg).expect("an info-colored box");
    assert_eq!(info, (lo, hi), "same place, other color");

    // Too wide for its strip: it starts at the strip's edge.
    renderer.set_notice_area(left, 10.0);
    renderer.set_notice("hi", NoticeTone::Warning);
    let frame = renderer.capture().unwrap();
    let (lo, _) = span_of(&frame, ui.notice_bg).unwrap();
    assert!((num::f32_from_u32(lo) - left).abs() < 1.5, "starts at {lo}");
}

/// The box around every pixel of `color` in the frame.
fn bounds_of(frame: &Frame, color: Color) -> Option<(u32, u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for y in 0..frame.height {
        for x in 0..frame.width {
            if close(frame.pixel(x, y), rgba(color)) {
                let (x0, y0, x1, y1) = found.unwrap_or((x, y, x, y));
                found = Some((x0.min(x), y0.min(y), x1.max(x), y1.max(y)));
            }
        }
    }
    found
}

fn plain_panel() -> OverlayPanel {
    OverlayPanel {
        title: "Change theme".into(),
        sections: vec![OverlaySection {
            heading: None,
            rows: vec![OverlayRow {
                label: "Tokyo Night".into(),
                hint: "built in".into(),
            }],
        }],
        columns: 1,
        // No dimming, so the window around the panel keeps its color.
        clear_backdrop: true,
        ..OverlayPanel::default()
    }
}

/// An overlay panel has round corners: the very corner of its box
/// shows what is behind it, while the edges and the inside are drawn.
#[test]
fn an_overlay_panel_has_round_corners() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    renderer.set_ui_scale(2.0);
    renderer.set_overlay(Some(&plain_panel()));
    let frame = renderer.capture().unwrap();

    let (x0, y0, x1, y1) = bounds_of(&frame, theme.ui.divider).expect("the panel has a border");
    assert!(x1 - x0 > 100 && y1 - y0 > 60, "the border is panel-sized");
    // 10pt corners at 2x are 20px: well inside that, on the edge.
    let mid_x = u32::midpoint(x0, x1);
    assert_pixel(
        &frame,
        num::f32_from_u32(mid_x),
        num::f32_from_u32(y0),
        theme.ui.divider,
        "top edge",
    );
    for (x, y, which) in [
        (x0, y0, "top left"),
        (x1, y0, "top right"),
        (x0, y1, "bottom left"),
        (x1, y1, "bottom right"),
    ] {
        let got = frame.pixel(x, y);
        assert!(
            !close(got, rgba(theme.ui.divider)) && !close(got, rgba(theme.ui.popup_bg)),
            "the {which} corner pixel is part of the panel ({got:?}): the corner is square"
        );
    }
    // Just inside where the curve ends, the panel is filled.
    assert_pixel(
        &frame,
        num::f32_from_u32(x0 + 22),
        num::f32_from_u32(y0 + 22),
        theme.ui.popup_bg,
        "inside the corner",
    );
}

/// The panel casts a soft shadow: darker than the window just below
/// it, fading to nothing further away.
#[test]
fn an_overlay_panel_casts_a_shadow_that_fades() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    renderer.set_ui_scale(2.0);
    renderer.set_overlay(Some(&plain_panel()));
    let frame = renderer.capture().unwrap();
    let (x0, _, x1, y1) = bounds_of(&frame, theme.ui.divider).expect("the panel has a border");
    let mid_x = u32::midpoint(x0, x1);

    let light = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    let window = light(rgba(theme.background));
    let near = light(frame.pixel(mid_x, y1 + 6));
    let further = light(frame.pixel(mid_x, y1 + 40));
    assert!(
        near + 12 < window,
        "no shadow under the panel: {near} against a window of {window}"
    );
    assert!(
        near < further,
        "the shadow does not fade: {near} near, {further} further out"
    );
    assert_pixel(&frame, 5.0, 5.0, theme.background, "far from the panel");
}

/// The sidebar button in the titlebar is sized in points: on a 2x
/// screen it is drawn twice as large, not left at 1x size.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "doubling the scale doubles each size exactly; that is the claim under test"
)]
fn the_titlebar_button_grows_with_the_screen_scale() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let ink_width = |renderer: &mut Renderer, scale: f32| {
        renderer.set_ui_scale(scale);
        renderer.set_titlebar(34.0 * scale, 78.0 * scale);
        let frame = renderer.capture().unwrap();
        let (x0, y0, x1, y1) = bounds_of(&frame, theme.ui.tab_text)
            .expect("the button is drawn in the tab text color");
        let (_, _, hit_w, _) = renderer.titlebar_toggle_rect();
        (x1 - x0 + 1, y1 - y0 + 1, hit_w)
    };
    let (w1, h1, hit1) = ink_width(&mut renderer, 1.0);
    let (w2, h2, hit2) = ink_width(&mut renderer, 2.0);
    // Thin strokes are mostly soft-edged pixels at 1x, so only the
    // 2x size is held to a number; 1x must be smaller and there.
    assert!(
        (20..=32).contains(&w2) && (20..=32).contains(&h2),
        "at 2x the icon is {w2}x{h2}, expected most of a 32px square"
    );
    assert!(
        w1 >= 6 && h1 >= 6 && w1 * 3 < w2 * 2 && h1 * 3 < h2 * 2,
        "at 1x the icon is {w1}x{h1}, against {w2}x{h2} at 2x"
    );
    assert_eq!(hit2, hit1 * 2.0, "the clickable area scales too");
}

/// A one-row panel with nothing else in the label's color.
fn one_row(label: &str, hint: &str, query: Option<&str>) -> OverlayPanel {
    OverlayPanel {
        title: String::new(),
        query: query.map(str::to_string),
        sections: vec![OverlaySection {
            heading: None,
            rows: vec![OverlayRow {
                label: label.into(),
                hint: hint.into(),
            }],
        }],
        columns: 1,
        clear_backdrop: true,
        ..OverlayPanel::default()
    }
}

#[cfg(test)]
fn draw(renderer: &mut Renderer, panel: &OverlayPanel) -> Frame {
    renderer.set_ui_scale(2.0);
    renderer.set_overlay(Some(panel));
    renderer.capture().unwrap()
}

/// Panels are set in a proportional font: eight `i`s take far less
/// room than eight `M`s. In the terminal's font they are the same.
#[test]
fn panel_text_is_proportional() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ink = ResolvedTheme::default().ui.input_text;
    let span = |renderer: &mut Renderer, label: &str| {
        let frame = draw(renderer, &one_row(label, "", None));
        let (x0, _, x1, _) = bounds_of(&frame, ink).expect("the label is drawn");
        x1 - x0
    };
    let narrow = span(&mut renderer, "iiiiiiii");
    let wide = span(&mut renderer, "MMMMMMMM");
    assert!(
        wide > narrow * 2,
        "eight Ms are {wide}px and eight is {narrow}px: that is not a proportional font"
    );
}

/// A hint ends on the same right edge whatever its length, and is
/// not cut while its row has room.
#[test]
fn hints_end_on_one_edge_and_are_kept_whole() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let edges = |renderer: &mut Renderer, hint: &str| {
        let frame = draw(renderer, &one_row("Go", hint, None));
        let (x0, _, x1, _) = bounds_of(&frame, theme.ui.input_dim).expect("the hint is drawn");
        let (_, _, panel_right, _) = bounds_of(&frame, theme.ui.divider).unwrap();
        (x0, x1, panel_right)
    };
    let (short_left, short_right, panel_right) = edges(&mut renderer, "Cmd+T");
    let (long_left, long_right, _) = edges(&mut renderer, "Cmd+Shift+WWWW");
    assert!(
        short_right.abs_diff(long_right) <= 3,
        "hints end at {short_right} and {long_right}"
    );
    assert!(
        short_right < panel_right && panel_right - short_right < 60,
        "the hint ends at {short_right}, the panel at {panel_right}"
    );
    // The long one is wider by about its extra letters: nothing cut.
    assert!(
        short_left - long_left > 100,
        "the long hint starts at {long_left}, the short at {short_left}: was it cut?"
    );
}

/// The search line has a thin text cursor that moves with what is
/// typed.
#[test]
fn the_search_line_has_a_thin_cursor_after_the_text() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    // A color nothing else on screen has.
    let cursor = Color::new(1.0, 0.0, 1.0, 1.0);
    let mut ui = ResolvedTheme::default().ui;
    ui.cursor = cursor;
    renderer.set_ui_theme(ui);
    let caret = |renderer: &mut Renderer, query: &str| {
        let frame = draw(renderer, &one_row("Go", "", Some(query)));
        bounds_of(&frame, cursor).expect("the search line has a cursor")
    };
    let (x0, y0, x1, y1) = caret(&mut renderer, "");
    assert!(
        x1 - x0 < 4 && y1 - y0 > 20,
        "an empty search line's cursor is {}x{}",
        x1 - x0 + 1,
        y1 - y0 + 1
    );
    let (typed_x, ..) = caret(&mut renderer, "split");
    assert!(
        typed_x > x0 + 30,
        "the cursor is at {typed_x} after typing, {x0} before"
    );
}

/// Panel text has its own size: making the terminal's text bigger
/// does not change it, and it is still drawn after the glyph atlas
/// is rebuilt.
#[test]
fn panel_text_keeps_its_size_when_the_terminal_font_changes() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ink = ResolvedTheme::default().ui.input_text;
    let size = |renderer: &mut Renderer| {
        let frame = draw(renderer, &one_row("Hxhx Hxhx", "", None));
        let (x0, y0, x1, y1) = bounds_of(&frame, ink).expect("the label is drawn");
        (x1 - x0, y1 - y0)
    };
    let before = size(&mut renderer);
    renderer.rebuild_font(menlo(34.0)).unwrap();
    let after = size(&mut renderer);
    assert_eq!(
        before, after,
        "the label changed size with the terminal font"
    );
}

/// A change to the sidebar alone sends only the sidebar's part of the
/// draw list (a working tab's bar changes it many times a second).
/// What is painted before it stays as it was, what is painted after
/// it moves to its new place, and a longer or shorter sidebar is no
/// different.
#[test]
fn a_sidebar_change_leaves_the_rest_of_the_window_as_it_was() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let running = Color::new(0.0, 1.0, 0.0, 1.0);
    let mut ui = ResolvedTheme::default().ui;
    ui.sidebar_running = running;
    renderer.set_ui_theme(ui);
    let cell = renderer.cell_metrics();
    // Painted before the sidebar: an input bar's text. After it: a
    // notice.
    renderer.set_input_bars(&[InputBar {
        origin: [320.0, 400.0],
        width: 400.0,
        text: "MMMM".into(),
        cursor: None,
        paint: Vec::new(),
    }]);
    renderer.set_notice_area(320.0, 400.0);
    renderer.set_notice("still here", NoticeTone::Info);
    let notice_left = renderer.notice_left().unwrap();
    let mut entries = |count: usize, sweep| {
        let list: Vec<_> = (0..count)
            .map(|_| {
                let mut entry = tab("build", flux_renderer::TabStatus::Idle);
                entry.sweep = sweep;
                entry
            })
            .collect();
        renderer.set_sidebar(&list, 0, None, full(300.0));
        renderer.capture().unwrap()
    };
    let background = ResolvedTheme::default().background;
    let typed = Rect::new(
        320.0 + 2.0 * cell.width,
        400.0 + cell.height,
        4.0 * cell.width,
        cell.height,
    );
    let check = |frame: &Frame, what: &str| {
        assert!(
            has_ink(frame, typed, background),
            "{what}: the input bar's text is gone"
        );
        assert!(
            has_ink(frame, Rect::new(notice_left, 0.0, 200.0, 120.0), background),
            "{what}: the notice is gone"
        );
    };
    let frame = entries(1, None);
    check(&frame, "one entry");
    assert_eq!(bounds_of(&frame, running), None);
    let frame = entries(4, Some(flux_renderer::Sweep::Filled(0.5)));
    check(&frame, "four entries with bars");
    let (_, top, _, bottom) = bounds_of(&frame, running).expect("bars");
    assert!(bottom - top > 100, "four bars, one under another");
    let frame = entries(1, Some(flux_renderer::Sweep::Sliding(0.5)));
    check(&frame, "back to one");
    let (_, top, _, bottom) = bounds_of(&frame, running).expect("a bar");
    assert!(bottom - top < 20, "one bar: nothing left over from four");
}

/// A working entry's bar: filled as far as the program says, or a
/// comet whose head is further along the later it is in its crossing.
#[test]
fn a_working_entry_draws_its_bar() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let running = Color::new(0.0, 1.0, 0.0, 1.0);
    let mut ui = ResolvedTheme::default().ui;
    ui.sidebar_running = running;
    renderer.set_ui_theme(ui);
    let mut right_end = |sweep| {
        let mut entry = tab("build", flux_renderer::TabStatus::Idle);
        entry.sweep = sweep;
        renderer.set_sidebar(&[entry], 0, None, full(300.0));
        let frame = renderer.capture().unwrap();
        bounds_of(&frame, running).map(|(_, _, right, _)| right)
    };
    assert_eq!(right_end(None), None, "no bar on an idle entry");
    let third = right_end(Some(flux_renderer::Sweep::Filled(0.33))).expect("a bar");
    let most = right_end(Some(flux_renderer::Sweep::Filled(0.9))).expect("a bar");
    assert!(most > third + 100, "filled further: {third} then {most}");

    let early = right_end(Some(flux_renderer::Sweep::Sliding(0.35))).expect("a comet");
    let late = right_end(Some(flux_renderer::Sweep::Sliding(0.65))).expect("a comet");
    assert!(late > early + 40, "its head moves on: {early} then {late}");
}

fn tab(title: &str, status: flux_renderer::TabStatus) -> flux_renderer::SidebarEntry {
    flux_renderer::SidebarEntry {
        title: title.into(),
        subtitle: "main".into(),
        status,
        icon: flux_renderer::Icon::SquareTerminal,
        hint: "⌘1".into(),
        sweep: None,
    }
}

/// The full panel, `width` pixels wide, from the window's top.
const fn full(width: f32) -> flux_renderer::SidebarLook {
    flux_renderer::SidebarLook {
        width,
        top: 0.0,
        labels: 1.0,
        floating: false,
    }
}

/// The focused sidebar entry is a rounded highlight set in from the
/// panel's edges, not a bar across it.
#[test]
fn the_focused_sidebar_entry_is_an_inset_rounded_highlight() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    renderer.set_ui_scale(2.0);
    let entries = [tab("flux", flux_renderer::TabStatus::Idle)];
    renderer.set_sidebar(&entries, 0, None, full(400.0));
    let frame = renderer.capture().unwrap();

    let (x0, y0, x1, y1) = bounds_of(&frame, ui.tab_focused_bg).expect("a highlight is drawn");
    assert!(
        x0 >= 10 && x1 <= 390,
        "the highlight spans {x0}..{x1} of a 400px panel"
    );
    assert!(y1 - y0 > 70, "the highlight is {}px tall", y1 - y0);
    // Its corner pixel is the panel showing through.
    assert_pixel(
        &frame,
        num::f32_from_u32(x0),
        num::f32_from_u32(y0),
        ui.tab_bg,
        "highlight corner",
    );
    assert_pixel(
        &frame,
        2.0,
        num::f32_from_u32(u32::midpoint(y0, y1)),
        ui.tab_bg,
        "panel edge",
    );
}

/// Status dots are drawn shapes: a filled disc for running, a ring
/// for waiting, nothing for idle.
#[test]
fn sidebar_status_dots_are_discs_and_rings() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    renderer.set_ui_scale(2.0);
    // Focus an entry that is not shown, so nothing else is in play.
    let dot = |renderer: &mut Renderer, status| {
        renderer.set_sidebar(&[tab("x", status)], 9, None, full(400.0));
        let frame = renderer.capture().unwrap();
        bounds_of(&frame, ui.sidebar_running).map(|(x0, y0, x1, y1)| {
            let center = frame.pixel(u32::midpoint(x0, x1), u32::midpoint(y0, y1));
            (
                x1 - x0 + 1,
                y1 - y0 + 1,
                close(center, rgba(ui.sidebar_running)),
            )
        })
    };
    assert_eq!(dot(&mut renderer, flux_renderer::TabStatus::Idle), None);
    let (w, h, filled) = dot(&mut renderer, flux_renderer::TabStatus::Running).unwrap();
    assert!(
        (13..=17).contains(&w) && (13..=17).contains(&h),
        "a {w}x{h} dot"
    );
    assert!(filled, "a running dot is filled");
    let (w, h, filled) = dot(&mut renderer, flux_renderer::TabStatus::Waiting).unwrap();
    assert!(
        (13..=17).contains(&w) && (13..=17).contains(&h),
        "a {w}x{h} ring"
    );
    assert!(!filled, "a waiting dot is a ring");
}

/// The sidebar is sized in points: everything doubles on a 2x screen.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "doubling the scale doubles each size exactly; that is the claim under test"
)]
fn sidebar_entries_grow_with_the_screen_scale() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_ui_scale(1.0);
    let (h1, pad1) = (renderer.sidebar_entry_height(), renderer.sidebar_top_pad());
    let close1 = renderer.sidebar_close_rect(0, 200.0, 34.0);
    renderer.set_ui_scale(2.0);
    assert_eq!(renderer.sidebar_entry_height(), h1 * 2.0);
    assert_eq!(renderer.sidebar_top_pad(), pad1 * 2.0);
    let close2 = renderer.sidebar_close_rect(0, 400.0, 68.0);
    assert_eq!(close2.width, close1.width * 2.0);
    assert_eq!(close2.x, close1.x * 2.0);
}

/// A query too wide for the search field keeps its end in view: the
/// cursor stays inside the panel, at the field's far end.
#[test]
fn a_long_wide_query_keeps_its_end_and_the_cursor_in_the_field() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let cursor = Color::new(1.0, 0.0, 1.0, 1.0);
    let mut ui = ResolvedTheme::default().ui;
    ui.cursor = cursor;
    let divider = ui.divider;
    renderer.set_ui_theme(ui);
    let frame = draw(&mut renderer, &one_row("Go", "", Some(&"W".repeat(80))));
    let (caret_x, ..) = bounds_of(&frame, cursor).expect("the search line has a cursor");
    let (panel_left, _, panel_right, _) = bounds_of(&frame, divider).unwrap();
    assert!(
        caret_x < panel_right,
        "the cursor is at {caret_x}, past the panel's edge at {panel_right}"
    );
    assert!(
        caret_x > u32::midpoint(panel_left, panel_right),
        "the cursor is at {caret_x}: the end of the query is not in view"
    );
}

/// A label too long for its row stops short of the hint.
#[test]
fn a_long_label_stops_short_of_its_hint() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    renderer.resize(420, HEIGHT);
    let frame = draw(
        &mut renderer,
        &one_row(&"MW".repeat(40), "Cmd+Shift+Enter", None),
    );
    let (_, _, label_right, _) = bounds_of(&frame, theme.ui.input_text).expect("a label");
    let (hint_left, _, hint_right, _) = bounds_of(&frame, theme.ui.input_dim).expect("a hint");
    assert!(
        label_right + 10 < hint_left,
        "the label ends at {label_right}, the hint starts at {hint_left}"
    );
    assert!(
        hint_right < 420,
        "the hint ends at {hint_right}, off the window"
    );
}

/// What is cut from a too-long query is its start. The letter before
/// the cursor is the last one typed (a tall `W`), not an ellipsis,
/// which has ink only at the foot of the line.
#[test]
fn a_long_query_is_cut_at_its_start_not_its_end() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let cursor = Color::new(1.0, 0.0, 1.0, 1.0);
    let mut ui = ResolvedTheme::default().ui;
    ui.cursor = cursor;
    let ink = ui.input_text;
    renderer.set_ui_theme(ui);
    let mut panel = one_row("", "", Some(&"W".repeat(80)));
    panel.sections.clear();
    let frame = draw(&mut renderer, &panel);
    let (caret_x, caret_top, _, caret_bottom) =
        bounds_of(&frame, cursor).expect("the search line has a cursor");
    let mut upper_half = caret_top..u32::midpoint(caret_top, caret_bottom);
    let tall_ink =
        upper_half.any(|y| (caret_x - 10..caret_x).any(|x| close(frame.pixel(x, y), rgba(ink))));
    assert!(
        tall_ink,
        "no letter stands just before the cursor: the query's end was cut"
    );
}

/// In a sheet with several columns, a heading wider than its column
/// is cut there, not run into the next column.
#[test]
fn a_wide_heading_keeps_to_its_column() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let rows = |label: &str| -> Vec<OverlayRow> {
        (0..4)
            .map(|_| OverlayRow {
                label: label.into(),
                hint: String::new(),
            })
            .collect()
    };
    let panel = OverlayPanel {
        sections: vec![
            OverlaySection {
                heading: Some("W".repeat(60)),
                rows: rows("a"),
            },
            OverlaySection {
                heading: None,
                rows: rows("b"),
            },
        ],
        columns: 2,
        clear_backdrop: true,
        ..OverlayPanel::default()
    };
    let frame = draw(&mut renderer, &panel);
    let (_, _, heading_right, _) = bounds_of(&frame, theme.ui.accent).expect("a heading");
    let (panel_left, _, panel_right, _) = bounds_of(&frame, theme.ui.divider).unwrap();
    let middle = u32::midpoint(panel_left, panel_right);
    assert!(
        heading_right < middle,
        "the heading runs to {heading_right}, past the middle of the panel at {middle}: \
         it is in the second column"
    );
}

/// A line break in a label is drawn as a space: the text after it is
/// still there.
#[test]
fn text_after_a_line_break_is_still_drawn() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ink = ResolvedTheme::default().ui.input_text;
    let span = |renderer: &mut Renderer, label: &str| {
        let frame = draw(renderer, &one_row(label, "", None));
        let (x0, _, x1, _) = bounds_of(&frame, ink).expect("the label is drawn");
        x1 - x0
    };
    let first = span(&mut renderer, "MM");
    let both = span(&mut renderer, "MM\nMM");
    assert!(
        both > first * 2,
        "{both}px with the second line, {first}px without"
    );
}

/// A notice is a pill with round corners, and one too long for its
/// strip is cut to fit inside it.
#[test]
fn a_notice_is_a_pill_that_stays_in_its_strip() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    renderer.set_ui_scale(2.0);
    let (left, width) = (200.0, 300.0);
    renderer.set_notice_area(left, width);
    renderer.set_notice(&"a very long notice ".repeat(12), NoticeTone::Warning);
    let frame = renderer.capture().unwrap();
    let (x0, y0, x1, y1) = bounds_of(&frame, ui.notice_bg).expect("a warning-colored box");
    assert!(
        num::f32_from_u32(x0) >= left && num::f32_from_u32(x1) <= left + width,
        "the notice spans {x0}..{x1}, outside its strip {left}..{}",
        left + width
    );
    assert!(x1 - x0 > 200, "the notice is only {}px wide", x1 - x0);
    for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
        assert!(
            !close(frame.pixel(x, y), rgba(ui.notice_bg)),
            "the corner at ({x}, {y}) is filled: the box is square"
        );
    }
}

/// Every icon Flux names has a glyph in the icon font it ships.
#[test]
fn every_icon_is_in_the_icon_font() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    assert_eq!(renderer.missing_icons(), vec![]);
}

/// The search line starts with a search icon, not a letter: its ink
/// is a square-ish mark in the dim color, left of the text cursor.
#[test]
fn the_search_line_starts_with_an_icon() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let cursor = Color::new(1.0, 0.0, 1.0, 1.0);
    let mut ui = ResolvedTheme::default().ui;
    ui.cursor = cursor;
    let dim = ui.input_dim;
    renderer.set_ui_theme(ui);
    let mut panel = one_row("", "", Some(""));
    panel.sections.clear();
    let frame = draw(&mut renderer, &panel);
    let (x0, y0, x1, y1) = bounds_of(&frame, dim).expect("an icon in the dim color");
    let (caret_x, ..) = bounds_of(&frame, cursor).unwrap();
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    assert!(
        (16..=28).contains(&w) && (16..=28).contains(&h),
        "the search icon is {w}x{h}, expected about 21x21 of a 28px square"
    );
    assert!(
        x1 < caret_x,
        "the icon ends at {x1}, the cursor is at {caret_x}"
    );
}

/// A panel of three rows: a palette with its first row selected
/// when it has a `query`, a sheet for reading when it has none.
fn three_rows(query: Option<&str>) -> OverlayPanel {
    OverlayPanel {
        query: query.map(str::to_string),
        sections: vec![OverlaySection {
            heading: None,
            rows: ["one", "two", "three"]
                .iter()
                .map(|label| OverlayRow {
                    label: (*label).into(),
                    hint: String::new(),
                })
                .collect(),
        }],
        selected: query.map(|_| 0),
        columns: 1,
        clear_backdrop: true,
        ..OverlayPanel::default()
    }
}

/// A sheet with no search line (rows for reading) gets no bar under
/// the pointer, and a hidden overlay is no longer there to be hit.
#[cfg(test)]
fn assert_a_sheet_is_not_marked_and_goes_away(renderer: &mut Renderer) {
    let ui = ResolvedTheme::default().ui;
    renderer.set_overlay(Some(&three_rows(None)));
    let (x, y) = renderer.overlay_row_center(2).unwrap();
    renderer.set_overlay_hover(Some(1));
    renderer.set_overlay_hover(Some(2));
    let frame = renderer.capture().unwrap();
    assert_pixel(&frame, x + 100.0, y, ui.popup_bg, "a reading row");

    // Hiding the overlay forgets where it was.
    renderer.set_overlay(None);
    assert_eq!(
        renderer.overlay_hit(x, y),
        flux_renderer::OverlayHit::Outside
    );
}

/// The row under the pointer in a palette gets a faint bar of its
/// own; the selected row keeps the strong one; a sheet with no search
/// line (rows for reading) gets none.
#[test]
fn the_row_under_the_pointer_is_marked_in_a_palette_only() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    let faint = Color::new(
        (ui.popup_bg.r + ui.popup_selected_bg.r) * 0.5,
        (ui.popup_bg.g + ui.popup_selected_bg.g) * 0.5,
        (ui.popup_bg.b + ui.popup_selected_bg.b) * 0.5,
        1.0,
    );
    renderer.set_ui_scale(2.0);
    renderer.set_overlay(Some(&three_rows(Some(""))));
    let (x, y) = renderer.overlay_row_center(2).unwrap();
    assert_eq!(
        renderer.overlay_hit(x, y),
        flux_renderer::OverlayHit::Row(2)
    );
    assert_eq!(
        renderer.overlay_hit(1.0, 1.0),
        flux_renderer::OverlayHit::Outside
    );

    assert!(renderer.set_overlay_hover(Some(2)));
    assert!(!renderer.set_overlay_hover(Some(2)), "nothing changed");
    let frame = renderer.capture().unwrap();
    let selected = ui.popup_selected_bg;
    assert_pixel(&frame, x + 100.0, y, faint, "the hovered row");
    let (_, selected_y) = renderer.overlay_row_center(0).unwrap();
    assert_pixel(&frame, x + 100.0, selected_y, selected, "the selected row");

    // Hovering the selected row adds nothing to it.
    renderer.set_overlay_hover(Some(0));
    let frame = renderer.capture().unwrap();
    assert_pixel(&frame, x + 100.0, selected_y, selected, "still selected");
    assert_pixel(&frame, x + 100.0, y, ui.popup_bg, "no longer hovered");

    assert_a_sheet_is_not_marked_and_goes_away(&mut renderer);
}

/// An icon sits in the middle of its square, not against its left
/// edge: the sidebar button's ink is centered in its clickable area.
#[test]
fn an_icon_is_centered_in_its_square() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    renderer.set_ui_scale(2.0);
    renderer.set_titlebar(68.0, 156.0);
    let frame = renderer.capture().unwrap();
    let (x0, y0, x1, y1) = bounds_of(&frame, theme.ui.tab_text).expect("the button is drawn");
    let (hit_x, hit_y, hit_w, hit_h) = renderer.titlebar_toggle_rect();
    let ink = (
        num::f32_from_u32(x0 + x1) / 2.0,
        num::f32_from_u32(y0 + y1) / 2.0,
    );
    let middle = (hit_x + hit_w / 2.0, hit_y + hit_h / 2.0);
    assert!(
        (ink.0 - middle.0).abs() <= 1.5 && (ink.1 - middle.1).abs() <= 1.5,
        "the icon's ink is centered at {ink:?}, its button at {middle:?}"
    );
}

fn settings_page() -> flux_renderer::PageView {
    use flux_renderer::{Control, PageRow, PageView};
    let row = |label: &str, detail: &str, control: Control| PageRow {
        label: label.into(),
        detail: detail.into(),
        control,
    };
    PageView {
        sections: [
            "Appearance",
            "Theme and colors",
            "Sidebar",
            "Session",
            "Keys",
        ]
        .map(String::from)
        .to_vec(),
        section: 0,
        heading: "Appearance".into(),
        rows: vec![
            row(
                "Theme",
                "Colors for the whole window",
                Control::Choice("Tokyo Night Storm".into()),
            ),
            row("Text size", "In points", Control::Stepper("14".into())),
            row(
                "Font",
                "Any monospace font installed on this Mac",
                Control::Text {
                    value: "JetBrains Mono".into(),
                    editing: true,
                },
            ),
            row(
                "Restore tabs",
                "Reopen tabs and splits on launch",
                Control::Toggle(true),
            ),
            row("Show sidebar", "", Control::Toggle(false)),
            row(
                "Accent",
                "Focused tab, prompt, headings",
                Control::Swatch {
                    color: Color::new(0.48, 0.64, 0.97, 1.0),
                    hex: "#7aa2f7".into(),
                    editing: false,
                },
            ),
            row(
                "Settings file",
                "Everything here is saved to it",
                Control::Button("Open".into()),
            ),
        ],
        focus: Some(1),
        footer: "~/.config/flux/config.toml".into(),
        first_row: 0,
    }
}

/// With `FLUX_SNAPSHOT_DIR` set, write a picture of a settings page
/// for a person to look at.
#[test]
fn snapshot_a_page_when_asked() {
    let Ok(dir) = std::env::var("FLUX_SNAPSHOT_DIR") else {
        return;
    };
    let mut renderer =
        Renderer::new_headless(1600, 1000, menlo(28.0), GlyphStyle::Regular).unwrap();
    let theme = ResolvedTheme::default();
    renderer.set_clear_color(theme.background);
    renderer.set_ui_theme(theme.ui);
    renderer.set_ui_scale(2.0);
    renderer.set_titlebar(68.0, 156.0);
    renderer.set_page(
        Some(&settings_page()),
        Rect::new(0.0, 68.0, 1600.0, 932.0),
        Some(flux_renderer::PageHit::Row(3, flux_renderer::RowPart::Body)),
    );
    let frame = renderer.capture().unwrap();
    std::fs::write(std::path::Path::new(&dir).join("page.png"), frame.to_png()).unwrap();
}

const PAGE_AREA: Rect = Rect {
    x: 100.0,
    y: 40.0,
    width: 700.0,
    height: 560.0,
};

/// A page covers its area and nothing else, and goes away cleanly.
#[test]
fn a_page_covers_its_area_only() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    // Something else as the window's color, to tell the two apart.
    let red = Color::new(0.5, 0.0, 0.0, 1.0);
    renderer.set_ui_scale(1.0);
    renderer.set_page(Some(&settings_page()), PAGE_AREA, None);
    renderer.set_clear_color(red);
    let frame = renderer.capture().unwrap();
    assert_pixel(&frame, 50.0, 300.0, red, "left of the page");
    assert_pixel(&frame, 400.0, 20.0, red, "above the page");
    assert_pixel(&frame, 110.0, 500.0, theme.ui.tab_bg, "the section list");
    assert_pixel(
        &frame,
        790.0,
        590.0,
        theme.background,
        "the page's far corner",
    );
    assert_eq!(
        renderer.page_hit(50.0, 300.0),
        flux_renderer::PageHit::Outside
    );
    assert_eq!(
        renderer.page_hit(790.0, 590.0),
        flux_renderer::PageHit::Page
    );

    renderer.set_page(None, PAGE_AREA, None);
    let frame = renderer.capture().unwrap();
    assert_pixel(&frame, 400.0, 300.0, red, "the page is gone");
    assert_eq!(
        renderer.page_hit(400.0, 300.0),
        flux_renderer::PageHit::Outside
    );
}

/// Every pressable thing on a page answers at its own middle: the
/// sections, each row, and each part of a control.
#[test]
fn page_parts_answer_where_they_are_drawn() {
    use flux_renderer::{PageHit, RowPart};
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_ui_scale(1.0);
    let page = settings_page();
    renderer.set_page(Some(&page), PAGE_AREA, None);
    let mut wanted = vec![PageHit::Section(0), PageHit::Section(4)];
    // Theme (choice), text size (stepper), font (text), restore (toggle).
    wanted.extend([
        PageHit::Row(0, RowPart::Control),
        PageHit::Row(1, RowPart::Less),
        PageHit::Row(1, RowPart::More),
        PageHit::Row(2, RowPart::Control),
        PageHit::Row(3, RowPart::Control),
        PageHit::Row(5, RowPart::Control),
        PageHit::Row(6, RowPart::Control),
    ]);
    for hit in wanted {
        let (x, y) = renderer
            .page_center_of(hit)
            .unwrap_or_else(|| panic!("{hit:?} is not on the page"));
        assert_eq!(renderer.page_hit(x, y), hit);
    }
    // A row's label side is the row, not its control.
    let (_, y) = renderer
        .page_center_of(PageHit::Row(3, RowPart::Control))
        .unwrap();
    let (label_x, _) = renderer.page_center_of(PageHit::Section(0)).unwrap();
    assert_eq!(
        renderer.page_hit(label_x + 260.0, y),
        PageHit::Row(3, RowPart::Body)
    );
}

/// A toggle shows its state: the accent color when on, and its knob
/// on the other side.
#[test]
fn a_toggle_shows_on_and_off() {
    use flux_renderer::{Control, PageHit, RowPart};
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    renderer.set_ui_scale(2.0);
    let white = Color::new(1.0, 1.0, 1.0, 1.0);
    let knob_side = |renderer: &mut Renderer, on: bool| {
        let mut page = settings_page();
        page.focus = None;
        page.rows.truncate(1);
        page.rows[0].control = Control::Toggle(on);
        renderer.set_page(Some(&page), Rect::new(0.0, 0.0, 800.0, 600.0), None);
        let frame = renderer.capture().unwrap();
        let (x, y) = renderer
            .page_center_of(PageHit::Row(0, RowPart::Control))
            .unwrap();
        let (knob_x0, _, knob_x1, _) = bounds_of(&frame, white).expect("the knob");
        // The middle of the track is clear of the knob either way.
        let accent = close(
            frame.pixel(num::u32_from_f32(x), num::u32_from_f32(y)),
            rgba(theme.ui.accent),
        );
        (
            num::f32_from_u32(u32::midpoint(knob_x0, knob_x1)) > x,
            accent,
        )
    };
    assert_eq!(
        knob_side(&mut renderer, true),
        (true, true),
        "on: knob right, accent"
    );
    assert_eq!(
        knob_side(&mut renderer, false),
        (false, false),
        "off: knob left, plain"
    );
}

/// A page with more rows than fit shows the ones from `first_row`,
/// and says how many are out of sight.
#[test]
fn a_long_page_scrolls_by_rows() {
    use flux_renderer::{PageHit, RowPart};
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_ui_scale(1.0);
    let area = Rect::new(0.0, 0.0, 800.0, 300.0);
    let fits = renderer.page_rows_that_fit(area);
    let mut page = settings_page();
    assert!(fits >= 2 && fits < page.rows.len(), "{fits} rows fit");
    renderer.set_page(Some(&page), area, None);
    let body = |row| PageHit::Row(row, RowPart::Body);
    assert!(renderer.page_center_of(body(0)).is_some());
    assert!(
        renderer.page_center_of(body(fits)).is_none(),
        "below the fold"
    );

    page.first_row = 2;
    renderer.set_page(Some(&page), area, None);
    assert!(renderer.page_center_of(body(0)).is_none(), "scrolled off");
    let (_, first_y) = renderer.page_center_of(body(2)).unwrap();
    let (_, next_y) = renderer.page_center_of(body(3)).unwrap();
    assert!(first_y < next_y && next_y < 300.0);
}

/// As a rail the panel shows each tab's icon and status dot and none
/// of its words; opened, the same entries show their words too, and
/// the panel casts a shadow on what it now lies over.
#[test]
fn the_sidebar_rail_shows_icons_and_opens_to_show_words() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    renderer.set_ui_scale(2.0);
    let rail = renderer.sidebar_rail_width();
    assert!((80.0..=110.0).contains(&rail), "a rail {rail}px wide at 2x");
    let entries = [
        tab("flux", flux_renderer::TabStatus::Running),
        tab("notes", flux_renderer::TabStatus::Idle),
    ];
    let look = |width: f32, labels: f32, floating: bool| flux_renderer::SidebarLook {
        width,
        top: 0.0,
        labels,
        floating,
    };

    // Closed: nothing is drawn right of the rail, and the dot is on.
    renderer.set_sidebar(&entries, 9, None, look(rail, 0.0, false));
    let frame = renderer.capture().unwrap();
    let theme = ResolvedTheme::default();
    assert_pixel(
        &frame,
        rail + 30.0,
        60.0,
        theme.background,
        "beside the rail",
    );
    let (ix0, _, ix1, _) = bounds_of(&frame, ui.tab_text).expect("the tabs' icons");
    assert!(
        ix1 < num::u32_from_f32(rail),
        "ink at {ix0}..{ix1}: only icons, inside the rail"
    );
    assert!(
        bounds_of(&frame, ui.sidebar_running).is_some(),
        "the status dot"
    );

    // Open over the panes: words reach well past the rail, and a
    // shadow falls just outside the panel's edge.
    renderer.set_sidebar(&entries, 9, None, look(460.0, 1.0, true));
    let frame = renderer.capture().unwrap();
    let (_, _, wx1, _) = bounds_of(&frame, ui.tab_text).expect("icons and titles");
    assert!(
        wx1 > num::u32_from_f32(rail) + 40,
        "titles are drawn out to {wx1}"
    );
    let light = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    assert!(
        light(frame.pixel(466, 300)) + 6 < light(rgba(theme.background)),
        "no shadow beside the open rail"
    );
    assert_pixel(&frame, 700.0, 300.0, theme.background, "far from the panel");

    // Half open: the words are there but faint, not at full strength.
    renderer.set_sidebar(&entries, 9, None, look(300.0, 0.5, true));
    let frame = renderer.capture().unwrap();
    let full_ink = (num::u32_from_f32(rail) + 10..290)
        .any(|x| (0..200).any(|y| close(frame.pixel(x, y), rgba(ui.tab_text))));
    assert!(!full_ink, "half-shown words are drawn at full strength");
}
