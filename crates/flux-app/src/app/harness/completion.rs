//! The completion menu: Tab, picking, its card, and how it fits on
//! screen.

use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::PopupState;
use crate::keys::Action;

use super::test_app::{PROMPT, TestApp};

/// Tab completes a path against the shell's working directory: one
/// match completes inline, several open a menu that Tab cycles and
/// Enter fills in — without running the command.
#[test]
fn tab_completes_paths_and_enter_picks_from_the_menu_without_submitting() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = std::env::temp_dir().join(format!("flux-harness-{}", std::process::id()));
    for name in ["alpha", "albatross", "beta"] {
        std::fs::create_dir_all(dir.join(name)).unwrap();
    }
    // The shell reports its directory (OSC 7).
    t.feed(
        0,
        format!("\x1b]7;file://localhost{}\x1b\\", dir.display()).as_bytes(),
    );

    one_match_is_completed_in_place(&mut t);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    enter_fills_in_the_pick_from_the_menu_and_runs_nothing(&mut t);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    escape_closes_the_menu_and_leaves_the_text_alone(&mut t);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// One match: completed in place, no menu.
fn one_match_is_completed_in_place(t: &mut TestApp) {
    t.type_text("cd b");
    t.key(NamedKey::Tab);
    assert_eq!(t.input(), "cd beta/");
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
}

/// Two matches: a menu. Enter fills in the pick and does not run it.
fn enter_fills_in_the_pick_from_the_menu_and_runs_nothing(t: &mut TestApp) {
    t.type_text("cd al");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    t.key(NamedKey::Tab);
    t.key(NamedKey::Enter);
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    let filled = t.input();
    assert!(
        filled == "cd alpha/" || filled == "cd albatross/",
        "{filled:?}"
    );
    assert!(
        !t.written(0).contains('\r'),
        "picking from the menu ran nothing"
    );
}

/// Escape closes a menu and leaves the text alone.
fn escape_closes_the_menu_and_leaves_the_text_alone(t: &mut TestApp) {
    t.type_text("cd al");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    let before = t.written(0);
    t.key(NamedKey::Escape);
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    assert_eq!(t.input(), "cd al");
    assert_eq!(t.written(0), before, "that Escape was the menu's");
}

