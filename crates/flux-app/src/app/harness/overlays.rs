//! Overlays are modal: the cheat sheet and the palette, by key and by
//! mouse.

use winit::event::{ElementState, MouseButton};
use winit::keyboard::NamedKey;

use crate::app::PopupState;
use crate::keys::Action;

use super::scratch::Scratch;
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

#[test]
fn the_cheat_sheet_takes_every_key_until_it_is_closed() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::ShowShortcuts);
    assert!(t.overlay());

    t.type_text("rm -rf");
    t.key(NamedKey::Enter);
    t.act(Action::NewTab);
    t.act(Action::SplitRight);
    assert_eq!(t.input(), "", "nothing typed into the input box");
    assert_eq!(t.written(0), "", "nothing sent to the shell");
    assert_eq!((t.tabs(), t.panes()), (1, 1), "no shortcut ran behind it");
    assert!(t.overlay(), "still open");

    t.key(NamedKey::Escape);
    assert!(!t.overlay());
    t.type_text("ok");
    assert_eq!(t.input(), "ok");
}

#[test]
fn the_same_chord_closes_an_overlay_and_the_other_switches() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::ShowShortcuts);
    t.act(Action::ShowShortcuts);
    assert!(!t.overlay(), "pressed again: closed");

    t.act(Action::ShowShortcuts);
    t.act(Action::CommandPalette);
    assert!(
        matches!(t.app.overlays.popup, PopupState::Palette),
        "switched"
    );
    t.act(Action::CommandPalette);
    assert!(!t.overlay());
}

#[test]
fn the_palette_runs_the_picked_action_and_closes() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    t.type_text("new tab");
    assert_eq!(t.app.overlays.palette.query, "new tab");
    assert_eq!(t.input(), "", "the query is not the input box");

    t.key(NamedKey::Enter);
    assert!(!t.overlay());
    assert_eq!(t.tabs(), 2);
}

#[test]
fn the_palette_steps_backspaces_and_survives_no_match() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    t.type_text("split");
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.app.overlays.palette.picked(), Some(Action::SplitRight));
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.app.overlays.palette.picked(), Some(Action::SplitDown));

    t.type_text("zzz");
    t.key(NamedKey::Enter);
    assert!(!t.overlay(), "Enter with no match just closes");
    assert_eq!(t.panes(), 1);

    t.act(Action::CommandPalette);
    assert_eq!(t.app.overlays.palette.query, "", "reopens empty");
    t.type_text("ab");
    t.key(NamedKey::Backspace);
    assert_eq!(t.app.overlays.palette.query, "a");
}

/// Inside a full-screen program the input box is not in play, so the
/// palette must not offer what only works at the prompt.
#[test]
fn the_palette_hides_prompt_only_actions_while_a_program_runs() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.act(Action::CommandPalette);
    t.type_text("undo");
    assert_eq!(t.app.overlays.palette.picked(), None);
    t.key(NamedKey::Escape);

    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    t.act(Action::CommandPalette);
    t.type_text("undo");
    assert_eq!(t.app.overlays.palette.picked(), Some(Action::Undo));
}

#[test]
fn opening_an_overlay_closes_the_search_bar() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::Find);
    assert!(matches!(t.app.overlays.popup, PopupState::Search));
    t.type_text("needle");
    assert_eq!(t.app.overlays.search.query, "needle");
    assert_eq!(t.input(), "", "search text is not the input box");

    t.act(Action::ShowShortcuts);
    assert!(matches!(t.app.overlays.popup, PopupState::Shortcuts));
    t.key(NamedKey::Escape);
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
}

impl TestApp {
    /// The middle of row `index` of the overlay on screen.
    pub(super) fn overlay_row(&self, index: usize) -> (f64, f64) {
        let (x, y) = self
            .app
            .view
            .renderer
            .as_ref()
            .unwrap()
            .overlay_row_center(index)
            .unwrap_or_else(|| panic!("the overlay shows no row {index}"));
        (f64::from(x), f64::from(y))
    }
}

