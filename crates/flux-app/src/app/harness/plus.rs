//! The plus over the sidebar's rows: a press opens a menu of New tab
//! and New group, each with its chord; a pick does what the chord
//! does. Its keys, how it closes, the plus lit, the rail and a hidden
//! sidebar. What is open or in the way when it opens is in
//! `plus_around`; the click guard in `plus_guard`.

use std::collections::HashMap;

use flux_renderer::OverlayHit;
use flux_types::num;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::keyboard::NamedKey;

use crate::app::PopupState;
use crate::keys::{Action, Keymap};

use super::shared::fill_scrollback;
use super::test_app::{RUNNING, TestApp};

impl TestApp {
    /// The middle of the sidebar's plus, as drawn.
    pub(super) fn plus(&self) -> (f64, f64) {
        let renderer = self.app.view.renderer.as_ref().unwrap();
        let plus = renderer.sidebar_plus_rect().expect("the plus is drawn");
        (
            f64::from(plus.x + plus.width * 0.5),
            f64::from(plus.y + plus.height * 0.5),
        )
    }

    /// With the sidebar a rail: rest the pointer on the plus until the
    /// rail is open, then press it. The menu is open.
    fn menu_from_the_open_rail(&mut self) {
        let (x, y) = self.plus();
        self.move_to(x, y);
        self.settle_rail();
        assert!(self.app.sidebar.rail.opening(), "the rail opened");
        self.press_here();
        assert!(self.plus_menu_open());
    }

    /// Click the middle of the plus.
    pub(super) fn click_plus(&mut self) {
        let (x, y) = self.plus();
        self.click(x, y);
    }

    pub(super) fn plus_menu_open(&self) -> bool {
        matches!(self.app.overlays.popup, PopupState::PlusMenu)
    }

    /// The menu's rows, label and chord, as its panel has them.
    pub(super) fn plus_menu_rows(&self) -> Vec<(String, String)> {
        let panel = self
            .app
            .overlays
            .plus_menu
            .panel(&self.app.prefs.keymap, (0, 0));
        let rows = panel.sections.iter().flat_map(|section| &section.rows);
        rows.map(|row| (row.label.clone(), row.hint.clone()))
            .collect()
    }

    /// The plus as the renderer drew it: lit when its square is
    /// filled, so that just inside its top edge it is unlike the panel
    /// just left of it.
    pub(super) fn plus_lit(&mut self) -> bool {
        let renderer = self.app.view.renderer.as_mut().unwrap();
        let plus = renderer.sidebar_plus_rect().expect("the plus is drawn");
        let frame = renderer.capture().unwrap();
        let y = num::u32_from_f32(plus.y + 2.0);
        let inside = frame.pixel(num::u32_from_f32(plus.x + plus.width * 0.5), y);
        inside != frame.pixel(num::u32_from_f32(plus.x - 4.0), y)
    }

    /// The menu's row the renderer shows lit: the one Enter picks.
    fn lit_row(&self) -> Option<usize> {
        self.app.view.renderer.as_ref().unwrap().overlay_selected()
    }

    /// Open the plus's menu, go down to row `row` by key, see it shown
    /// lit, and pick it with Enter.
    pub(super) fn pick_by_key(&mut self, row: usize) {
        self.click_plus();
        for _ in 0..row {
            self.key(NamedKey::ArrowDown);
        }
        assert_eq!(self.lit_row(), Some(row), "the row shown lit");
        self.key(NamedKey::Enter);
    }

    /// Press `button` at (x, y) and let it go.
    pub(super) fn click_with(&mut self, button: MouseButton, x: f64, y: f64) {
        self.move_to(x, y);
        self.app.on_mouse_button(ElementState::Pressed, button);
        self.app.on_mouse_button(ElementState::Released, button);
    }

    /// The keymap, with `overrides` (action name, chord; empty
    /// unbinds) laid over the defaults.
    pub(super) fn rebind(&mut self, overrides: &[(&str, &str)]) {
        let overrides: HashMap<String, String> = overrides
            .iter()
            .map(|(name, chord)| ((*name).to_string(), (*chord).to_string()))
            .collect();
        self.app.prefs.keymap = Keymap::defaults().with_overrides(&overrides);
    }
}

