//! A held divider and the sidebar: while the divider is held, the
//! sidebar lights no row and the rail does not open, whether the
//! pointer moves there or a key changes what is under it. The release
//! gives the pointer back to them.

use winit::keyboard::NamedKey;
use winit::window::CursorIcon;

use crate::keys::Action;

use super::shared::split_app;
use super::test_app::TestApp;

impl TestApp {
    /// Show the sidebar as a rail, closed.
    fn as_a_rail(&mut self) {
        self.act(Action::SidebarRail);
        self.settle_rail();
    }

    /// Take hold of gap 0 and drag it over the sidebar's first row:
    /// the row is not lit, and the rail does not open.
    fn hold_over_a_row(&mut self) {
        let press = self.take_gap(0);
        let (_, row_y) = self.sidebar_entry(0);
        let over = f64::from(self.app.sidebar_width_px()) * 0.5;
        self.move_to(over, press.1);
        self.move_to(over, row_y);
        assert!(self.held() && self.app.on_sidebar(over, row_y));
        self.held_over_nothing();
    }

    /// No row of the sidebar is lit, and the rail is not opening.
    #[track_caller]
    fn held_over_nothing(&self) {
        assert!(self.app.sidebar.offers_nothing(), "a row is lit");
        assert!(!self.app.sidebar.rail.opening(), "the rail is opening");
    }
}

/// A held divider dragged over the sidebar lights no row of it, and
/// over a rail does not open it: the pointer is the divider's.
#[test]
fn a_held_divider_over_the_sidebar_lights_no_row_and_opens_no_rail() {
    for rail in [false, true] {
        let Some(mut t) = split_app() else { return };
        if rail {
            t.as_a_rail();
        }
        t.hold_over_a_row();
        t.mouse_up();
    }
}

/// A key that changes what is under a still pointer (the next tab,
/// or a zoom) lights no row while a divider is held.
#[test]
fn a_key_under_a_held_divider_lights_no_row() {
    for key in [Action::NextTab, Action::ZoomPane] {
        let Some(mut t) = split_app() else { return };
        t.act(Action::NewTab);
        t.act(Action::PrevTab);
        t.hold_over_a_row();
        t.act(key);
        t.held_over_nothing();
        t.mouse_up();
    }
}

/// The palette opened and closed by key, the pointer still on the
/// rail and a divider held: the rail does not open.
#[test]
fn a_palette_under_a_held_divider_opens_no_rail() {
    let Some(mut t) = split_app() else { return };
    t.as_a_rail();
    t.hold_over_a_row();
    t.act(Action::CommandPalette);
    t.key(NamedKey::Escape);
    assert!(!t.overlay());
    t.held_over_nothing();
    t.mouse_up();
}

/// Let go over the sidebar, the divider gives the pointer back: the
/// row under it lights, and a rail opens.
#[test]
fn the_release_over_the_sidebar_lights_its_row_or_opens_the_rail() {
    for rail in [false, true] {
        let Some(mut t) = split_app() else { return };
        if rail {
            t.as_a_rail();
        }
        t.hold_over_a_row();
        t.mouse_up();
        if rail {
            assert!(t.app.sidebar.rail.opening(), "the rail did not open");
        } else {
            assert_eq!(t.app.sidebar.hovered_row(), Some(0), "the row is not lit");
        }
    }
}

/// A stacked divider held and dragged onto the sidebar's edge keeps
/// its own shape there: the edge is not about to be taken hold of.
#[test]
fn a_held_divider_keeps_its_shape_over_the_sidebars_edge() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SplitDown);
    let press = t.take_gap(0);
    assert_eq!(t.app.mouse.pointer, CursorIcon::RowResize);
    let edge = f64::from(t.app.sidebar_width_px());
    t.move_to(edge + 1.0, press.1);
    assert!(
        t.app.on_sidebar_edge(edge + 1.0, press.1),
        "not on the edge"
    );
    assert_eq!(t.app.mouse.pointer, CursorIcon::RowResize);
    t.mouse_up();
}
