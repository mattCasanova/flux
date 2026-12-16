//! The completion menu's list: one longer than the menu scrolls,
//! under the arrows, Tab and the wheel; and whether names that start
//! with a dot are on it.

use winit::event::MouseScrollDelta;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::PopupState;

use super::completion::shell_in_folders;
use super::scratch::{SHIPPED_CONFIG, Scratch};
use super::shared::{fill_scrollback, offset};
use super::test_app::TestApp;

/// The menu's first entry, the entry stood on, and how many rows are
/// drawn.
fn list(t: &TestApp) -> (usize, usize, usize) {
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let (_, _, rows) = renderer.autocomplete_rows().expect("the menu");
    (
        t.app.typing.menu_first,
        t.app.typing.autocomplete.selected_index(),
        rows,
    )
}

/// Thirty folders on offer in a menu of twelve rows.
fn menu_of_thirty(t: &mut TestApp, name: &str) -> std::path::PathBuf {
    let dir = shell_in_folders(t, name, 30);
    t.type_text("cd e");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    assert_eq!(list(t), (0, 0, 12), "twelve rows of thirty");
    dir
}

/// Down past the last row drawn brings the next entry in; Up at the
/// first row drawn brings the one before back. The arrows stop at
/// both ends of the list, which used to end at the twelfth entry.
#[test]
fn the_arrows_scroll_a_list_longer_than_the_menu() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = menu_of_thirty(&mut t, "scroll-arrows");
    for _ in 0..11 {
        t.key(NamedKey::ArrowDown);
    }
    assert_eq!(list(&t), (0, 11, 12), "the last row drawn");
    t.key(NamedKey::ArrowDown);
    assert_eq!(list(&t), (1, 12, 12), "the thirteenth, scrolled into view");
    for _ in 0..40 {
        t.key(NamedKey::ArrowDown);
    }
    assert_eq!(list(&t), (18, 29, 12), "stops at the last entry");
    // Up moves within the rows drawn before it scrolls.
    for _ in 0..11 {
        t.key(NamedKey::ArrowUp);
    }
    assert_eq!(list(&t), (18, 18, 12), "the first row drawn");
    t.key(NamedKey::ArrowUp);
    assert_eq!(list(&t), (17, 17, 12));
    // A click takes the entry drawn on the row, not the row's number.
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let (rows, row_h, _) = renderer.autocomplete_rows().unwrap();
    t.click(f64::from(rows.x + 30.0), f64::from(rows.y + row_h * 2.5));
    assert_eq!(t.input(), "cd entry19/", "the third row drawn");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Tab goes round: from the last entry to the first and, with Shift,
/// from the first to the last, the list scrolling to show it.
#[test]
fn tab_wraps_round_a_list_longer_than_the_menu() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = menu_of_thirty(&mut t, "scroll-tab");
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Tab));
    assert_eq!(list(&t), (18, 29, 12), "back from the first to the last");
    t.key(NamedKey::Tab);
    assert_eq!(list(&t), (0, 0, 12), "on from the last to the first");
    for _ in 0..13 {
        t.key(NamedKey::Tab);
    }
    assert_eq!(list(&t), (2, 13, 12));
    t.key(NamedKey::Enter);
    assert_eq!(t.input(), "cd entry13/");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The wheel over the menu scrolls the menu, the entry stood on kept
