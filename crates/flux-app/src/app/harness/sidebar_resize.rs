//! Dragging the sidebar's edge to resize it.

use winit::event::WindowEvent;
use winit::keyboard::NamedKey;
use winit::window::CursorIcon;

use crate::keys::Action;

use super::scratch::Scratch;
use super::test_app::TestApp;

/// The sidebar's right edge can be dragged: the pointer says so, the
/// panes make room as it moves, and the width is in the config when
/// it is let go. The rail has no such edge.
#[test]
fn dragging_the_sidebar_edge_resizes_it_and_saves_the_width() {
    let scratch = Scratch::new("sidebar-drag");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = BeforeTheDrag::of(&t);

    the_pointer_near_the_edge_is_the_two_way_arrow(&mut t, before.edge);
    a_press_and_release_with_no_move_writes_nothing(&mut t, &scratch);
    a_drag_resizes_as_it_moves_and_saves_when_let_go(&mut t, &scratch, &before);
    a_drag_stops_at_the_narrowest_and_the_widest(&mut t, &scratch);
    an_overlay_opening_ends_the_drag(&mut t, &scratch);
    hiding_the_sidebar_ends_the_drag(&mut t);
    a_rail_has_no_edge_to_drag(&mut t);
}

/// How things stood before the sidebar's edge was touched.
struct BeforeTheDrag {
    /// Where the edge was, in pixels from the left.
    edge: f64,
    /// How many columns the pane had.
    cols: usize,
    /// What the shell had been sent.
    sent: String,
}

impl BeforeTheDrag {
    #[expect(
        clippy::float_cmp,
        reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
    )]
    fn of(t: &TestApp) -> Self {
        let edge = f64::from(t.app.sidebar_width_px());
        assert_eq!(edge, 230.0 * f64::from(t.app.view.screen.scale));
        Self {
            edge,
            cols: t.app.term.mux.focused_pane().unwrap().terminal.cols(),
            sent: t.written(0),
        }
    }
}

/// Near the edge the pointer is the two-way arrow; away, not.
fn the_pointer_near_the_edge_is_the_two_way_arrow(t: &mut TestApp, edge: f64) {
    t.move_to(edge + 60.0, 400.0);
    assert_eq!(t.app.mouse.pointer, CursorIcon::Default);
    t.move_to(edge + 2.0, 400.0);
    assert_eq!(t.app.mouse.pointer, CursorIcon::ColResize);
}

/// A press and release with no move between changes nothing and
/// writes nothing.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_press_and_release_with_no_move_writes_nothing(t: &mut TestApp, scratch: &Scratch) {
    let config_file = scratch.dir().join("config.toml");
    let changed = |file: &std::path::Path| std::fs::metadata(file).unwrap().modified().unwrap();
    let written = changed(&config_file);
    t.mouse_down();
    assert!(!t.app.mouse.dragging(), "the pane took the press too");
    t.mouse_up();
    assert_eq!(t.app.prefs.config.sidebar.width, 230.0);
    assert_eq!(changed(&config_file), written);
}

/// Press, drag 50 points right, let go: the panes make room as the
/// edge moves, the width is written only on release, and the drag
/// was the sidebar's alone.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_drag_resizes_as_it_moves_and_saves_when_let_go(
    t: &mut TestApp,
    scratch: &Scratch,
    before: &BeforeTheDrag,
) {
    let scale = f64::from(t.app.view.screen.scale);
    t.mouse_down();
    t.move_to(before.edge + 50.0 * scale, 400.0);
    assert_eq!(t.app.prefs.config.sidebar.width, 280.0);
    assert!(
        t.app.term.mux.focused_pane().unwrap().terminal.cols() < before.cols,
        "the pane made room as it moved"
    );
    assert!(
        !TestApp::config_text(scratch).contains("width = 280"),
        "written only when let go"
    );
    t.mouse_up();
    assert!(
        TestApp::config_text(scratch).contains("width = 280"),
        "{}",
        TestApp::config_text(scratch)
    );
    assert_eq!(f64::from(t.app.sidebar_width_px()), 280.0 * scale);
    // The drag was the sidebar's: no text was selected, no block
    // picked out, and the shell heard nothing but its new size.
    assert!(!t.app.term.terminal().unwrap().has_selection());
    assert!(!t.app.term.terminal().unwrap().has_block_selection());
    assert_eq!(t.written(0), before.sent);
    // Let go away from the edge, the pointer is the arrow again.
    t.move_to(before.edge + 400.0, 400.0);
    assert_eq!(t.app.mouse.pointer, CursorIcon::Default);
}

/// It stops at the narrowest and the widest the settings allow.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_drag_stops_at_the_narrowest_and_the_widest(t: &mut TestApp, scratch: &Scratch) {
    let edge = f64::from(t.app.sidebar_width_px());
    t.move_to(edge, 400.0);
    t.mouse_down();
    t.move_to(5.0, 400.0);
    assert_eq!(t.app.prefs.config.sidebar.width, 120.0);
    t.move_to(5_000.0, 400.0);
    assert_eq!(t.app.prefs.config.sidebar.width, 480.0);
    t.mouse_up();
    assert!(TestApp::config_text(scratch).contains("width = 480"));
}

