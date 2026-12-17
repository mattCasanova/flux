//! The settings page as a tab: opening it, moving to and from it,
//! and what it keeps from the shell.

use winit::keyboard::NamedKey;

use crate::app::PopupState;
use crate::keys::Action;

use super::test_app::TestApp;

/// The settings page opens like a tab: listed in the sidebar after
/// the tabs, shown in place of the panes, and closed by the key that
/// closes a tab. The shell under it gets none of the keys.
#[test]
fn settings_open_as_a_tab_of_their_own() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    assert!(!t.app.term.settings_shown());
    t.act(Action::OpenSettings);
    assert!(t.app.term.settings_shown());
    let (entries, focused) = (
        t.drawn_entries(),
        t.app.sidebar.last_drawn.as_ref().unwrap().1,
    );
    assert_eq!(entries.len(), 3, "two tabs and the settings entry");
    assert_eq!(entries[2].title, "Settings");
    assert_eq!(focused, 2, "the settings entry is the one in front");

    // Typing goes nowhere near a shell.
    t.type_text("rm -rf");
    t.key(NamedKey::Enter);
    assert_eq!((t.written(0), t.written(1)), (String::new(), String::new()));

    clicks_go_to_a_tab_and_back_to_settings(&mut t);
    the_tab_keys_reach_settings(&mut t);
    the_close_key_closes_the_settings_tab(&mut t);
}

/// A click on a tab goes back to it and the settings entry stays; a
/// click on that entry brings the page back.
fn clicks_go_to_a_tab_and_back_to_settings(t: &mut TestApp) {
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert!(!t.app.term.settings_shown());
    assert_eq!(t.current_tab(), 0);
    assert_eq!(t.input(), "", "nothing was typed into its prompt");
    assert!(t.app.settings.is_some(), "still in the sidebar");
    // A click on its entry brings it back.
    let (x, y) = t.sidebar_entry(2);
    t.click(x, y);
    assert!(t.app.term.settings_shown());
}

/// It is a tab like the others: the tab keys reach it.
fn the_tab_keys_reach_settings(t: &mut TestApp) {
    t.act(Action::NextTab);
    assert_eq!(t.current_tab(), 0, "past the last tab, round to the first");
    t.act(Action::PrevTab);
    assert!(t.app.term.settings_shown(), "and back onto Settings");
}

/// The close key closes the page's tab, and no shell's.
fn the_close_key_closes_the_settings_tab(t: &mut TestApp) {
    t.act(Action::ClosePane);
    assert!(t.app.settings.is_none());
    assert!(!t.app.term.settings_shown());
    assert_eq!(t.tabs(), 2);
    let entries = t.drawn_entries();
    assert_eq!(entries.len(), 2);
}

/// The settings page is not a shell: it is left out of what is saved
/// for the next launch, and when the last shell goes the window's
/// work is done even with the page still open.
#[test]
fn the_settings_tab_is_not_a_shell() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::OpenSettings);
    let layout = t.app.term.mux.layout().expect("two shells to save");
    assert_eq!(layout.tabs.len(), 2, "the page is not saved");
    assert_eq!(
        layout.current_tab, 1,
        "the shell before the page is in front"
    );

    // Pane actions have nothing to act on.
    t.act(Action::SplitRight);
    t.act(Action::ZoomPane);
    assert_eq!(t.tabs(), 3);
    assert!(t.app.term.settings_shown());
    assert!(!t.notice(), "and say nothing: {:?}", t.notice_text());

    // Close both shells: the app is done, page or no page.
    let (x, y) = t.sidebar_close(0);
    t.move_to(x, y);
    t.click(x, y);
    assert!(!t.app.quitting);
    let (x, y) = t.sidebar_close(0);
    t.move_to(x, y);
    t.click(x, y);
    assert!(t.app.quitting, "no shell is left");
}

/// Escape and the tab keys step back to the panes; a new tab takes
/// the page's place on screen.
#[test]
fn the_settings_page_steps_aside_for_tabs_and_panes() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    t.key(NamedKey::Escape);
    assert!(!t.app.term.settings_shown() && t.app.settings.is_some());
    t.act(Action::OpenSettings);
    t.act(Action::NewTab);
    assert!(!t.app.term.settings_shown());
    assert_eq!(t.tabs(), 3, "the shell, Settings, and the new tab");
    t.type_text("ls");
    assert_eq!(t.input(), "ls", "the prompt has the keyboard again");
}

/// With the page in front, the prompt's own actions have nothing to
/// act on, however they are asked for: palette, menu or key.
#[test]
fn nothing_reaches_the_prompt_under_the_settings_page() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("hello");
    t.act(Action::OpenSettings);
    // As the palette runs a picked row, and as the menu runs an
    // item with no key.
    for action in [
        Action::Undo,
        Action::Paste,
        Action::ScrollPageUp,
        Action::PrevBlock,
    ] {
        assert!(t.app.run_action(action), "{action:?} was taken by the page");
    }
    t.act(Action::Undo);
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "hello", "the prompt was not touched");
    assert_eq!(t.written(0), "");
}

