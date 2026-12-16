//! Where the completion menu stands among several panes: inside its
//! own, and clear of every line being typed.

use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::PopupState;
use crate::keys::Action;

use super::completion::shell_in_folders;
use super::test_app::{PROMPT, TestApp};

/// The first shell's folder, said by shell `index` too (OSC 7), at a
/// prompt.
fn at_prompt_in(t: &mut TestApp, index: usize, dir: &std::path::Path) {
    let said = format!("\x1b]7;file://localhost{}\x1b\\", dir.display());
    t.feed(index, said.as_bytes());
    t.feed(index, PROMPT);
}

/// In each pane of a two by two split the menu and its card are
/// inside the pane: the room is the pane's, not the window's. (It
/// used to be measured from the top of the window, so the menu of a
/// lower pane stood over the pane above it.)
#[test]
fn the_menu_stays_inside_its_pane_in_a_two_by_two_split() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = shell_in_folders(&mut t, "grid", 12);
    t.act(Action::SplitRight);
    t.act(Action::SplitDown);
    assert!(t.app.focus_pane_direction(-1, 0), "to the left pane");
    t.act(Action::SplitDown);
    assert_eq!(t.panes(), 4);
    for index in 1..4 {
        at_prompt_in(&mut t, index, &dir);
    }
    t.app.handle_resize(1600, 1000);

    // Bottom left, top left, top right, bottom right.
    for (pane_name, step) in [
        ("bottom left", None),
        ("top left", Some((0, -1))),
        ("top right", Some((1, 0))),
        ("bottom right", Some((0, 1))),
    ] {
        if let Some((dx, dy)) = step {
            assert!(
                t.app.focus_pane_direction(dx, dy),
                "to the {pane_name} pane"
            );
        }
        t.type_text("cd e");
        t.key(NamedKey::Tab);
        assert!(
            matches!(t.app.overlays.popup, PopupState::Autocomplete),
            "{pane_name}"
        );
        let pane = t.app.term.mux.focused_pane().unwrap().viewport;
        let renderer = t.app.view.renderer.as_ref().unwrap();
        let (_, _, rows) = renderer.autocomplete_rows().expect("the menu");
        assert!((1..12).contains(&rows), "{pane_name}: {rows} rows");
        let cards = [
            renderer.autocomplete_rect(),
            renderer.autocomplete_detail_rect(),
        ];
        for card in cards.into_iter().flatten() {
            assert!(
                card.y >= pane.y && card.y + card.height <= pane.y + pane.height,
                "{pane_name}: {card:?} is not inside {pane:?}"
            );
        }
        t.key(NamedKey::Escape);
        t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With no room in the pane the menu falls back on the window's: in
/// the top pane of two, in a short window, it stands below. There it
/// starts under the last line of a command of several lines, not
/// under the cursor's, so no line being typed is covered.
#[test]
fn a_menu_below_starts_under_the_last_line_typed() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = shell_in_folders(&mut t, "below-lines", 12);
    t.act(Action::SplitDown);
    t.feed(1, PROMPT);
    assert!(t.app.focus_pane_direction(0, -1), "to the top pane");
    t.app.handle_resize(1600, 420);
    // Two lines, the cursor at the end of the first.
    let editor = t.app.term.input_mut().unwrap();
    editor.insert_str("cd e");
    editor.insert_newline();
    editor.insert_str("echo");
    for _ in 0.."\necho".len() {
        editor.move_left();
    }
    assert_eq!((editor.cursor_line(), editor.line_count()), (0, 2));
    t.app.update_input_display();
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));

    let pane = t.app.term.mux.focused_pane().unwrap().viewport;
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let cell = renderer.cell_metrics().height;
    // The bar ends the pane: under its last line is its lower rule.
    let last_line_bottom = pane.y + pane.height - cell;
    let card = renderer.autocomplete_rect().expect("the menu");
    assert!(
        card.y >= last_line_bottom,
        "{card:?} covers a line being typed, which ends at {last_line_bottom}"
    );
    assert!(card.y + card.height <= 420.0, "inside the window: {card:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