/// among the rows drawn, and not the pane under it. Off the menu it
/// scrolls the pane, as ever.
#[test]
fn the_wheel_over_the_menu_scrolls_the_menu_and_not_the_pane() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    let dir = menu_of_thirty(&mut t, "scroll-wheel");
    let wheel = |t: &mut TestApp, lines: f32| {
        t.app
            .on_mouse_wheel(MouseScrollDelta::LineDelta(0.0, lines));
    };
    let card = t
        .app
        .view
        .renderer
        .as_ref()
        .unwrap()
        .autocomplete_rect()
        .unwrap();
    t.move_to(
        f64::from(card.x + card.width * 0.5),
        f64::from(card.y + card.height * 0.5),
    );
    wheel(&mut t, -3.0);
    assert_eq!(list(&t), (3, 3, 12), "three entries on");
    assert_eq!(offset(&t), 0, "the pane under the menu stayed put");
    wheel(&mut t, 1.0);
    assert_eq!(list(&t), (2, 3, 12), "one back; the choice is still drawn");
    wheel(&mut t, -99.0);
    assert_eq!(list(&t), (18, 18, 12), "no further than the last entries");
    wheel(&mut t, 99.0);
    assert_eq!(list(&t), (0, 11, 12), "nor than the first");
    assert_eq!(offset(&t), 0);
    // A click after the wheel takes the entry drawn on the row.
    wheel(&mut t, -5.0);
    let (rows, row_h, _) = t
        .app
        .view
        .renderer
        .as_ref()
        .unwrap()
        .autocomplete_rows()
        .unwrap();
    t.click(f64::from(rows.x + 30.0), f64::from(rows.y + row_h * 0.5));
    assert_eq!(t.input(), "cd entry05/");

    // Off the menu the wheel is the pane's, and the menu's list
    // does not move.
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    t.type_text("cd e");
    t.key(NamedKey::Tab);
    let card = t
        .app
        .view
        .renderer
        .as_ref()
        .unwrap()
        .autocomplete_rect()
        .unwrap();
    let pane = t.app.term.mux.focused_pane().unwrap().viewport;
    assert!(card.y > pane.y + 20.0, "room over the menu to point at");
    t.move_to(f64::from(card.x), f64::from(pane.y + 10.0));
    wheel(&mut t, 3.0);
    assert_eq!(offset(&t), 3);
    assert_eq!(list(&t).0, 0, "the menu's list stayed put");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A folder with one plain folder and one whose name starts with a
/// dot; the first shell says it is there.
fn shell_beside_a_hidden_folder(t: &mut TestApp, name: &str) -> std::path::PathBuf {
    let dir = shell_in_folders(t, name, 0);
    for folder in ["plain", ".hid"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    dir
}

/// Names that start with a dot are offered as shipped, after the
/// others; with `[completion] show_hidden` off they are not, until a
/// dot is typed.
#[test]
fn hidden_names_are_offered_unless_the_setting_says_not() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = shell_beside_a_hidden_folder(&mut t, "hidden");
    assert!(t.app.prefs.config.completion.show_hidden, "as shipped");
    t.type_text("cd ");
    t.key(NamedKey::Tab);
    assert_eq!(list(&t), (0, 0, 2), "both, in a menu");
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::Enter);
    assert_eq!(t.input(), "cd .hid/", "the hidden one is last");

    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    t.app.prefs.config.completion.show_hidden = false;
    t.type_text("cd ");
    t.key(NamedKey::Tab);
    assert_eq!(t.input(), "cd plain/", "the only one offered");
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    t.type_text("cd .");
    t.key(NamedKey::Tab);
    assert_eq!(t.input(), "cd .hid/", "a dot asks for it all the same");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `[completion] show_hidden` saved in the config file is followed
/// by the next Tab in the open window.
#[test]
fn saving_the_hidden_names_switch_is_followed_at_the_next_tab() {
    let scratch = Scratch::new("live-hidden");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let dir = shell_beside_a_hidden_folder(&mut t, "live-hidden");
    assert!(SHIPPED_CONFIG.contains("show_hidden = true"));
    std::fs::write(
        scratch.dir().join("config.toml"),
        SHIPPED_CONFIG.replacen("show_hidden = true", "show_hidden = false", 1),
    )
    .unwrap();
    t.look();
    assert!(!t.app.prefs.config.completion.show_hidden);
    assert_eq!(t.notice_text(), "config applied");
    t.type_text("cd ");
    t.key(NamedKey::Tab);
    assert_eq!(t.input(), "cd plain/");
    std::fs::remove_dir_all(&dir).unwrap();
}
