//! The sidebar as a rail: it opens under the pointer and keeps the
//! mouse while open.

use crate::keys::Action;

use super::scratch::{SHIPPED_CONFIG, Scratch};
use super::shared::fill_scrollback;
use super::test_app::{RUNNING, TestApp};

/// The rail key makes the sidebar a rail of icons: the panes take
/// the room it gives up, and the same key brings the full panel back.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn the_sidebar_becomes_a_rail_and_the_panes_take_the_room() {
    let Some(mut t) = TestApp::new() else { return };
    let cols = t.app.term.mux.focused_pane().unwrap().terminal.cols();
    let full = t.app.sidebar_width_px();
    t.act(Action::SidebarRail);
    assert!(t.app.sidebar.as_rail && t.app.sidebar.visible);
    let rail = t.app.sidebar_width_px();
    assert!(
        rail > 0.0 && rail < full / 2.0,
        "a rail {rail}px wide, full is {full}"
    );
    assert!(
        t.app.term.mux.focused_pane().unwrap().terminal.cols() > cols,
        "the pane is wider"
    );
    t.act(Action::SidebarRail);
    assert!(!t.app.sidebar.as_rail);
    assert_eq!(t.app.sidebar_width_px(), full);
    assert_eq!(t.app.term.mux.focused_pane().unwrap().terminal.cols(), cols);

    // From hidden, the rail key shows it, as a rail.
    t.act(Action::ToggleSidebar);
    assert!(!t.app.sidebar.visible);
    t.act(Action::SidebarRail);
    assert!(t.app.sidebar.visible && t.app.sidebar.as_rail);
}

/// With the pointer on the rail it opens over the panes — which do
/// not move or resize — and its entries can be clicked at their full
/// width. When the pointer leaves, it closes.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn the_rail_opens_under_the_pointer_and_closes_when_it_leaves() {
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    t.act(Action::NewTab);
    t.act(Action::SidebarRail);
    let rail = t.app.sidebar_width_px();
    let full = t.app.prefs.config.sidebar.width * t.app.view.screen.scale;
    let cols = t.app.term.mux.focused_pane().unwrap().terminal.cols();
    assert_eq!(t.app.sidebar_drawn_px(t.app.now()), rail);

    // Onto the rail.
    let (_, y) = t.sidebar_entry(0);
    t.move_to(f64::from(rail) * 0.5, y);
    assert!(t.app.sidebar.rail.opening());
    assert!(
        t.app
            .run_timers(t.app.now())
            .is_some_and(|next| next <= t.app.now() + crate::rail::FRAME * 2),
        "the loop is asked back for the next frame"
    );
    t.settle_rail();
    assert_eq!(t.app.sidebar_drawn_px(t.app.now()), full);
    assert_eq!(
        t.app.sidebar_width_px(),
        rail,
        "the panes keep the rail's room"
    );
    assert_eq!(t.app.term.mux.focused_pane().unwrap().terminal.cols(), cols);
    let (.., labels, floating, _) = t.app.sidebar.last_drawn.clone().unwrap();
    assert_eq!(
        (labels, floating),
        (1000, true),
        "fully open, over the panes"
    );

    // A click far out on the open panel, over where the pane is,
    // goes to the tab and not to the pane.
    assert_eq!(t.current_tab(), 1);
    t.click(f64::from(full) - 60.0, y);
    assert_eq!(t.current_tab(), 0, "the click chose the tab");

    // Off the panel: it closes.
    t.move_to(f64::from(full) + 200.0, y);
    assert!(!t.app.sidebar.rail.opening());
    t.settle_rail();
    let (.., labels, floating, _) = t.app.sidebar.last_drawn.clone().unwrap();
    assert_eq!((labels, floating), (0, false), "closed again");
}

/// With motion off the rail is open or closed at once, and no frames
/// are asked for.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn the_rail_jumps_when_motion_is_off() {
    let Some(mut t) = TestApp::bare_with(|config| {
        config.sidebar.rail = true;
        config.sidebar.animate = false;
    }) else {
        return;
    };
    assert!(
        t.app.sidebar.as_rail,
        "the config's rail is the starting state"
    );
    let rail = t.app.sidebar_width_px();
    // No tab yet, so no entry: anywhere on the panel.
    let y = f64::from(t.app.view.titlebar_height_px()) + 50.0;
    t.move_to(f64::from(rail) * 0.5, y);
    let now = t.app.now();
    assert_eq!(
        t.app.sidebar_drawn_px(now),
        t.app.prefs.config.sidebar.width * t.app.view.screen.scale
    );
    assert!(!t.app.sidebar.rail.moving(now));
}

