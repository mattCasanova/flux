//! The footer strip: the room it takes from the shells, and when it
//! has none. What it shows, and a press on it, are in `chips`.

mod branch;
mod chips;
mod folder;

use crate::keys::Action;

use super::scratch::{Scratch, shipped_config_with};
use super::test_app::TestApp;

/// An app at a prompt with the strip shown.
fn with_strip() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.app.prefs.config.footer.show = true;
    t.app.apply_window_layout();
    Some(t)
}

/// The foot of the focused pane's viewport, and its rows.
fn pane_foot(t: &TestApp) -> (f32, usize) {
    let pane = t.app.term.mux.focused_pane().unwrap();
    (pane.viewport.y + pane.viewport.height, pane.terminal.rows())
}

/// Whether two places in pixels are the same, to a thousandth.
fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn the_strip_takes_its_height_from_the_shells() {
    let Some(mut t) = TestApp::new() else { return };
    assert_eq!(t.app.footer_rect(), None, "off in a test app");
    let (foot, rows) = pane_foot(&t);
    t.app.prefs.config.footer.show = true;
    t.app.apply_window_layout();
    let strip = t.app.footer_rect().unwrap();
    let height = t.app.view.renderer.as_ref().unwrap().footer_height();
    assert!(same(strip.height, height), "{strip:?}, {height}");
    assert!(
        same(strip.y + strip.height, 1000.0),
        "at the window's foot: {strip:?}"
    );
    assert!(
        same(strip.x, t.app.sidebar_width_px()),
        "from the sidebar's edge: {strip:?}"
    );
    assert!(
        same(strip.x + strip.width, 1600.0),
        "to the window's right: {strip:?}"
    );
    let (foot_now, rows_now) = pane_foot(&t);
    assert!(
        same(foot - foot_now, height),
        "the pane gave up {}, not {height}",
        foot - foot_now
    );
    assert!(foot_now <= strip.y, "{foot_now} > {}", strip.y);
    assert!(rows_now < rows, "{rows_now} rows, {rows} before");
}

/// The shipped config with the strip turned off, saved in `scratch`,
/// and an app following it.
fn watching_without_strip(scratch: &Scratch) -> Option<TestApp> {
    let text = shipped_config_with(
        "show = true\n\n[accessibility]",
        "show = false\n\n[accessibility]",
    );
    TestApp::watching_config(scratch, &text)
}

#[test]
fn show_false_gives_the_room_back_live_on_reload() {
    let scratch = Scratch::new("footer-reload");
    let Some(mut t) = watching_without_strip(&scratch) else {
        return;
    };
    let (foot, rows) = pane_foot(&t);
    t.save_config(&scratch, "show = false", "show = true");
    assert!(t.app.footer_rect().is_some(), "on at the save");
    assert!(pane_foot(&t).1 < rows);
    t.save_config(&scratch, "show = true", "show = false");
    assert_eq!(t.app.footer_rect(), None);
    assert_eq!(pane_foot(&t), (foot, rows), "the room is the pane's again");
    assert_eq!(
        t.notice_text(),
        "config applied",
        "nothing waits for a launch"
    );
}

#[test]
fn each_shell_is_resized_once_when_the_strip_comes() {
    let scratch = Scratch::new("footer-resize");
    let Some(mut t) = watching_without_strip(&scratch) else {
        return;
    };
    t.act(Action::SplitRight);
    let before = [t.resize_count(0), t.resize_count(1)];
    t.save_config(&scratch, "show = false", "show = true");
    assert!(t.app.footer_rect().is_some());
    assert_eq!(
        [t.resize_count(0), t.resize_count(1)],
        before.map(|count| count + 1)
    );
}

#[test]
fn no_strip_on_the_settings_page() {
    let Some(mut t) = with_strip() else { return };
    assert!(t.app.footer_rect().is_some());
    t.act(Action::OpenSettings);
    assert!(t.app.term.settings_shown());
    assert_eq!(t.app.footer_rect(), None);
}

/// A window whose panes would keep under two rows of cells has no
/// strip, and the panes keep the room.
#[test]
fn a_short_window_has_no_strip() {
    let Some(mut t) = with_strip() else { return };
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let (cell_h, strip_h) = (renderer.cell_metrics().height, renderer.footer_height());
    let pad_y = crate::app::layout::padding_y(&t.app.prefs.config, t.app.view.screen.scale);
    let chrome = t.app.view.titlebar_height_px() + pad_y * 2.0 + strip_h;
    let short = flux_types::num::u32_from_f32((chrome + cell_h * 1.5).ceil());
    t.app.handle_resize(1600, short);
    assert_eq!(t.app.footer_rect(), None, "{short} pixels tall");
    let room = pane_foot(&t).0 - t.app.view.titlebar_height_px() - pad_y;
    assert!(room > cell_h * 1.5, "the pane kept the room: {room}");
    let tall = flux_types::num::u32_from_f32((chrome + cell_h * 2.5).ceil());
    t.app.handle_resize(1600, tall);
    assert!(t.app.footer_rect().is_some(), "{tall} pixels tall");
}

/// A window dragged as narrow as the sidebar, or narrower, has no
/// strip (so the renderer is handed none, not a strip with no room);
/// wide again, it has one.
#[test]
fn a_narrow_window_has_no_strip() {
    let Some(mut t) = with_strip() else { return };
    let height = t.app.view.screen.height;
    let sidebar = t.app.sidebar_width_px();
    let cell_w = t.app.view.renderer.as_ref().unwrap().cell_metrics().width;
    for width in [sidebar, sidebar + cell_w * 1.5, sidebar / 2.0] {
        let narrow = flux_types::num::u32_from_f32(width.floor());
        t.app.handle_resize(narrow, height);
        assert_eq!(t.app.footer_rect(), None, "{narrow} pixels wide");
    }
    t.app.handle_resize(1600, height);
    assert!(t.app.footer_rect().is_some(), "wide again");
}
