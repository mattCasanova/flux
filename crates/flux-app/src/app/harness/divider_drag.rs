//! Dragging the divider between two split panes: both sides resize
//! as it moves, it stops at each pane's floor, and the session keeps
//! it. How a drag ends is in `divider_ends`.

use flux_mux::SplitAxis;
use flux_types::PointerShape;
use flux_types::{Rect, num};

use crate::keys::Action;

use super::scratch::Scratch;
use super::shared::{fill_scrollback, split_app};
use super::test_app::TestApp;

impl TestApp {
    /// Gap `i` of the tab in front, as laid out.
    pub(super) fn gap(&self, i: usize) -> Rect {
        self.app.term.mux.focused_tab().unwrap().dividers()[i]
    }

    /// A spot in gap `i`: six pixels in from the pane before it, off
    /// the line drawn down its middle, and two fifths of the way
    /// along it.
    pub(super) fn on_gap(&self, i: usize) -> (f64, f64) {
        let gap = self.gap(i);
        let (x, y) = if gap.height > gap.width {
            (gap.x + 6.0, gap.y + gap.height * 0.4)
        } else {
            (gap.x + gap.width * 0.4, gap.y + 6.0)
        };
        (f64::from(x), f64::from(y))
    }

    /// True while a divider is held.
    pub(super) fn held(&self) -> bool {
        self.app.mouse.divider_drag().is_some()
    }

    /// Press on gap `i`, and see it taken. Where the press was.
    pub(super) fn take_gap(&mut self, i: usize) -> (f64, f64) {
        let (x, y) = self.on_gap(i);
        self.move_to(x, y);
        self.mouse_down();
        assert!(self.held(), "gap {i} at ({x}, {y}) was not taken");
        (x, y)
    }

    /// Pane `i` of the tab in front, in layout order: how long it is
    /// along `axis` in pixels, and in cells of its grid.
    pub(super) fn length(&self, i: usize, axis: SplitAxis) -> (f32, usize) {
        let tab = self.app.term.mux.focused_tab().unwrap();
        let pane = tab.root.panes()[i];
        match axis {
            SplitAxis::Horizontal => (pane.viewport.width, pane.terminal.cols()),
            SplitAxis::Vertical => (pane.viewport.height, pane.terminal.rows()),
        }
    }

    /// The size a cell is along `axis`, in pixels.
    fn cell(&self, axis: SplitAxis) -> f32 {
        let cell = self.app.view.renderer.as_ref().unwrap().cell_metrics();
        match axis {
            SplitAxis::Horizontal => cell.width,
            SplitAxis::Vertical => cell.height,
        }
    }
}

/// `at` moved `by` pixels along `axis`.
pub(super) fn along(at: (f64, f64), axis: SplitAxis, by: f64) -> (f64, f64) {
    match axis {
        SplitAxis::Horizontal => (at.0 + by, at.1),
        SplitAxis::Vertical => (at.0, at.1 + by),
    }
}

/// Each new size shell `shell` was told after the first `from`,
/// along `axis` and across it.
fn told(t: &TestApp, shell: usize, from: usize, axis: SplitAxis) -> Vec<(u16, u16)> {
    let sizes = t.shell(shell).resizes.lock().unwrap().clone();
    let pick = |(cols, rows): (u16, u16)| match axis {
        SplitAxis::Horizontal => (cols, rows),
        SplitAxis::Vertical => (rows, cols),
    };
    sizes.into_iter().skip(from).map(pick).collect()
}

