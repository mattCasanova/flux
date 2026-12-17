//! The plus's menu and what is around it: the find bar it puts away,
//! the settings page in front, the most tabs and groups there may be,
//! quitting, the other overlays, the menu bar, the palette's query,
//! the paste key, a window so short that the menu is pushed up over
//! the plus, and a saved config that hides the sidebar.

use flux_renderer::OverlayHit;
use flux_types::num;
use winit::keyboard::NamedKey;

use crate::keys::Action;

use super::scratch::Scratch;
use super::shared::split_app;
use super::test_app::{RUNNING, TestApp};

/// The find bar is put away when the menu opens: its search is
/// cleared, and it is not back when the menu closes. Fails on a menu
/// opened over a popup it did not close.
#[test]
fn the_find_bar_is_put_away_when_the_menu_opens() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::Find);
    t.type_text("line");
    assert!(t.app.term.terminal().unwrap().search_active());
    t.click_plus();
    assert!(t.plus_menu_open());
    assert!(!t.app.term.terminal().unwrap().search_active());
    t.key(NamedKey::Escape);
    assert!(matches!(
        t.app.overlays.popup,
        crate::app::PopupState::Hidden
    ));
}

impl TestApp {
    /// Bring the settings page to the front, do `what`, and say what
    /// it did: how many tabs it added, where the tab then on screen
    /// stands against where the page stood, and whether the page is
    /// still on screen.
    fn done_on_the_settings_page(&mut self, what: impl FnOnce(&mut Self)) -> (usize, i64, bool) {
        let mux = &self.app.term.mux;
        let page = mux.tabs.iter().position(|tab| tab.page().is_some());
        let page = page.expect("the settings page is open");
        self.app.select_tab(page);
        assert!(self.app.term.settings_shown());
        let tabs = self.tabs();
        what(self);
        let moved = num::i64_from_usize(self.current_tab()) - num::i64_from_usize(page);
        (self.tabs() - tabs, moved, self.app.term.settings_shown())
    }
}

/// With the settings page in front, a pick does what its chord does
/// there. Fails on a menu whose keys the page takes.
#[test]
fn with_the_settings_page_in_front_a_pick_does_what_the_chord_does() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    for (row, action) in [Action::NewTab, Action::NewGroup].into_iter().enumerate() {
        let by_chord = t.done_on_the_settings_page(|t| t.act(action));
        let by_menu = t.done_on_the_settings_page(|t| t.pick_by_key(row));
        assert_eq!(by_menu, by_chord, "{action:?}");
        assert_eq!(by_menu.0, 1, "{action:?} opened a tab");
    }
}

/// At the most tabs there may be, a pick says why nothing opened, as
/// its chord would. Fails on a menu that checks the count itself and
/// says nothing.
#[test]
fn at_the_most_tabs_a_pick_says_why_nothing_opened() {
    let Some(mut t) = TestApp::new() else { return };
    for _ in 1..64 {
        t.app.new_tab();
    }
    for (row, what) in ["tab", "group"].into_iter().enumerate() {
        t.pick_by_key(row);
        assert_eq!(t.tabs(), 64);
        assert_eq!(
            t.notice_text(),
            format!("could not open a new {what}: 64 tabs are open, the most there may be")
        );
    }
}

/// With nine groups open, and room for more tabs, New group from the
/// menu says why nothing opened, as its chord would. Fails on a New
/// group row that gives the tabs' notice whatever the count.
#[test]
fn at_the_most_groups_new_group_says_why_nothing_opened() {
    let Some(mut t) = TestApp::new() else { return };
    for _ in 1..9 {
        t.app.new_group();
    }
    t.pick_by_key(1);
    assert_eq!((t.app.term.mux.groups().len(), t.tabs()), (9, 9));
    let full = "9 groups are open, the most there may be";
    assert_eq!(
        t.notice_text(),
        format!("could not open a new group: {full}")
    );
}

/// From inside the menu, the palette's, the cheat sheet's and the
/// theme picker's keys open theirs in its place: the menu is gone and
/// the plus unlit. Quit with a command running asks its question with
/// the menu gone. Fails on a menu left open under another overlay.
#[test]
fn another_overlay_or_quits_question_takes_the_menus_place() {
    let Some(mut t) = TestApp::new() else { return };
    for action in [
        Action::CommandPalette,
        Action::ShowShortcuts,
        Action::PickTheme,
    ] {
        t.click_plus();
        t.act(action);
        assert!(t.app.overlays.modal_open(), "{action:?} opened");
        assert!(!t.plus_menu_open() && !t.plus_lit(), "{action:?}");
        t.key(NamedKey::Escape);
    }
    t.feed(0, RUNNING);
    t.click_plus();
    t.act(Action::Quit);
    assert!(t.app.asking_to_quit());
    assert!(!t.plus_menu_open() && !t.plus_lit(), "Quit");
}