/// The completion menu is a card of rows, each a name and its kind,
/// with a second card beside it that says more about the row stood
/// on. A click on a row fills that name in.
#[test]
fn the_completion_menu_says_more_about_the_entry_stood_on() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = std::env::temp_dir().join(format!("flux-harness-menu-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(dir.join("alpha/inner")).unwrap();
    std::fs::write(dir.join("alpha/one.rs"), "x").unwrap();
    std::fs::write(dir.join("alps.txt"), vec![b'x'; 2_500]).unwrap();
    t.feed(
        0,
        format!("\x1b]7;file://localhost{}\x1b\\", dir.display()).as_bytes(),
    );
    t.type_text("cat al");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));

    let (rows, row_h) = the_menu_has_a_card_for_the_row_stood_on(&mut t);
    // A click on the first row fills it in and closes the menu; the
    // command is not run.
    t.click(
        f64::from(rows.x + rows.width * 0.5),
        f64::from(rows.y + row_h * 0.5),
    );
    assert_eq!(t.input(), "cat alpha/");
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    assert!(!t.written(0).contains('\r'));
    let renderer = t.app.view.renderer.as_ref().unwrap();
    assert_eq!(renderer.autocomplete_rows(), None);
    assert_eq!(renderer.autocomplete_detail_rect(), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What the card beside the completion menu says.
fn menu_card(t: &TestApp) -> flux_renderer::MenuDetail {
    t.app.typing.menu_detail.clone().unwrap().1
}

/// The menu of two names stands above the input bar inside its pane,
/// with a card beside it for the row stood on; Down moves the card
/// to the next row. Returns the menu's rows and the height of one.
fn the_menu_has_a_card_for_the_row_stood_on(t: &mut TestApp) -> (flux_types::Rect, f32) {
    assert_eq!(menu_card(t).path, "alpha/");
    assert_eq!(menu_card(t).facts[0], "Directory · 2 items");
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let (rows, row_h, count) = renderer.autocomplete_rows().unwrap();
    assert_eq!(count, 2);
    let card = renderer.autocomplete_detail_rect().expect("the card");
    assert!(card.x >= rows.x + rows.width, "beside the menu");
    // The menu stands above the input bar, inside its pane.
    let pane = t.app.term.mux.focused_pane().unwrap().viewport;
    assert!(rows.x >= pane.x && rows.x + rows.width <= pane.x + pane.width);
    assert!(rows.y + rows.height <= pane.y + pane.height);

    t.key(NamedKey::ArrowDown);
    assert_eq!(menu_card(t).path, "alps.txt");
    assert_eq!(menu_card(t).facts[0], "File · 2.5 KB");
    (rows, row_h)
}

/// A menu with more entries than fit above the cursor shows the ones
/// that fit, the one stood on among them. It never covers the line
/// being typed or runs off the top, at any interface size.
#[test]
fn the_completion_menu_shows_only_what_fits_above_the_cursor() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = shell_in_twelve_folders(&mut t, "fit");
    let check = |t: &mut TestApp, what: &str| {
        t.app.update_input_display();
        let pane = t.app.term.mux.focused_pane().unwrap().viewport;
        let bar = t.app.view.renderer.as_ref().unwrap().input_bar_measure();
        let cursor_row = pane.y + pane.height - bar.height(1) + bar.line_top(0);
        let renderer = t.app.view.renderer.as_ref().unwrap();
        let (card, _, count) = match (renderer.autocomplete_rect(), renderer.autocomplete_rows()) {
            (Some(card), Some((_, row_h, count))) => (card, row_h, count),
            other => panic!("{what}: no menu: {other:?}"),
        };
        assert!(card.y >= pane.y, "{what}: off the top: {card:?}");
        assert!(
            card.y + card.height <= cursor_row,
            "{what}: over the line being typed: {card:?} against {cursor_row}"
        );
        count
    };
    t.type_text("cd e");
    t.key(NamedKey::Tab);
    assert_eq!(check(&mut t, "roomy"), 12);

    t.app.handle_resize(1600, 600);
    let few = check(&mut t, "short window");
    assert!((1..12).contains(&few), "{few} rows");
    // Walking down past what is shown moves the list: the entry
    // stood on is always among the rows, and a click on a row takes
    // the entry drawn there.
    for _ in 0..few + 2 {
        t.key(NamedKey::ArrowDown);
    }
    assert_eq!(check(&mut t, "walked"), few);
    assert_eq!(t.app.typing.menu_first, 3);
    assert_eq!(
        t.app.typing.menu_detail.clone().unwrap().1.path,
        format!("entry{:02}/", few + 2)
    );
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let (rows, row_h, _) = renderer.autocomplete_rows().unwrap();
    t.click(f64::from(rows.x + 30.0), f64::from(rows.y + row_h * 0.5));
    assert_eq!(t.input(), "cd entry03/", "the first row shown");

    // The interface at its largest, in the same short window.
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    t.app.prefs.config.ui.font_size = 24.0;
    t.app.apply_ui_font();
    t.type_text("cd e");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    let large = check(&mut t, "largest interface");
    assert!(large >= 1 && large <= few);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With no word from the shell of the folder it is in (no OSC 7), a
/// path from the root is still completed. A relative one opens
/// nothing: Flux says why once for the pane, without what was
/// typed, and is quiet after.
#[test]
fn with_no_folder_from_the_shell_only_whole_paths_complete() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = std::env::temp_dir().join(format!("flux-harness-nocwd-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(dir.join("only")).unwrap();
    assert_eq!(t.app.term.terminal().unwrap().cwd(), None);

    t.type_text(&format!("cd {}/on", dir.display()));
    t.key(NamedKey::Tab);
    assert_eq!(t.input(), format!("cd {}/only/", dir.display()));
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));

    let ((), log) = flux_testlog::logged(|| {
        t.type_text("cd secretname");
        t.key(NamedKey::Tab);
        t.key(NamedKey::Tab);
        t.type_text("x");
        t.key(NamedKey::Tab);
    });
    assert_eq!(t.input(), "cd secretnamex", "nothing was filled in");
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    let said = flux_testlog::at(&log, log::Level::Warn);
    assert_eq!(said.len(), 1, "once for the pane: {said:?}");
    assert!(said[0].contains("which folder it is in"), "{said:?}");
    assert!(!said[0].contains("secretname"), "{said:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A new folder for one test, named for it, holding the folders
/// `entry00` to `entry11`; the first shell says it is there (OSC 7).
fn shell_in_twelve_folders(t: &mut TestApp, name: &str) -> std::path::PathBuf {
    shell_in_folders(t, name, 12)
}

/// A new folder for one test, named for it, holding `count` folders
/// from `entry00` on; the first shell says it is there (OSC 7).
pub(super) fn shell_in_folders(t: &mut TestApp, name: &str, count: usize) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flux-harness-{name}-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    for i in 0..count {
        std::fs::create_dir_all(dir.join(format!("entry{i:02}"))).unwrap();
    }
    t.feed(
        0,
        format!("\x1b]7;file://localhost{}\x1b\\", dir.display()).as_bytes(),
    );
    dir
}

/// The focused pane, the top and bottom of its cursor's row, and the
/// window's height.
fn cursor_row(t: &TestApp) -> (f32, f32, f32) {
    let pane = t.app.term.mux.focused_pane().unwrap().viewport;
    let cell = t.app.view.renderer.as_ref().unwrap().cell_metrics().height;
    let top = pane.y + pane.height - cell * 2.0;
    (
        top,
        top + cell,
        flux_types::num::f32_from_u32(t.app.view.screen.height),
    )
}

/// In the top pane of two, in a window too short for a row of the
/// menu above the line being typed, the menu stands below it: inside
/// the window, clear of the line, and a click on a row takes the
/// entry drawn there. (It used not to be drawn at all, and still to
/// take the keys.)
#[test]
fn the_completion_menu_stands_below_the_cursor_with_no_room_above() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = shell_in_twelve_folders(&mut t, "below");
    t.act(Action::SplitDown);
    t.feed(1, PROMPT);
    assert!(t.app.focus_pane_direction(0, -1), "to the top pane");
    t.app.handle_resize(1600, 380);
    t.type_text("cd e");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));

    let (row_top, row_bottom, window_bottom) = cursor_row(&t);
    let renderer = t.app.view.renderer.as_ref().unwrap();
    assert_eq!(
        renderer.autocomplete_fit(row_top - t.app.term.mux.focused_pane().unwrap().viewport.y),
        0,
        "no room above"
    );
    let card = renderer.autocomplete_rect().expect("a menu");
    let (rows, row_h, count) = renderer.autocomplete_rows().expect("its rows");
    assert!(card.y >= row_bottom, "over the line being typed: {card:?}");
    assert!(
        card.y + card.height <= window_bottom,
        "off the bottom: {card:?} in {window_bottom}"
    );
    assert!((1..12).contains(&count), "{count} rows");
    // Walking down past what is shown moves the list.
    for _ in 0..count {
        t.key(NamedKey::ArrowDown);
    }
    assert_eq!(t.app.typing.menu_first, 1);
    t.click(f64::from(rows.x + 30.0), f64::from(rows.y + row_h * 0.5));
    assert_eq!(t.input(), "cd entry01/", "the first row shown");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A window with no room for one row of the menu on either side of
