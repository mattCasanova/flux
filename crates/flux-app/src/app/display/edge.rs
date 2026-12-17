//! Where a pane's share of the window ends on the right: past its
//! padding, at the window's edge or at the divider of a split. Its
//! scroll bar runs down it.

use flux_types::Rect;

/// The right edge of the share of the window of a pane at `viewport`:
/// the window's edge (at `window`) when it is at the right of the
/// panes' `room`, else the middle of the divider on its right, among
/// `gutters`, where the line is drawn.
pub(super) fn pane_edge(viewport: Rect, room: Rect, gutters: &[Rect], window: f32) -> f32 {
    let right = viewport.x + viewport.width;
    if right >= room.x + room.width - 0.5 {
        return window;
    }
    let beside = gutters.iter().find(|gutter| {
        (gutter.x - right).abs() <= 0.5
            && gutter.y < viewport.y + viewport.height
            && viewport.y < gutter.y + gutter.height
    });
    if let Some(gutter) = beside {
        return gutter.x + gutter.width / 2.0;
    }
    log::error!("no divider on the right of the pane at {viewport:?} among {gutters:?}");
    right
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two panes side by side in a room from 10 to 590, a gutter of
    /// 8 between them, in a window 600 wide.
    const ROOM: Rect = Rect::new(10.0, 20.0, 580.0, 400.0);
    const LEFT: Rect = Rect::new(10.0, 20.0, 286.0, 400.0);
    const GUTTER: Rect = Rect::new(296.0, 20.0, 8.0, 400.0);
    const RIGHT: Rect = Rect::new(304.0, 20.0, 286.0, 400.0);

    /// `edge` is at `want`, give or take a rounding.
    fn assert_at(edge: f32, want: f32, what: &str) {
        assert!((edge - want).abs() < 0.01, "{what}: at {edge}, not {want}");
    }

    #[test]
    fn a_pane_ends_at_the_window_edge_or_the_divider_beside_it() {
        assert_at(pane_edge(ROOM, ROOM, &[], 600.0), 600.0, "alone");
        assert_at(
            pane_edge(RIGHT, ROOM, &[GUTTER], 600.0),
            600.0,
            "on the right",
        );
        assert_at(
            pane_edge(LEFT, ROOM, &[GUTTER], 600.0),
            300.0,
            "the divider's middle",
        );
    }

    #[test]
    fn a_divider_beside_another_pane_is_not_its_edge() {
        // The left pane split in two, top and bottom: the gutter
        // between them runs across, not down its right side.
        let across = Rect::new(10.0, 216.0, 286.0, 8.0);
        let top = Rect::new(10.0, 20.0, 286.0, 196.0);
        let edge = pane_edge(top, ROOM, &[across, GUTTER], 600.0);
        assert_at(edge, 300.0, "the divider down its right");
        // A divider down the right of panes lower in the room.
        let lower = Rect::new(296.0, 300.0, 8.0, 120.0);
        let (edge, log) = flux_testlog::logged(|| pane_edge(top, ROOM, &[lower], 600.0));
        assert_at(edge, 296.0, "no divider beside it: its own right");
        let errors = flux_testlog::at(&log, log::Level::Error);
        assert!(
            errors.iter().any(|line| line.contains("no divider")),
            "{log:?}"
        );
    }
}
