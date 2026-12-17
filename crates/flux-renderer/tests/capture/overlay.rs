//! The overlay panel's box: the dimmed window, round corners, the
//! shadow, and the rows marked under the pointer.

use super::pixels::{HEIGHT, WIDTH, assert_pixel, bounds_of, close, has_color, renderer, rgba};
use flux_renderer::{OverlayHit, OverlayPanel, OverlayRow, OverlaySection, Renderer};
use flux_types::{Color, ResolvedTheme, num};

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
    assert_eq!(renderer.overlay_hit(x, y), OverlayHit::Outside);
}

/// The faint bar of a row under the pointer: halfway between the
/// panel and the selected row.
fn faint_mark(ui: &flux_types::UiColors) -> Color {
    Color::new(
        (ui.popup_bg.r + ui.popup_selected_bg.r) * 0.5,
        (ui.popup_bg.g + ui.popup_selected_bg.g) * 0.5,
        (ui.popup_bg.b + ui.popup_selected_bg.b) * 0.5,
        1.0,
    )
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
    let faint = faint_mark(&ui);
    renderer.set_ui_scale(2.0);
    renderer.set_overlay(Some(&three_rows(Some(""))));
    let (x, y) = renderer.overlay_row_center(2).unwrap();
    assert_eq!(renderer.overlay_hit(x, y), OverlayHit::Row(2));
    assert_eq!(renderer.overlay_hit(1.0, 1.0), OverlayHit::Outside);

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

/// A menu of two rows, the first selected, let down from `at`: the
/// plain panel's row and one more under it. (Its title is not drawn:
/// a menu has none.)
fn menu_at(at: (u32, u32)) -> OverlayPanel {
    let mut panel = plain_panel();
    for section in &mut panel.sections {
        section.rows.push(OverlayRow {
            label: "Night Owl".into(),
            hint: "built in".into(),
        });
    }
    OverlayPanel {
        selected: Some(0),
        menu_at: Some(at),
        ..panel
    }
}

/// A menu hangs from its point: the panel starts just inside it, not
/// left of it or above it, and its rows lie under it, in order.
#[test]
fn a_menu_hangs_from_its_point() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_overlay(Some(&menu_at((120, 90))));
    assert_eq!(renderer.overlay_hit(120.5, 90.5), OverlayHit::Panel);
    assert_eq!(renderer.overlay_hit(119.5, 90.5), OverlayHit::Outside);
    assert_eq!(renderer.overlay_hit(120.5, 89.5), OverlayHit::Outside);
    let (x, first) = renderer.overlay_row_center(0).unwrap();
    let (_, second) = renderer.overlay_row_center(1).unwrap();
    assert!(x > 120.0 && first > 90.0 && second > first);
    // Far from the window's middle, where a sheet would be.
    assert!(x < 400.0 && second < 300.0, "{x},{second}");
}

/// A menu let down from near the window's right and bottom edges is
/// moved left and up just enough to stay inside: every row's middle
/// is in the window, and the panel reaches its last pixels.
#[test]
fn a_menu_near_the_corner_stays_in_the_window() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let (w, h) = (num::f32_from_u32(WIDTH), num::f32_from_u32(HEIGHT));
    renderer.set_overlay(Some(&menu_at((WIDTH - 2, HEIGHT - 2))));
    for row in 0..2 {
        let (x, y) = renderer.overlay_row_center(row).unwrap();
        assert!(x > 0.0 && x < w && y > 0.0 && y < h, "row {row} at {x},{y}");
    }
    assert_eq!(renderer.overlay_hit(w - 0.5, h - 0.5), OverlayHit::Panel);
    let (x, y) = renderer.overlay_row_center(1).unwrap();
    assert!(x > w * 0.5 && y > h * 0.5, "not put in the middle: {x},{y}");
}

/// In a window too short for it, a menu is held below the content's
/// top (the title bar's foot), however little of it then shows: cut
/// at the window's bottom, not pushed up over the title bar.
#[test]
fn in_a_short_window_a_menu_stays_below_the_contents_top() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_content_top(60.0);
    renderer.resize(WIDTH, 70);
    renderer.set_overlay(Some(&menu_at((120, 64))));
    assert_eq!(renderer.overlay_hit(121.0, 59.5), OverlayHit::Outside);
    assert_ne!(renderer.overlay_hit(121.0, 60.5), OverlayHit::Outside);
}

/// A menu's row under the pointer gets the faint bar, as a palette's
/// does; the selected row keeps the strong one.
#[test]
fn the_row_under_the_pointer_is_marked_in_a_menu() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    renderer.set_overlay(Some(&menu_at((120, 90))));
    assert!(renderer.set_overlay_hover(Some(1)), "a redraw is owed");
    let frame = renderer.capture().unwrap();
    let w = num::f32_from_u32(WIDTH);
    let (_, hovered) = renderer.overlay_row_center(1).unwrap();
    let (_, selected) = renderer.overlay_row_center(0).unwrap();
    let line = |y: f32, color| has_color(&frame, [0.0, y - 1.0], [w, 2.0], color);
    assert!(line(hovered, faint_mark(&ui)), "the hovered row");
    assert!(line(selected, ui.popup_selected_bg), "the selected row");
}