/// The paste key with the menu open pastes nothing, into the prompt or
/// the palette's query, and opens nothing: the menu is as it was. With
/// the menu closed, it pastes. Fails on a menu that lets it through.
#[test]
fn the_paste_key_with_the_menu_open_pastes_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    t.holding_text("echo pasted");
    t.click_plus();
    t.act(Action::Paste);
    assert!(t.plus_menu_open());
    assert_eq!(t.app.overlays.palette.query, "");
    assert_eq!(
        (t.input(), t.written(0), t.tabs()),
        (String::new(), String::new(), 1)
    );
    t.key(NamedKey::Escape);
    t.act(Action::Paste);
    assert_eq!(t.input(), "echo pasted");
}

/// Quit still quits with the menu open: it is asked before any
/// overlay. Fails on a menu that takes the quit chord.
#[test]
fn quit_still_quits_with_the_menu_open() {
    let Some(mut t) = TestApp::new() else { return };
    t.click_plus();
    t.act(Action::Quit);
    assert!(t.app.quitting);
}

/// An item of the menu bar with no chord closes the menu and runs.
/// Fails on a menu that is not modal.
#[test]
fn a_menu_bar_item_closes_the_menu_and_runs() {
    let Some(mut t) = TestApp::new() else { return };
    t.rebind(&[("new_tab", "")]);
    t.click_plus();
    t.app.run_menu_action(Action::NewTab, t.app.now());
    assert!(!t.plus_menu_open());
    assert_eq!(t.tabs(), 2);
}

/// Letters typed with the menu open go nowhere: not into the
/// palette's query (which the palette empties itself when it opens,
/// so it is looked at here, at once), and the first row is still the
/// one Enter picks. Fails on keys that fall through to the palette's
/// list.
#[test]
fn letters_typed_into_the_menu_leave_the_palette_alone() {
    let Some(mut t) = TestApp::new() else { return };
    t.click_plus();
    t.type_text("split");
    assert_eq!(t.app.overlays.palette.query, "");
    assert!(t.plus_menu_open());
    t.key(NamedKey::Enter);
    assert_eq!((t.tabs(), t.panes()), (2, 1), "a new tab, not a split");
}

impl TestApp {
    /// What of the menu is over the middle of the plus.
    fn menu_over_the_plus(&self, plus: (f64, f64)) -> OverlayHit {
        let renderer = self.app.view.renderer.as_ref().unwrap();
        renderer.overlay_hit(num::f32_from_f64(plus.0), num::f32_from_f64(plus.1))
    }

    /// Shorten the window, the menu open, four pixels at a time,
    /// until the menu is pushed up over the plus, which stays drawn
    /// where it was. On the way the menu keeps one column: its rows
    /// are cut, both at once, and its box keeps its width (a second
    /// column, even an empty one, would widen it). The plus's middle.
    fn menu_pushed_over_the_plus(&mut self) -> (f64, f64) {
        let plus = self.plus();
        let drawn = self.app.view.renderer.as_ref().unwrap().sidebar_plus_rect();
        self.click_plus();
        let width = self.app.view.screen.width;
        let (mut rows_drawn, mut widths) = (Vec::new(), Vec::new());
        let found = (1..250).rev().map(|step| step * 4).find(|height| {
            self.app.handle_resize(width, *height);
            rows_drawn.push(self.menu_rows_in_one_column());
            widths.push(self.menu_width());
            let renderer = self.app.view.renderer.as_ref().unwrap();
            renderer.sidebar_plus_rect() == drawn
                && self.menu_over_the_plus(plus) != OverlayHit::Outside
        });
        assert!(found.is_some(), "no height puts the menu over the plus");
        rows_drawn.dedup();
        assert_eq!(rows_drawn, [2, 0], "both rows, then none");
        widths.dedup();
        assert_eq!(widths.len(), 1, "one width: {widths:?}");
        plus
    }