/// Press gap 0 of `t`, see `pressed` hold, and move five cells along
/// `axis` in steps of three pixels, holding on. The first pane grew
/// by the pixels moved and the second shrank by them; each shell was
/// told each new size once (far fewer times than the pointer moved),
/// along the axis alone; no shell was sent a byte; and nothing was
/// selected in either pane.
fn drag_five_cells(t: &mut TestApp, axis: SplitAxis, pressed: fn(&TestApp)) {
    let (first, second) = (t.length(0, axis), t.length(1, axis));
    let told_before = [t.resize_count(0), t.resize_count(1)];
    let sent = (t.written(0), t.written(1));
    let press = t.take_gap(0);
    assert!(!t.app.mouse.dragging(), "a divider is not a pane's drag");
    pressed(t);
    let by = f64::from((t.cell(axis) * 5.0).round());
    let steps = num::usize_from_f64(by / 3.0);
    for step in 1..=steps {
        t.move_to_point(along(press, axis, num::f64_from_usize(step) * 3.0));
    }
    let moved = num::f32_from_usize(steps) * 3.0;
    let (grown, shrunk) = (t.length(0, axis), t.length(1, axis));
    assert!(
        (grown.0 - first.0 - moved).abs() < 0.5,
        "{first:?} to {grown:?}"
    );
    assert!(
        (second.0 - shrunk.0 - moved).abs() < 0.5,
        "{second:?} to {shrunk:?}"
    );
    let (gained, lost) = (grown.1 - first.1, second.1 - shrunk.1);
    assert!(
        (4..=6).contains(&gained) && (4..=6).contains(&lost),
        "{gained} {lost}"
    );
    for (shell, cells) in [(0, gained), (1, lost)] {
        let sizes = told(t, shell, told_before[shell], axis);
        assert_eq!(sizes.len(), cells, "shell {shell} was told {sizes:?}");
        assert!(
            sizes
                .windows(2)
                .all(|w| w[0].0 != w[1].0 && w[0].1 == w[1].1)
        );
        assert!(sizes.iter().all(|s| s.1 == sizes[0].1), "across: {sizes:?}");
    }
    assert_eq!((t.written(0), t.written(1)), sent);
    let tab = t.app.term.mux.focused_tab().unwrap();
    for pane in tab.root.panes() {
        let terminal = &pane.terminal;
        assert!(!terminal.has_selection() && !terminal.has_block_selection());
    }
}

/// Whether the second pane of the tab in front has the focus.
fn the_second_has_the_focus(t: &TestApp) -> bool {
    let second = t.app.term.mux.focused_tab().unwrap().root.ids()[1];
    t.app.term.mux.focused_pane().unwrap().id == second
}

impl TestApp {
    /// The pointer moves to `at`.
    pub(super) fn move_to_point(&mut self, at: (f64, f64)) {
        self.move_to(at.0, at.1);
    }
}

/// Side by side: the pointer is the two-way arrow on the gap and the
/// arrow off it; a press takes the divider, and leaves the focus and
/// a standing selection as they were; both panes resize as it moves,
/// before any release; the release lets go.
#[test]
fn dragging_a_divider_resizes_both_panes_as_it_moves() {
    let Some(mut t) = split_app() else { return };
    fill_scrollback(&mut t, 1);
    let pane = t.app.term.mux.focused_pane().unwrap().viewport;
    let (x, y) = (
        f64::from(pane.x) + 4.0,
        f64::from(pane.y + pane.height * 0.5),
    );
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(x + 100.0, y);
    t.mouse_up();
    let (x, y) = t.on_gap(0);
    t.move_to(x - 40.0, y);
    assert_eq!(t.app.mouse.pointer, PointerShape::Arrow);
    t.move_to(x, y);
    assert_eq!(t.app.mouse.pointer, PointerShape::SplitAcross);
    // The right pane has the focus and the selection. The first change
    // of width drops the selection, as a window resize does.
    assert!(the_second_has_the_focus(&t));
    drag_five_cells(&mut t, SplitAxis::Horizontal, |t| {
        let terminal = t.app.term.terminal().unwrap();
        assert!(terminal.has_selection(), "the press cleared the selection");
        assert!(the_second_has_the_focus(t), "the press moved the focus");
    });
    assert!(the_second_has_the_focus(&t), "the drag moved the focus");
    t.mouse_up();
    assert!(!t.held());
    assert_eq!(
        t.app.mouse.pointer,
        PointerShape::SplitAcross,
        "still on it"
    );
}

/// Stacked: the pointer is the up-and-down arrow, and rows change,
/// never columns.
#[test]
fn a_stacked_split_drags_up_and_down() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SplitDown);
    let (x, y) = t.on_gap(0);
    t.move_to(x, y);
    assert_eq!(t.app.mouse.pointer, PointerShape::SplitDown);
    drag_five_cells(&mut t, SplitAxis::Vertical, |_| {});
    t.mouse_up();
    assert!(!t.held());
}