/// An open rail lies over the pane. A full-screen program there that
/// asked for the mouse hears nothing of what the pointer does on the
/// panel: not its moves, not the wheel, not a click on the blank
/// below the entries.
#[test]
fn an_open_rail_keeps_the_mouse_from_the_program_under_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1003h\x1b[?1006h");
    let (_, full, y) = t.open_rail();
    let blank = f64::from(t.app.view.screen.height) - 40.0;
    let sent = t.written(0);

    // Out where the pane is, on an entry and on the blank below.
    t.move_to(full - 60.0, y);
    t.move_to(full - 80.0, blank);
    assert_eq!(t.written(0), sent, "the program was told of a move");
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -3.0));
    assert_eq!(t.written(0), sent, "the program was sent the wheel");
    t.click(full - 80.0, blank);
    assert_eq!(t.written(0), sent, "the program was sent a click");
    assert!(t.app.sidebar.rail.opening(), "the panel stays open");

    // Off the panel the program hears the pointer again.
    t.move_to(full + 120.0, blank - 200.0);
    assert_ne!(t.written(0), sent);
}

/// At the prompt, a press on the blank of an open rail is not a
/// press on the pane under it: no selection starts there.
#[test]
fn a_press_on_the_blank_of_an_open_rail_is_not_a_press_on_the_pane() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    let (_, full, _) = t.open_rail();
    let blank = f64::from(t.app.view.screen.height) - 40.0;
    t.move_to(full - 80.0, blank);
    t.mouse_down();
    assert!(!t.app.mouse.dragging(), "a selection began under the panel");
    t.move_to(full - 40.0, blank - 60.0);
    t.mouse_up();
    assert!(
        t.app
            .term
            .mux
            .focused_pane()
            .unwrap()
            .terminal
            .selection_text()
            .is_none_or(|text| text.is_empty())
    );
}

/// The settings page is under an open rail too: a click on an entry,
/// out past the rail's own width, chooses the tab.
#[test]
fn an_open_rail_takes_clicks_over_the_settings_page() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    assert_eq!(t.current_tab(), 1);
    let (_, full, y) = t.open_rail();
    t.move_to(full - 60.0, y);
    assert_eq!(t.app.sidebar.hovered_row(), Some(0), "the entry is hovered");
    t.click(full - 60.0, y);
    assert_eq!(t.current_tab(), 0, "the click chose the tab");
}

/// A drag begun in a pane that passes over the rail does not open
/// it.
#[test]
fn a_drag_from_a_pane_does_not_open_the_rail() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    t.act(Action::SidebarRail);
    let rail = f64::from(t.app.sidebar_width_px());
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(rail * 0.5, y);
    assert!(!t.app.sidebar.rail.opening(), "the drag opened the rail");
    t.mouse_up();
}

/// A drag a program was sent, let go over the rail: the program gets
/// the release it is owed, the drag is over, and the rail opens.
#[test]
fn a_forwarded_drag_let_go_on_the_rail_ends_and_opens_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1002h\x1b[?1006h");
    t.act(Action::SidebarRail);
    let rail = f64::from(t.app.sidebar_width_px());
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(rail * 0.5, y);
    assert!(!t.app.sidebar.rail.opening());
    t.mouse_up();
    let sent = t.written(0);
    assert!(sent.ends_with('m'), "no release: {sent:?}");
    assert!(!t.app.mouse.dragging());
    assert!(
        t.app.sidebar.rail.opening(),
        "the pointer is resting on the rail"
    );

    // A release on the panel with no press behind it goes nowhere.
    t.settle_rail();
    t.mouse_up();
    assert_eq!(t.written(0), sent);
}

/// A pointer that outruns the opening — already out where the close
/// button will be — is on the panel, and does not close it.
#[test]
fn a_pointer_ahead_of_the_opening_rail_keeps_it_open() {
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    t.act(Action::SidebarRail);
    let rail = f64::from(t.app.sidebar_width_px());
    let full = f64::from(t.app.prefs.config.sidebar.width * t.app.view.screen.scale);
    let (_, y) = t.sidebar_entry(0);
    t.move_to(rail * 0.5, y);
    assert!(f64::from(t.app.sidebar_drawn_px(t.app.now())) < full - 40.0);
    t.move_to(full - 30.0, y);
    assert!(t.app.sidebar.rail.opening());
    assert_eq!(t.app.sidebar.hovered_row(), Some(0));

    // On the way closed it has only what is drawn.
    t.settle_rail();
    t.move_to(full + 200.0, y);
    t.app.clock_ahead += crate::rail::TRAVEL / 2;
    t.move_to(full - 30.0, y);
    assert!(
        !t.app.sidebar.rail.opening(),
        "a closing rail was caught by its far edge"
    );
}

