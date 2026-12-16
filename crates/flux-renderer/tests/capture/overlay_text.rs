//! The overlay panel's text: its font, its hints, the search line,
//! and what is cut when there is no room.

use super::pixels::{HEIGHT, bounds_of, close, menlo, renderer, rgba};
use flux_renderer::{Frame, OverlayPanel, OverlayRow, OverlaySection, Renderer};
use flux_types::{Color, ResolvedTheme};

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