/// Each of the menu's actions with its chord as the keymap writes it.
fn offered(keymap: &Keymap) -> Vec<(String, String)> {
    [Action::NewTab, Action::NewGroup]
        .iter()
        .map(|action| {
            let chord = keymap.chord_label(*action).expect("bound by default");
            (action.info().label.to_string(), chord)
        })
        .collect()
}

/// A press on the plus opens a menu of New tab and New group, each
/// with its chord, and opens nothing else. Rebound, a row shows the
/// new chord. Fails on: a press that opens nothing or the palette;
/// chords written into the code.
#[test]
fn a_press_on_the_plus_opens_a_menu_of_new_tab_and_new_group() {
    let Some(mut t) = TestApp::new() else { return };
    t.click_plus();
    assert!(t.plus_menu_open());
    assert_eq!(t.plus_menu_rows(), offered(&t.app.prefs.keymap));
    let renderer = t.app.view.renderer.as_ref().unwrap();
    assert!(renderer.overlay_row_center(1).is_some(), "two rows drawn");
    assert!(renderer.overlay_row_center(2).is_none(), "and no third");
    assert_eq!(t.tabs(), 1, "nothing ran");

    t.key(NamedKey::Escape);
    t.rebind(&[("new_tab", "ctrl+alt+n")]);
    t.click_plus();
    let rows = t.plus_menu_rows();
    assert_eq!(rows, offered(&t.app.prefs.keymap));
    assert_eq!(
        rows[0].1,
        t.app.prefs.keymap.chord_label(Action::NewTab).unwrap()
    );
    assert!(rows[0].1.contains('N'), "the new chord: {}", rows[0].1);
}

/// An action with no chord shows "—" in its row, and the row still
/// runs it. Fails on chords written into the code.
#[test]
fn an_unbound_new_tab_shows_a_dash_and_still_runs() {
    let Some(mut t) = TestApp::new() else { return };
    t.rebind(&[("new_tab", "")]);
    t.click_plus();
    assert_eq!(t.plus_menu_rows()[0], ("New tab".into(), "—".into()));
    t.key(NamedKey::Enter);
    assert_eq!(t.tabs(), 2);
    assert!(!t.plus_menu_open());
}

/// Enter opens a tab; Down, which lights the second row, then Enter
/// opens a group. Fails on: Enter not wired; Down not moving, or not
/// shown; the rows in the other order.
#[test]
fn enter_opens_a_tab_and_down_then_enter_a_group() {
    let Some(mut t) = TestApp::new() else { return };
    t.pick_by_key(0);
    assert!(!t.plus_menu_open());
    assert_eq!(t.tabs(), 2);
    assert_eq!(t.app.term.mux.groups().len(), 1, "a tab, not a group");

    t.pick_by_key(1);
    assert!(!t.plus_menu_open());
    assert_eq!(t.tabs(), 3);
    assert_eq!(t.app.term.mux.groups().len(), 2, "a group");
}

/// Up at the first row and Down at the last stay put, and are shown
/// to. Fails on a selection that wraps or runs off the end.
#[test]
fn up_at_the_first_row_and_down_at_the_last_stay_put() {
    let Some(mut t) = TestApp::new() else { return };
    t.click_plus();
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.lit_row(), Some(0));
    t.key(NamedKey::Enter);
    assert_eq!((t.tabs(), t.app.term.mux.groups().len()), (2, 1), "a tab");

    t.click_plus();
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.lit_row(), Some(1));
    t.key(NamedKey::Enter);
    assert_eq!((t.tabs(), t.app.term.mux.groups().len()), (3, 2), "a group");
}

/// Esc closes the menu. A press on a pane closes it too, and goes no
/// further: no tab, nothing written to the shell, no selection begun
/// and no block selected. Fails on a press that falls through.
#[test]
fn esc_or_a_press_on_a_pane_closes_it_and_the_press_goes_no_further() {
    let Some(mut t) = TestApp::new() else { return };
    t.click_plus();
    t.key(NamedKey::Escape);
    assert!(!t.plus_menu_open());

    fill_scrollback(&mut t, 0);
    let written = t.written(0);
    t.click_plus();
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.mouse_down();
    assert!(!t.plus_menu_open(), "closed by the press");
    t.mouse_up();
    assert_eq!(t.tabs(), 1);
    assert_eq!(t.written(0), written);
    let terminal = t.app.term.terminal().unwrap();
    assert!(!terminal.has_selection() && !terminal.has_block_selection());

    // A press there with no menu open selects the block: so the one
    // that closed the menu was kept from it.
    t.click(x, y);
    assert!(t.app.term.terminal().unwrap().has_block_selection());
}