/// A click on a palette row runs that row's action, as Enter on it
/// would, and its release does not land on what was behind.
#[test]
fn a_click_on_a_palette_row_runs_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    let wanted = t.app.overlays.palette.results()[3];
    assert_ne!(
        Some(wanted),
        t.app.overlays.palette.picked(),
        "not the selected row"
    );
    // Something whose effect shows: pick the row that opens a tab.
    t.type_text("new tab");
    assert_eq!(t.app.overlays.palette.picked(), Some(Action::NewTab));
    let tabs = t.tabs();
    let (x, y) = t.overlay_row(0);
    t.click(x, y);
    assert!(!t.overlay(), "the click closed the palette");
    assert_eq!(t.tabs(), tabs + 1, "and ran the row's action");
    assert!(!t.app.mouse.swallow_release, "the release was consumed");
}

/// A click picks the row under the pointer, not the selected one.
#[test]
fn a_click_picks_the_row_under_the_pointer_not_the_selected_one() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    t.type_text("tab");
    let results = t.app.overlays.palette.results();
    assert!(results.len() >= 3, "several rows match");
    let third = results[2];
    assert_eq!(t.app.overlays.palette.selected, 0);
    let (x, y) = t.overlay_row(2);
    t.move_to(x, y);
    assert_eq!(
        t.app.overlays.palette.selected, 0,
        "hovering does not move the selection"
    );
    assert!(t.overlay());
    t.mouse_down();
    assert_eq!(t.app.overlays.palette.picked(), Some(third));
    assert!(!t.overlay());
}

/// A click on the panel but on no row leaves the overlay open; a
/// click outside the panel closes it.
#[test]
fn a_click_on_the_panel_itself_keeps_it_open() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    let (x, row_y) = t.overlay_row(0);
    // Two rows up from the first result: the search line.
    let (_, next_y) = t.overlay_row(1);
    t.click(x, row_y - 2.0 * (next_y - row_y));
    assert!(t.overlay(), "a click on the search line closed the palette");
    let tabs = t.tabs();
    t.click(2.0, f64::from(t.app.view.screen.height) - 2.0);
    assert!(!t.overlay(), "a click outside did not close it");
    assert_eq!(t.tabs(), tabs);
}

/// A click on a theme in the picker keeps it, as Enter would.
#[test]
fn a_click_on_a_theme_keeps_it() {
    let scratch = Scratch::new("picker-click");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::PickTheme);
    let wanted = t.app.overlays.theme_picker.results()[4].name.clone();
    let (x, y) = t.overlay_row(4);
    t.click(x, y);
    assert!(!t.picker_open());
    assert_eq!(
        t.app.prefs.config.theme.name.as_deref(),
        Some(wanted.as_str())
    );
    assert!(
        TestApp::config_text(&scratch).contains(&format!("name = \"{wanted}\"")),
        "the choice was written to the config"
    );
}

impl TestApp {
    fn hovered_row(&self) -> Option<usize> {
        self.app.view.renderer.as_ref().unwrap().overlay_hover()
    }

    /// A right press and its release at (x, y).
    pub(super) fn right_click(&mut self, x: f64, y: f64) {
        self.move_to(x, y);
        self.app
            .on_mouse_button(ElementState::Pressed, MouseButton::Right);
        self.app
            .on_mouse_button(ElementState::Released, MouseButton::Right);
    }
}

/// In a list scrolled to its end, a click still picks the row under
/// the pointer: rows on screen are counted from the first one shown.
#[test]
fn a_click_in_a_scrolled_palette_picks_the_row_under_the_pointer() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    let results = t.app.overlays.palette.results();
    for _ in 0..10 {
        t.key(NamedKey::PageDown);
    }
    let last = results.len() - 1;
    assert_eq!(
        t.app.overlays.palette.selected, last,
        "at the end of the list"
    );
    let shown_selected = t
        .app
        .view
        .renderer
        .as_ref()
        .unwrap()
        .overlay_selected()
        .unwrap();
    assert!(
        shown_selected < last,
        "the list is scrolled: not all of it fits"
    );
    // The row two above the selected one. The click runs it, and
    // it may be the one that opens the config file: that must not
    // reach the desktop.
    let opened = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = opened.clone();
    t.app.desktop.open_file = std::sync::Arc::new(move |path| {
        seen.lock().unwrap().push(path.to_path_buf());
        Ok(())
    });
    let wanted = results[last - 2];
    let (x, y) = t.overlay_row(shown_selected - 2);
    t.move_to(x, y);
    t.mouse_down();
    assert_eq!(t.app.overlays.palette.picked(), Some(wanted));
    assert_eq!(
        opened.lock().unwrap().len(),
        usize::from(wanted == Action::OpenConfig),
        "only the action for it opens a file"
    );
}