    /// How wide the menu's box is, in pixels, along its top: it hangs
    /// from the plus's left edge.
    fn menu_width(&self) -> usize {
        let renderer = self.app.view.renderer.as_ref().unwrap();
        let x = renderer.sidebar_plus_rect().expect("the plus is drawn").x + 0.5;
        let on = |x: f32, y: f32| renderer.overlay_hit(x, y) != OverlayHit::Outside;
        let pixels = 0..self.app.view.screen.width.max(self.app.view.screen.height);
        let mut pixels = pixels.map(|n| num::f32_from_u32(n) + 0.5);
        let top = pixels
            .clone()
            .find(|y| on(x, *y))
            .expect("the menu is drawn");
        pixels
            .position(|dx| !on(x + dx, top))
            .expect("the menu ends")
    }

    /// How many of the menu's rows are drawn, seeing that they are in
    /// one column: the second, if drawn, below the first.
    fn menu_rows_in_one_column(&self) -> usize {
        let renderer = self.app.view.renderer.as_ref().unwrap();
        let rows = [0, 1].map(|row| renderer.overlay_row_center(row));
        if let [Some(first), Some(second)] = rows {
            let below = (first.0 - second.0).abs() < 0.5 && second.1 > first.1;
            assert!(below, "one column: {rows:?}");
        }
        rows.iter().flatten().count()
    }
}

/// In a window so short that the menu is pushed up over the plus (its
/// rows are cut by then: the overlay keeps a row free above and
/// below it), a press on the plus still closes the menu, and picks
/// nothing. The menu keeps one column as it is cut, and Down still
/// goes to the second row, drawn or not. Fails on a press on the plus
/// that the menu's panel takes first, and on a menu flowed into two
/// columns.
#[test]
fn in_a_short_window_the_plus_still_toggles_its_menu() {
    let Some(mut t) = TestApp::new() else { return };
    let (x, y) = t.menu_pushed_over_the_plus();
    t.click(x, y);
    assert!(!t.plus_menu_open(), "the plus closed its menu");
    assert_eq!(t.tabs(), 1, "and picked nothing");

    t.click(x, y);
    assert!(t.plus_menu_open(), "and opens it again");
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::Enter);
    assert_eq!(t.app.term.mux.groups().len(), 2, "Down went to New group");
}

/// A window too short to draw the plus closes its menu: there is
/// nothing to hang it from. Fails on a menu left hanging from where
/// the plus was.
#[test]
fn a_window_too_short_for_the_plus_closes_its_menu() {
    let Some(mut t) = TestApp::new() else { return };
    t.click_plus();
    let width = t.app.view.screen.width;
    t.app.handle_resize(width, 100);
    let renderer = t.app.view.renderer.as_ref().unwrap();
    assert_eq!(renderer.sidebar_plus_rect(), None, "no plus is drawn");
    assert!(!t.plus_menu_open());
    assert_eq!(renderer.overlay_selected(), None, "no menu is drawn");
}

/// A config saved with the sidebar hidden closes the plus's menu:
/// there is no plus left to hang it from. Shown again, the plus is
/// unlit and nothing is open. The pointer waits in a pane, so only
/// the menu could light the plus. Fails on a menu left drawn where
/// the plus was.
#[test]
fn a_saved_config_that_hides_the_sidebar_closes_the_menu() {
    let scratch = Scratch::new("plus-hidden");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.click_plus();
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    assert!(t.plus_menu_open());
    t.save_config(&scratch, "visible = true", "visible = false");
    let renderer = t.app.view.renderer.as_ref().unwrap();
    assert_eq!(renderer.sidebar_plus_rect(), None, "no plus is drawn");
    assert!(!t.plus_menu_open());
    assert_eq!(renderer.overlay_selected(), None, "no menu is drawn");
    t.save_config(&scratch, "visible = false", "visible = true");
    assert!(!t.plus_menu_open());
    assert!(!t.plus_lit(), "the plus is back unlit");
}

/// A divider held, its release lost, then a press on the plus: the
/// press does not let go of the divider, but the menu is modal, so
/// the next move lets go of it where it was (as for the palette), and
/// the release picks nothing from the menu. Fails on a divider that
/// goes on following the pointer under the menu.
#[test]
fn a_held_divider_moves_no_more_once_the_menu_opens() {
    let Some(mut t) = split_app() else { return };
    t.take_gap(0);
    let (x, y) = t.plus();
    t.move_to(x, y);
    let gap = t.gap(0);
    t.mouse_down();
    assert!(
        t.plus_menu_open() && t.held(),
        "the menu over a held divider"
    );
    t.move_to(x, y + 200.0);
    assert!(!t.held(), "let go at the next move");
    assert_eq!(t.gap(0), gap, "and moved no more");
    t.mouse_up();
    assert!(t.plus_menu_open(), "the release picked nothing");
    assert_eq!(t.tabs(), 1);
}