/// The plus toggles: a second press on it, the pointer still, closes
/// the menu, though the first press guarded the pointer; a third
/// opens it again. Fails on a build that reopens it in the same
/// press, or asks the guard before the plus.
#[test]
fn a_second_press_on_the_plus_closes_the_menu_and_a_third_opens_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.click_plus();
    assert!(t.plus_menu_open());
    t.click_plus();
    assert!(!t.plus_menu_open(), "the second press closed it");
    t.click_plus();
    assert!(t.plus_menu_open(), "the third opened it");
}

/// Nothing happens behind the menu: text typed and the new-tab chord
/// are taken and do nothing. Fails on a menu that is not modal.
#[test]
fn nothing_happens_behind_the_menu() {
    let Some(mut t) = TestApp::new() else { return };
    t.click_plus();
    t.type_text("ls");
    t.act(Action::NewTab);
    assert_eq!(t.input(), "");
    assert_eq!(t.tabs(), 1);
    assert!(t.plus_menu_open());
}

/// A right or a middle press on the plus opens nothing, and one on a
/// row of the menu runs nothing. Fails on a press of any button that
/// is taken as a left one.
#[test]
fn a_right_or_middle_press_on_the_plus_or_a_row_does_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    let (x, y) = t.plus();
    for button in [MouseButton::Right, MouseButton::Middle] {
        t.click_with(button, x, y);
        assert!(!t.plus_menu_open(), "{button:?}");
    }
    t.click_plus();
    for button in [MouseButton::Right, MouseButton::Middle] {
        let (x, y) = t.overlay_row(0);
        t.click_with(button, x, y);
        assert!(t.plus_menu_open(), "{button:?}");
        assert_eq!(t.tabs(), 1, "{button:?}");
    }
}

/// The plus is lit under the pointer, and while its menu is open
/// wherever the pointer goes; not once it closes. On the plus no row
/// is hovered and no card shows. Fails on a plus left lit after its
/// menu closes.
#[test]
fn the_plus_is_lit_under_the_pointer_and_while_its_menu_is_open() {
    let Some(mut t) = TestApp::new() else { return };
    assert!(!t.plus_lit());
    let (x, y) = t.plus();
    t.move_to(x, y);
    assert!(t.plus_lit());
    assert_eq!(t.app.sidebar.hovered_row(), None);
    assert!(t.app.sidebar.last_card.is_none());

    t.mouse_down();
    t.mouse_up();
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    assert!(t.plus_menu_open());
    assert!(t.plus_lit(), "lit for its menu");
    t.key(NamedKey::Escape);
    assert!(!t.plus_lit());
}

impl TestApp {
    /// Draw the next frame of the first tab's sliding bar, and see
    /// that it moved.
    fn next_frame_of_the_bar(&mut self) {
        let before = self.drawn_entries()[0].sweep;
        self.app.clock_ahead += crate::app::SWEEP_CROSSING / 3;
        let now = self.app.now();
        self.app.advance_sweep(now);
        assert_ne!(self.drawn_entries()[0].sweep, before, "the bar moved");
    }
}

/// A frame of a working tab's sliding bar draws the panel as it last
/// stood, the plus's light with it: lit under the pointer, and lit for
/// its open menu. Fails on a frame that drops the light.
#[test]
fn a_frame_of_a_sliding_bar_keeps_the_plus_lit() {
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    t.feed(0, RUNNING);
    let (x, y) = t.plus();
    t.move_to(x, y);
    t.next_frame_of_the_bar();
    assert!(t.plus_lit(), "lit under the pointer");
    t.press_here();
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    assert!(t.plus_menu_open());
    t.next_frame_of_the_bar();
    assert!(t.plus_lit(), "lit for its menu");
}

