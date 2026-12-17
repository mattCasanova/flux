//! The scroll bar of a pane scrolled into history: down the right edge
//! of the pane's share of the window, past its padding, not against
//! its text.

use super::cells::{paper_grid, view};
use super::pixels::{WIDTH, bounds_of, renderer};
use flux_renderer::PaneView;
use flux_types::{Color, ResolvedTheme, num};

const THUMB: Color = Color::new(1.0, 0.0, 1.0, 1.0);
const TRACK: Color = Color::new(0.0, 1.0, 1.0, 1.0);

/// Where the thumb of a pane scrolled up is drawn, with the pane's
/// share of the window ending at `edge`: its first and last column.
#[cfg(test)]
fn thumb_columns(edge: f32) -> Option<(f32, f32)> {
    let mut renderer = renderer()?;
    let mut ui = ResolvedTheme::default().ui;
    ui.scrollbar_thumb = THUMB;
    ui.scrollbar_track = TRACK;
    renderer.set_ui_theme(ui);
    let mut grid = paper_grid();
    grid.history_size = 20;
    grid.display_offset = 4;
    renderer.set_pane_grid(
        1,
        &grid,
        PaneView {
            edge,
            ..view(false)
        },
    );
    let frame = renderer.capture().unwrap();
    let (x0, _, x1, _) = bounds_of(&frame, THUMB).expect("a thumb");
    Some((num::f32_from_u32(x0), num::f32_from_u32(x1)))
}

#[test]
fn the_scroll_bar_runs_down_the_window_edge_past_the_padding() {
    let window = num::f32_from_u32(WIDTH);
    let Some((first, last)) = thumb_columns(window) else {
        return;
    };
    assert!(last < window - 1.0, "off the edge: to {last}");
    assert!(first > window - 12.0, "by the edge: from {first}");
}

#[test]
fn with_no_room_past_its_text_the_bar_is_against_its_last_column() {
    let Some(renderer) = renderer() else {
        return;
    };
    let text_end = 10.0 * renderer.cell_metrics().width;
    let Some((first, _)) = thumb_columns(text_end - 50.0) else {
        return;
    };
    assert!(
        (first - text_end.round()).abs() <= 1.0,
        "at {first}, text ends at {text_end}"
    );
}