/// The full panel covers nothing: the wheel over it scrolls the pane
/// as it always did. Over a rail it does not.
#[test]
fn the_wheel_over_the_full_sidebar_still_scrolls_the_pane() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    let (x, y) = t.sidebar_entry(0);
    let offset = |t: &TestApp| {
        t.app
            .term
            .mux
            .focused_pane()
            .unwrap()
            .terminal
            .display_offset()
    };
    t.move_to(x, y);
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 3.0));
    assert!(offset(&t) > 0, "the pane did not scroll");
    let scrolled = offset(&t);
    t.act(Action::SidebarRail);
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 3.0));
    assert_eq!(offset(&t), scrolled);
}

/// Hidden while open and shown again with the pointer elsewhere, the
/// rail comes back closed.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_rail_hidden_while_open_comes_back_closed() {
    let Some(mut t) = TestApp::new() else { return };
    let (rail, ..) = t.open_rail();
    t.act(Action::ToggleSidebar);
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.act(Action::ToggleSidebar);
    assert!(!t.app.sidebar.rail.opening());
    assert_eq!(f64::from(t.app.sidebar_drawn_px(t.app.now())), rail);
}

/// An overlay takes the pointer: opening one closes the rail, and
/// closing it opens the rail again if the pointer is still there.
/// The pointer leaving the window closes it as well.
#[test]
fn an_overlay_or_the_pointer_leaving_closes_the_rail() {
    let Some(mut t) = TestApp::new() else { return };
    t.open_rail();
    t.act(Action::ShowShortcuts);
    assert!(!t.app.sidebar.rail.opening(), "open under an overlay");
    t.act(Action::ShowShortcuts);
    assert!(!t.overlay());
    assert!(t.app.sidebar.rail.opening(), "the pointer is still on it");
    t.settle_rail();
    t.app.on_cursor_left();
    assert!(
        !t.app.sidebar.rail.opening(),
        "the pointer has left the window"
    );
}

/// The close button is drawn only on a fully open panel, and only
/// then does a click land on it: on the way open, the same spot is
/// the entry.
#[test]
fn the_close_button_is_there_only_when_the_rail_is_fully_open() {
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    t.act(Action::NewTab);
    t.act(Action::SidebarRail);
    let rail = f64::from(t.app.sidebar_width_px());
    let (_, y) = t.sidebar_entry(0);
    t.move_to(rail * 0.5, y);

    // A fifth of the way through its travel, and a frame drawn there:
    // no point of the entry is its close button, so a press where one
    // would sit is a press on the entry.
    t.app.clock_ahead += crate::rail::TRAVEL / 5;
    t.app.update_sidebar();
    assert_eq!(
        t.sidebar_close_shown(0),
        None,
        "a button drawn on the way open"
    );
    let x = f64::from(t.app.sidebar_drawn_px(t.app.now())) - 20.0;
    t.move_to(x, y);
    assert_eq!(t.app.sidebar.hovered_row(), Some(0));
    assert_eq!(t.app.tab_close_at_pixel(x, y), None, "a button not drawn");

    t.settle_rail();
    let (x, y) = t.sidebar_close(0);
    t.move_to(x, y);
    assert_eq!(t.app.tab_close_at_pixel(x, y), Some(0));
    t.mouse_down();
    t.mouse_up();
    assert_eq!(t.tabs(), 1, "the click closed the tab");
}

/// A sidebar hidden by a saved config while its rail was open comes
/// back as a closed rail.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_rail_hidden_by_a_save_comes_back_closed() {
    let scratch = Scratch::new("live-rail");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let file = scratch.dir().join("config.toml");
    let railed = SHIPPED_CONFIG.replacen("rail = false", "rail = true", 1);
    std::fs::write(&file, &railed).unwrap();
    t.look();
    let rail = f64::from(t.app.sidebar_width_px());
    let (_, y) = t.sidebar_entry(0);
    t.move_to(rail * 0.5, y);
    t.settle_rail();
    assert!(t.app.sidebar.rail.opening());
    std::fs::write(
        &file,
        railed.replacen("visible = true", "visible = false", 1),
    )
    .unwrap();
    t.look();
    assert!(!t.app.sidebar.visible);
    t.app.on_cursor_left();
    std::fs::write(&file, &railed).unwrap();
    t.look();
    t.settle_rail();
    assert!(t.app.sidebar.visible && t.app.sidebar.as_rail);
    assert_eq!(f64::from(t.app.sidebar_drawn_px(t.app.now())), rail);
}