/// the line being typed has no menu: Tab opens nothing, so no key is
/// taken by a menu that cannot be seen.
#[test]
fn a_window_with_no_room_for_a_row_has_no_completion_menu() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = shell_in_twelve_folders(&mut t, "no-room");
    t.app.handle_resize(1600, 150);
    let (row_top, row_bottom, window_bottom) = cursor_row(&t);
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let panes_top = t.app.term.mux.focused_pane().unwrap().viewport.y;
    assert_eq!(renderer.autocomplete_fit(row_top - panes_top), 0);
    assert_eq!(renderer.autocomplete_fit(window_bottom - row_bottom), 0);

    t.type_text("cd e");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    assert!(!t.app.typing.autocomplete.active());
    assert_eq!(
        t.app.view.renderer.as_ref().unwrap().autocomplete_rect(),
        None
    );
    // Enter is the input box's, not a menu's: the line is run.
    t.key(NamedKey::Enter);
    assert!(t.written(0).contains("cd e\r"), "{:?}", t.written(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The card beside the menu is looked up afresh each time the menu
/// opens, and stays clear of the sidebar.
#[test]
fn the_completion_card_is_fresh_and_clear_of_the_sidebar() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = std::env::temp_dir().join(format!("flux-harness-card-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a1"), vec![b'x'; 5_000]).unwrap();
    std::fs::write(dir.join("a2"), "x").unwrap();
    t.feed(
        0,
        format!("\x1b]7;file://localhost{}\x1b\\", dir.display()).as_bytes(),
    );
    let facts = |t: &TestApp| {
        t.app
            .typing
            .menu_detail
            .clone()
            .map(|(_, detail)| detail.facts)
    };
    t.type_text("cat a");
    t.key(NamedKey::Tab);
    assert_eq!(facts(&t).unwrap()[0], "File · 5.0 KB");
    t.key(NamedKey::Escape);
    assert_eq!(facts(&t), None, "forgotten when the menu goes");
    std::fs::write(dir.join("a1"), vec![b'x'; 90_000]).unwrap();
    t.key(NamedKey::Tab);
    assert_eq!(facts(&t).unwrap()[0], "File · 90 KB");
    t.key(NamedKey::Escape);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));

    // The cursor far to the right in a narrow window: the card goes
    // left of the menu, and not under the sidebar.
    t.app.handle_resize(1300, 1000);
    t.type_text(&format!("cat {}a", " ".repeat(28)));
    t.key(NamedKey::Tab);
    let pane = t.app.term.mux.focused_pane().unwrap().viewport;
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let menu = renderer.autocomplete_rect().expect("the menu");
    if let Some(card) = renderer.autocomplete_detail_rect() {
        assert!(card.x + card.width <= menu.x, "left of the menu: {card:?}");
        assert!(card.x >= pane.x, "under the sidebar: {card:?} in {pane:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