/// The pointer marks the row it is over, and stops marking it when
/// it moves off the rows or out of the window.
#[test]
fn the_pointer_marks_the_palette_row_it_is_over() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    assert_eq!(t.hovered_row(), None);
    let (x, y) = t.overlay_row(3);
    t.move_to(x, y);
    assert_eq!(t.hovered_row(), Some(3));
    // Typing changes the rows; the pointer has not moved and is
    // still over the fourth, if there is one.
    t.type_text("tab");
    assert_eq!(t.hovered_row(), Some(3));
    t.type_text("zzzz");
    assert_eq!(t.hovered_row(), None, "no rows are left under the pointer");
    t.key(NamedKey::Backspace);
    t.app.overlays.palette = crate::palette::Palette::default();
    t.app.refresh_overlay();
    assert_eq!(t.hovered_row(), Some(3));
    t.app.on_cursor_left();
    assert_eq!(t.hovered_row(), None);
}

impl TestApp {
    /// Its clock held still, click "Change theme" in the palette: the
    /// picker opens with one of its rows under the pointer. Where the
    /// pointer is.
    fn picker_opened_by_a_click(&mut self) -> (f64, f64) {
        self.stop_clock();
        self.act(Action::CommandPalette);
        self.type_text("e");
        let row = self
            .app
            .overlays
            .palette
            .results()
            .iter()
            .position(|action| *action == Action::PickTheme)
            .expect("\"e\" matches Change theme");
        let (x, y) = self.overlay_row(row);
        self.click(x, y);
        assert!(self.picker_open(), "the first click opened the picker");
        (x, y)
    }
}

/// Double-clicking "Change theme" in the palette opens the picker and
/// stops there: the second click does not keep whichever theme the
/// picker put under the pointer. Once the pointer moves, clicks count.
#[test]
fn a_double_click_on_change_theme_does_not_also_pick_a_theme() {
    let scratch = Scratch::new("picker-double-click");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = TestApp::config_text(&scratch);
    let (x, y) = t.picker_opened_by_a_click();
    t.click(x, y);
    assert!(t.picker_open(), "the second click did nothing");
    assert_eq!(TestApp::config_text(&scratch), before);

    // A deliberate click after moving does pick.
    let (x, y) = t.overlay_row(1);
    t.move_to(x + 40.0, y);
    t.click(x + 40.0, y);
    assert!(!t.picker_open());
    assert_ne!(TestApp::config_text(&scratch), before);
}

/// Only the left button picks a row. The others do nothing on the
/// panel, and still close the overlay outside it.
#[test]
fn a_right_click_on_a_palette_row_runs_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    t.type_text("new tab");
    let tabs = t.tabs();
    let (x, y) = t.overlay_row(0);
    t.right_click(x, y);
    assert!(t.overlay(), "the palette is still open");
    assert_eq!(t.tabs(), tabs);
    assert!(!t.app.mouse.swallow_release, "the release was consumed");
    t.right_click(2.0, f64::from(t.app.view.screen.height) - 2.0);
    assert!(!t.overlay());
}

/// Once a double-click's time has passed, a press on the picker's
/// row under a pointer that never moved (no move comes to drop the
/// aged guard) is a new click: it keeps that theme. Fails on an
/// overlay's rows that ask a guard with no age.
#[test]
fn past_a_double_click_a_press_on_the_picker_under_a_still_pointer_picks() {
    let scratch = Scratch::new("picker-past-double-click");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = TestApp::config_text(&scratch);
    t.picker_opened_by_a_click();
    t.past_a_double_click();
    t.press_here();
    assert!(!t.picker_open(), "the click picked");
    assert_ne!(TestApp::config_text(&scratch), before, "and kept the theme");
}