/// Something opening over the window mid-drag ends the drag: the
/// width so far is kept and written, and later moves with no button
/// held do not resize anything.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn an_overlay_opening_ends_the_drag(t: &mut TestApp, scratch: &Scratch) {
    let scale = f64::from(t.app.view.screen.scale);
    let edge = f64::from(t.app.sidebar_width_px());
    t.move_to(edge, 400.0);
    t.mouse_down();
    t.move_to(edge - 100.0 * scale, 400.0);
    assert_eq!(t.app.prefs.config.sidebar.width, 380.0);
    t.act(Action::CommandPalette);
    t.mouse_up();
    assert_eq!(t.app.mouse.sidebar_drag(), None);
    assert!(TestApp::config_text(scratch).contains("width = 380"));
    t.key(NamedKey::Escape);
    t.move_to(900.0, 400.0);
    assert_eq!(t.app.prefs.config.sidebar.width, 380.0);
    assert_eq!(t.app.mouse.pointer, CursorIcon::Default);
}

/// Hiding the sidebar mid-drag ends it too.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn hiding_the_sidebar_ends_the_drag(t: &mut TestApp) {
    let edge = f64::from(t.app.sidebar_width_px());
    t.move_to(edge, 400.0);
    t.mouse_down();
    t.act(Action::ToggleSidebar);
    assert_eq!(t.app.mouse.sidebar_drag(), None);
    t.move_to(edge + 200.0, 400.0);
    t.mouse_up();
    assert_eq!(t.app.prefs.config.sidebar.width, 380.0);
    t.act(Action::ToggleSidebar);
}

/// A rail is as wide as its icons: nothing to drag.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_rail_has_no_edge_to_drag(t: &mut TestApp) {
    t.act(Action::SidebarRail);
    t.settle_rail();
    let rail = f64::from(t.app.sidebar_width_px());
    t.move_to(rail, 400.0);
    assert_eq!(t.app.mouse.pointer, CursorIcon::Default);
    t.mouse_down();
    t.move_to(rail + 100.0, 400.0);
    t.mouse_up();
    assert_eq!(t.app.prefs.config.sidebar.width, 380.0);
}

/// The edge's release never comes (it went to another window, say),
/// and the next press lands in the pane: the edge is let go then,
/// and the width it was dragged to is in the config all the same.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_press_elsewhere_lets_go_of_a_held_edge_and_saves_the_width() {
    let scratch = Scratch::new("sidebar-drag-lost-release");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    held_at_the_widest(&mut t, &scratch);
    assert_eq!(t.app.prefs.config.sidebar.width, 480.0);
    // No release. The next press is far from the edge.
    t.mouse_down();
    assert_eq!(t.app.mouse.sidebar_drag(), None);
    assert!(
        TestApp::config_text(&scratch).contains("width = 480"),
        "{}",
        TestApp::config_text(&scratch)
    );
    t.mouse_up();
    t.move_to(3_000.0, 300.0);
    assert_eq!(t.app.prefs.config.sidebar.width, 480.0);
    assert!(!t.app.mouse.dragging());
}

/// Take hold of the sidebar's edge and drag it past the widest, with
/// no release: the width is not yet written.
fn held_at_the_widest(t: &mut TestApp, scratch: &Scratch) {
    let edge = f64::from(t.app.sidebar_width_px());
    t.move_to(edge, 400.0);
    t.mouse_down();
    t.move_to(5_000.0, 400.0);
    assert!(t.app.mouse.sidebar_drag().is_some());
    assert!(
        !TestApp::config_text(scratch).contains("width = 480"),
        "written only when let go"
    );
}

/// The window loses the keyboard with the edge held, and the release
/// may go with it: the edge is let go then, and the width it was
/// dragged to (the widest) is in the config. A later move resizes
/// nothing.
#[test]
fn losing_the_window_lets_go_of_a_held_edge() {
    let scratch = Scratch::new("sidebar-drag-focus-lost");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    held_at_the_widest(&mut t, &scratch);
    t.app.on_window_event(WindowEvent::Focused(false));
    assert_eq!(t.app.mouse.sidebar_drag(), None);
    assert!(TestApp::config_text(&scratch).contains("width = 480"));
    let cols = t.app.term.mux.focused_pane().unwrap().terminal.cols();
    t.move_to(600.0, 400.0);
    assert_eq!(t.app.term.mux.focused_pane().unwrap().terminal.cols(), cols);
}

/// The edge held and dragged in over the rows, a key changes what is
/// under the still pointer (here the next tab): no row lights.
#[test]
fn a_key_under_a_held_edge_lights_no_row() {
    let scratch = Scratch::new("sidebar-drag-key");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::NewTab);
    t.act(Action::PrevTab);
    let edge = f64::from(t.app.sidebar_width_px());
    let (_, row_y) = t.sidebar_entry(0);
    t.move_to(edge, row_y);
    t.mouse_down();
    t.move_to(60.0, row_y);
    assert!(t.app.mouse.sidebar_drag().is_some() && t.app.on_sidebar(60.0, row_y));
    t.act(Action::NextTab);
    assert!(t.app.sidebar.offers_nothing());
    t.mouse_up();
}
