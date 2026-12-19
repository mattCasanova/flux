//! The window's least width: the pane beside the sidebar keeps twenty
//! columns, so a shell's lines are never folded to nothing.

use crate::app::effect::Effect;
use crate::keys::Action;

use super::test_app::TestApp;

/// The least width the window was last given.
fn least(t: &TestApp) -> u32 {
    t.app
        .view
        .least_width
        .expect("the window was given a least width")
}

/// The focused pane's columns in a window `width` pixels wide.
fn cols_at(t: &mut TestApp, width: u32) -> usize {
    let height = t.app.view.screen.height;
    t.app.handle_resize(width, height);
    t.app.term.mux.focused_pane().unwrap().terminal.cols()
}

#[test]
fn at_its_least_width_the_window_keeps_twenty_columns_for_the_pane() {
    let Some(mut t) = TestApp::new() else { return };
    let width = least(&t);
    let cols = cols_at(&mut t, width);
    assert_eq!(cols, 20, "{cols} columns at {width} pixels");
    assert!(
        cols_at(&mut t, width - 40) < 20,
        "and no wider than it needs"
    );
}

#[test]
fn bigger_text_asks_more_room_and_no_sidebar_less() {
    let Some(mut t) = TestApp::new() else { return };
    let first = least(&t);
    t.act(Action::FontBigger);
    let bigger = least(&t);
    assert!(bigger > first, "bigger text: {first} to {bigger}");
    assert_eq!(t.app.view.last_effect(), Some(Effect::LeastWidth(bigger)));
    t.act(Action::ToggleSidebar);
    let bare = least(&t);
    assert!(bare < bigger, "no sidebar: {bigger} to {bare}");
    assert_eq!(t.app.view.last_effect(), Some(Effect::LeastWidth(bare)));
    assert_eq!(cols_at(&mut t, bare), 20);
}