/// On the rail the plus is over the icons, and does not move as the
/// rail opens under the pointer. A press there opens the menu. Fails
/// on a plus at the right end.
#[test]
fn on_the_rail_the_plus_sits_over_the_icons_and_stays_put() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SidebarRail);
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let plus = renderer.sidebar_plus_rect().unwrap();
    assert!(plus.x + plus.width <= renderer.sidebar_rail_width());
    t.menu_from_the_open_rail();
    let renderer = t.app.view.renderer.as_ref().unwrap();
    assert_eq!(renderer.sidebar_plus_rect(), Some(plus));
}

/// The window losing focus closes the menu, as the system's menus
/// close: no menu, the plus unlit, and no guard set. Fails on a menu
/// left open over a window in the background.
#[test]
fn losing_focus_closes_the_menu() {
    let Some(mut t) = TestApp::new() else { return };
    t.click_plus();
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.app.on_window_event(WindowEvent::Focused(false));
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    assert!(!t.plus_lit());
    assert!(t.app.mouse.click_guard.is_none());
}

/// Losing focus closes the plus's menu alone: the palette, the
/// shortcuts sheet and the theme picker are no menus, and stay open
/// for when the window comes back. Fails on a focus loss that closes
/// every overlay.
#[test]
fn losing_focus_leaves_the_other_overlays_open() {
    let Some(mut t) = TestApp::new() else { return };
    for action in [
        Action::CommandPalette,
        Action::ShowShortcuts,
        Action::PickTheme,
    ] {
        t.act(action);
        assert!(t.app.overlays.modal_open(), "{action:?} opened");
        let open = std::mem::discriminant(&t.app.overlays.popup);
        t.app.on_window_event(WindowEvent::Focused(false));
        let now = std::mem::discriminant(&t.app.overlays.popup);
        assert_eq!(now, open, "{action:?}: still open");
        t.key(NamedKey::Escape);
    }
}

/// The menu hangs from the plus's foot wherever the plus is drawn:
/// opened at 2x, and the window then on a 1x screen, its top, a blank
/// line above its first row, is under the plus as drawn at 1x. Fails
/// on a menu that keeps its pixels, and on one with no blank line.
#[test]
fn the_menu_hangs_from_the_plus_as_the_scale_changes() {
    let Some(mut t) = TestApp::new() else { return };
    t.click_plus();
    t.app.handle_scale_change(1.0);
    assert!(t.plus_menu_open());
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let plus = renderer.sidebar_plus_rect().unwrap();
    let (x, foot) = (plus.x + 1.0, plus.y + plus.height);
    assert_eq!(renderer.overlay_hit(x, foot - 0.5), OverlayHit::Outside);
    assert_ne!(renderer.overlay_hit(x, foot + 0.5), OverlayHit::Outside);
    let [first, second] = [0, 1].map(|row| renderer.overlay_row_center(row).unwrap().1);
    assert!(first - foot > second - first, "a blank line above row 0");
}

/// On the rail, the menu opened from the open rail stays where it
/// hung while the rail closes under it (a modal overlay closes the
/// rail), and still picks. Fails on a menu opened over a rail left
/// open.
#[test]
fn on_the_rail_the_menu_stays_where_it_hung_as_the_rail_closes() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SidebarRail);
    t.menu_from_the_open_rail();
    let hung = t.overlay_row(0);
    t.settle_rail();
    assert!(!t.app.sidebar.rail.opening(), "the rail closed");
    assert!(t.plus_menu_open());
    assert_eq!(t.overlay_row(0), hung, "the menu did not move");
    t.click(hung.0, hung.1);
    assert_eq!(t.tabs(), 2, "New tab was picked");
}

/// A hidden sidebar has no plus, and a press where it was reaches
/// the pane. Fails on places left behind by `hide_sidebar`.
#[test]
fn a_hidden_sidebar_has_no_plus() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    let (x, y) = t.plus();
    t.act(Action::ToggleSidebar);
    let renderer = t.app.view.renderer.as_ref().unwrap();
    assert_eq!(renderer.sidebar_plus_rect(), None);
    t.click(x, y);
    assert!(!t.plus_menu_open());
    assert!(
        t.app.term.terminal().unwrap().has_block_selection(),
        "the pane had the press"
    );
}
