//! What is drawn after a divider moves: each pane where it now is,
//! not where it was.

use flux_mux::SplitAxis;
use flux_types::{Rect, num};

use super::divider_drag::along;
use super::shared::{fill_scrollback, split_app};
use super::test_app::TestApp;

/// Whether any pixel of the frame from `x` to `end` on a row of
/// `rows` differs from the one at `ground` on that row.
fn ink(frame: &flux_renderer::Frame, x: f32, end: f32, rows: Rect, ground: f32) -> bool {
    let (top, bottom) = (
        num::u32_from_f32(rows.y),
        num::u32_from_f32(rows.y + rows.height),
    );
    (top..bottom).step_by(2).any(|y| {
        let paper = frame.pixel(num::u32_from_f32(ground), y);
        (num::u32_from_f32(x)..num::u32_from_f32(end)).any(|x| frame.pixel(x, y) != paper)
    })
}

impl TestApp {
    /// The viewport of pane `i` of the tab in front.
    fn viewport(&self, i: usize) -> Rect {
        self.app.term.mux.focused_tab().unwrap().root.panes()[i].viewport
    }
}

/// The right pane full of text, its divider dragged right: the frame
/// drawn next has the text at the pane's new left edge, and none
/// where that edge was, now blank in the left pane.
#[test]
fn a_moved_divider_draws_each_pane_where_it_now_is() {
    let Some(mut t) = split_app() else { return };
    fill_scrollback(&mut t, 1);
    let was = t.viewport(1);
    let press = t.take_gap(0);
    t.move_to_point(along(press, SplitAxis::Horizontal, 160.0));
    let now = t.viewport(1);
    assert!((now.x - was.x - 160.0).abs() < 0.5, "{was:?} to {now:?}");
    let left = t.viewport(0);
    let ground = left.x + left.width * 0.5;
    let rows = Rect {
        y: now.y + now.height * 0.2,
        height: now.height * 0.6,
        ..now
    };
    let frame = t.app.view.renderer.as_mut().unwrap().capture().unwrap();
    assert!(
        ink(&frame, now.x, now.x + 60.0, rows, ground),
        "no text at the new edge"
    );
    let gap = t.gap(0);
    assert!(gap.x - was.x > 100.0, "{gap:?}");
    assert!(
        !ink(&frame, was.x + 2.0, gap.x - 2.0, rows, ground),
        "text where the pane was"
    );
    t.mouse_up();
}