/// A press and a release with no move between, or a move to the same
/// spot, moves nothing, tells no shell anything, sends no byte and
/// asks for no save.
#[test]
fn a_press_and_release_with_no_move_changes_nothing() {
    let scratch = Scratch::new("divider-still");
    let Some(mut t) = TestApp::launch(&scratch) else {
        return;
    };
    t.act(Action::SplitRight);
    t.settle();
    let gap = t.gap(0);
    let told = (t.resize_count(0), t.resize_count(1));
    let sent = (t.written(0), t.written(1));
    let press = t.take_gap(0);
    t.move_to_point(press);
    t.mouse_up();
    assert_eq!(t.gap(0), gap);
    assert_eq!((t.resize_count(0), t.resize_count(1)), told);
    assert_eq!((t.written(0), t.written(1)), sent);
    assert!(
        t.app.term.session_save_due.is_none(),
        "a save was asked for"
    );
}

/// Dragged to each end, the smaller pane keeps 20 columns side by
/// side, and two rows of output under a one-line prompt stacked.
/// Back inside, the divider follows the pointer again from the press.
#[test]
fn a_drag_stops_at_twenty_columns_and_two_rows_of_output() {
    for (axis, split, least) in [
        (SplitAxis::Horizontal, Action::SplitRight, 20),
        (SplitAxis::Vertical, Action::SplitDown, 2),
    ] {
        let Some(mut t) = TestApp::new() else { return };
        t.act(split);
        let start = t.gap(0);
        let press = t.take_gap(0);
        t.move_to_point(along(press, axis, -5_000.0));
        assert_eq!(t.length(0, axis).1, least, "{axis:?}, the first pane");
        t.move_to_point(along(press, axis, 5_000.0));
        assert_eq!(t.length(1, axis).1, least, "{axis:?}, the second pane");
        t.move_to_point(along(press, axis, 40.0));
        let gap = t.gap(0);
        let moved = match axis {
            SplitAxis::Horizontal => gap.x - start.x,
            SplitAxis::Vertical => gap.y - start.y,
        };
        assert!((moved - 40.0).abs() < 0.5, "{axis:?}: moved {moved}");
        t.mouse_up();
    }
}

/// Three panes, `H[A | V[B / C]]`. Dragging the stacked gap leaves
/// the upright one where it is, and dragging the upright one leaves
/// the stacked one at its height. A press where the stacked gap ends
/// against the upright one takes the upright one. Every pane whose
/// size changed is told, C too, though the upright gap is named by A
/// and B.
#[test]
fn a_nested_divider_moves_its_own_split_only() {
    let Some(mut t) = split_app() else { return };
    t.act(Action::SplitDown);
    let (upright, stacked) = (t.gap(0), t.gap(1));
    let press = t.take_gap(1);
    t.move_to_point(along(press, SplitAxis::Vertical, 60.0));
    t.mouse_up();
    assert_eq!(t.gap(0), upright);
    let stacked = Rect {
        y: stacked.y + 60.0,
        ..stacked
    };
    assert!((t.gap(1).y - stacked.y).abs() < 0.5);

    let (_, cols) = t.length(2, SplitAxis::Horizontal);
    let corner = (
        f64::from(upright.x + upright.width - 1.0),
        f64::from(stacked.y + 2.0),
    );
    t.move_to_point(corner);
    t.mouse_down();
    t.move_to_point(along(corner, SplitAxis::Horizontal, -60.0));
    t.mouse_up();
    let (upright_now, stacked_now) = (t.gap(0), t.gap(1));
    assert!((upright_now.x - (upright.x - 60.0)).abs() < 0.5);
    assert!((stacked_now.y - stacked.y).abs() < 0.5, "its height kept");
    // C is told the width it now has: more columns, all its rect holds.
    let (width, now) = t.length(2, SplitAxis::Horizontal);
    assert!(now > cols, "{cols} to {now}");
    let fits = num::usize_from_f32(width / t.cell(SplitAxis::Horizontal));
    assert_eq!(now, fits);
    let told = t.shell(2).resizes.lock().unwrap().last().copied();
    assert_eq!(told.map(|size| size.0), Some(num::u16_from_usize(now)));
}

/// Three panes side by side in this window.
fn three_across() -> Option<TestApp> {
    let mut t = split_app()?;
    t.act(Action::SplitRight);
    Some(t)
}