/// With the page in front, an action of each category that acts on
/// a pane or the prompt has nothing to act on: each is taken, the
/// page stays in front, no pane is made, and nothing opens or is
/// said over it.
#[test]
fn the_page_stays_in_front_of_every_category_it_takes() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    let tabs = t.tabs();
    for action in [
        Action::SplitRight,
        Action::SplitDown,
        Action::ZoomPane,
        Action::FocusPaneLeft,
        Action::NextBlock,
        Action::CopyBlockOutput,
        Action::ClearPane,
        Action::Find,
        Action::ScrollLineDown,
    ] {
        assert!(t.app.run_action(action), "{action:?} was taken by the page");
        assert!(t.app.term.settings_shown(), "{action:?} left the page");
        assert_eq!(t.tabs(), tabs, "{action:?} changed the tabs");
        assert_eq!(t.shells.lock().unwrap().len(), 1, "{action:?} made a pane");
        assert!(
            matches!(t.app.overlays.popup, PopupState::Hidden),
            "{action:?}"
        );
        assert!(!t.notice(), "{action:?} said something");
    }
}

/// Opening the page puts away what belonged to the pane: the find
/// bar would otherwise sit over it.
#[test]
fn opening_settings_closes_the_find_bar() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::Find);
    assert!(matches!(t.app.overlays.popup, PopupState::Search));
    t.act(Action::OpenSettings);
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    assert!(t.app.term.settings_shown());
}

/// The settings entry in the sidebar has a close button like a
/// tab's, the wheel scrolls the page and not the pane under it, and
/// a click on the page is not also a click on that pane.
#[test]
fn the_settings_entry_closes_and_the_page_keeps_the_mouse() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SplitRight);
    t.act(Action::OpenSettings);
    let focused = t.app.term.mux.tabs[0].focus;

    // A press on the page: taken, and its release swallowed.
    let (x, y) = t.settings_section(0);
    t.move_to(x + 400.0, y + 300.0);
    t.mouse_down();
    assert!(
        t.app.mouse.swallow_release,
        "the release will not reach a pane"
    );
    t.mouse_up();
    assert_eq!(t.app.term.mux.tabs[0].focus, focused, "no pane was clicked");

    // The wheel over the page scrolls it (when its rows do not all
    // fit), and nothing reaches the pane.
    let first = t.app.settings.as_ref().unwrap().first_row;
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -3.0));
    assert!(t.app.settings.as_ref().unwrap().first_row >= first);
    assert_eq!(t.written(0), "");

    // Its close button.
    let (x, y) = t.sidebar_close(1);
    t.move_to(x, y);
    t.mouse_down();
    t.mouse_up();
    assert!(t.app.settings.is_none(), "the page is closed");
    assert_eq!(t.tabs(), 1, "and no tab was");
}

/// Escape on the settings page goes back to the tab it was opened
/// from, and that is the tab a saved session calls current.
#[test]
fn escape_on_settings_goes_back_where_it_was_opened_from() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::NewTab);
    t.act(Action::Group1);
    assert_eq!(t.current_tab(), 0);
    t.act(Action::OpenSettings);
    assert_eq!(
        t.app.term.mux.layout().unwrap().current_tab,
        0,
        "saved now, the first tab comes back in front"
    );
    t.key(NamedKey::Escape);
    assert_eq!(
        t.current_tab(),
        0,
        "not the tab that stands before the page"
    );
}

/// A new tab opened from the settings page starts in the folder of
/// the shell the page was opened from, and text being typed into the
/// page is kept first.
#[test]
fn a_new_tab_from_settings_takes_the_shells_folder() {
    use flux_renderer::RowPart;
    let Some(mut t) = TestApp::new() else { return };
    let folder = std::env::temp_dir();
    t.cd(0, &folder);
    t.act(Action::OpenSettings);
    let before = t.app.prefs.config.font.family.clone();
    t.click_setting(1, RowPart::Control);
    t.rub_out(before.chars().count());
    t.type_text("Monaco");
    t.act(Action::NewTab);
    assert_eq!(
        t.app.prefs.config.font.family, "Monaco",
        "the typing was kept"
    );
    assert!(t.app.settings.as_ref().unwrap().typing.is_none());
    assert_eq!(t.started_in(1).as_deref(), Some(folder.as_path()));
}

/// Closing the shell tab in front never lands on the settings page.
#[test]
fn closing_a_shell_tab_does_not_bring_settings_forward() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::OpenSettings);
    t.act(Action::Group2);
    assert_eq!(t.current_tab(), 1);
    t.act(Action::CloseTab);
    assert_eq!(t.current_tab(), 0);
    assert!(!t.app.term.settings_shown());
    assert!(t.app.settings.is_some(), "its tab is still there");
}

/// Coming onto the settings page by the tab keys puts a completion
/// menu away, as opening it by its own key does.
#[test]
fn arriving_on_settings_by_any_road_puts_the_menu_away() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    t.key(NamedKey::Escape);
    t.type_text("cd ");
    t.key(NamedKey::Tab);
    if !matches!(t.app.overlays.popup, PopupState::Autocomplete) {
        // Nothing to complete in this folder: nothing to check.
        return;
    }
    t.act(Action::NextTab);
    assert!(t.app.term.settings_shown());
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
}