/// Three panes side by side in this window (31, 15 and 15 columns at
/// the harness's font): the two on the right are under their floors
/// of 20 and a half cells, which their room cannot hold. The divider
/// between those two moves both ways, until the pane it shrinks
/// leaves the other its floor. The outer one moves left until the
/// first pane has its floor (the window holds all three floors),
/// which gives the pair room for theirs; right, it does not move, the
/// pair being under its floors already.
#[test]
fn dividers_between_panes_under_their_floors_move_at_least_one_way() {
    const ACROSS: SplitAxis = SplitAxis::Horizontal;
    let Some(mut t) = three_across() else { return };
    let cols = [1, 2].map(|i| t.length(i, ACROSS).1);
    assert!(cols.iter().all(|&c| c < 20), "{cols:?}");
    let floor = 20.5 * t.cell(ACROSS);
    let widths = |t: &TestApp| [0, 1, 2].map(|i| t.length(i, ACROSS).0);
    let press = t.take_gap(1);
    for (by, floored) in [(-2_000.0, 2), (2_000.0, 1)] {
        t.move_to_point(along(press, ACROSS, by));
        let now = widths(&t);
        assert!(
            (now[floored] - floor).abs() < 1.0,
            "{by}: {now:?}, the floor {floor}"
        );
    }
    t.mouse_up();

    let Some(mut t) = three_across() else { return };
    let was = widths(&t);
    let press = t.take_gap(0);
    t.move_to_point(along(press, ACROSS, 2_000.0));
    assert!(
        (widths(&t)[0] - was[0]).abs() < 0.5,
        "moved right: {:?}",
        widths(&t)
    );
    t.move_to_point(along(press, ACROSS, -2_000.0));
    let now = widths(&t);
    assert!((now[0] - floor).abs() < 1.0, "{now:?}, the floor {floor}");
    assert!(
        now[1] >= floor && now[2] >= floor,
        "{now:?}, the floor {floor}"
    );
    t.mouse_up();
}

/// What a drag leaves in the session: a save that comes due while the
/// divider is still held has the ratio of that moment, the one after
/// the release has the last, and the next launch puts the gap back.
#[test]
fn the_ratio_is_in_the_session_and_comes_back() {
    let scratch = Scratch::new("divider-session");
    let Some(mut t) = TestApp::launch(&scratch) else {
        return;
    };
    t.act(Action::SplitRight);
    t.settle();
    let saved_ratio = |scratch: &Scratch| -> f32 {
        let layout = flux_mux::Layout::from_toml(&scratch.saved()).unwrap();
        match &layout.tabs[0].root {
            flux_mux::NodeLayout::Split { ratio, .. } => *ratio,
            flux_mux::NodeLayout::Pane { .. } => panic!("the split was saved"),
        }
    };
    let live_ratio = |t: &TestApp| match &t.app.term.mux.focused_tab().unwrap().root {
        flux_mux::PaneNode::Split { ratio, .. } => *ratio,
        other => panic!("not a split: {other:?}"),
    };
    let press = t.take_gap(0);
    t.move_to_point(along(press, SplitAxis::Horizontal, -150.0));
    t.settle();
    assert!(t.held(), "the save let go of the divider");
    let held_at = live_ratio(&t);
    assert!(held_at < 0.45, "{held_at}");
    assert_eq!(saved_ratio(&scratch).to_bits(), held_at.to_bits());
    t.move_to_point(along(press, SplitAxis::Horizontal, -90.0));
    t.mouse_up();
    t.settle();
    let let_go_at = live_ratio(&t);
    assert_eq!(saved_ratio(&scratch).to_bits(), let_go_at.to_bits());
    let gap = t.gap(0);
    t.quit();
    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!(again.gap(0), gap);
}

/// The room changes under a held divider, the pointer still: the
/// sidebar is hidden by key. Nothing moves with the pointer until it
/// moves; then the gap is under it, where it was taken hold of.
#[test]
fn a_held_divider_goes_under_the_pointer_after_the_room_changes() {
    let Some(mut t) = split_app() else { return };
    let press = t.take_gap(0);
    let taken_at = press.0 - f64::from(t.gap(0).x);
    t.act(Action::ToggleSidebar);
    assert!(t.held());
    let shifted = f64::from(t.gap(0).x) + taken_at;
    assert!(
        (shifted - press.0).abs() > 50.0,
        "the gap moved with the room"
    );
    t.move_to_point(press);
    assert!((f64::from(t.gap(0).x) + taken_at - press.0).abs() < 0.5);
    t.mouse_up();
}
