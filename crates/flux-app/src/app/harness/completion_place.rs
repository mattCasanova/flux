//! Where the completion menu stands among several panes: inside its
//! own, and clear of every line being typed.

use flux_types::num;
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

/// The top pane of two holds a command of five lines, the cursor on
/// the first, and has room for one row of the menu above it. The
/// menu goes below instead, where more rows fit, under the last
/// line of the command; and it stops short of the line being typed
/// in the pane under it.
#[test]
fn a_menu_with_one_row_in_its_pane_goes_where_it_covers_no_typed_line() {
    const LINES: usize = 5;
    let Some(mut t) = TestApp::new() else { return };
    let dir = shell_in_folders(&mut t, "one-row", 12);
    t.act(Action::SplitDown);
    t.feed(1, PROMPT);
    assert!(t.app.focus_pane_direction(0, -1), "to the top pane");
    let editor = t.app.term.input_mut().unwrap();
    editor.insert_str("cd e");
    for _ in 1..LINES {
        editor.insert_newline();
        editor.insert_str("x");
    }
    for _ in 0..(LINES - 1) * 2 {
        editor.move_left();
    }
    assert_eq!((editor.cursor_line(), editor.line_count()), (0, LINES));
    // The window height at which one row, and no more, fits between
    // the top of the pane and the cursor's row: the bar is a rule,
    // the lines and a rule, and ends the pane.
    let fits_above = |t: &TestApp| {
        let pane = t.app.term.mux.focused_pane().unwrap().viewport;
        let renderer = t.app.view.renderer.as_ref().unwrap();
        let cell = renderer.cell_metrics().height;
        renderer.autocomplete_fit(pane.height - cell * num::f32_from_usize(LINES + 1))
    };
    let height = (300..1200)
        .step_by(4)
        .find(|height| {
            t.app.handle_resize(1600, *height);
            fits_above(&t) == 1
        })
        .expect("a height with room for one row");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));

    let top = t.app.term.mux.focused_pane().unwrap().viewport;
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let cell = renderer.cell_metrics().height;
    let (_, _, rows) = renderer.autocomplete_rows().expect("the menu");
    let card = renderer.autocomplete_rect().expect("the menu");
    assert!(rows > 1, "{rows} row at window height {height}");
    assert!(
        card.y >= top.y + top.height - cell,
        "under the last line of its own command: {card:?}"
    );
    // The pane under it ends with its bar: a rule, its line, a rule.
    let other_bar = num::f32_from_u32(height) - cell * 3.0;
    assert!(
        card.y + card.height <= other_bar + 0.5,
        "{card:?} covers the other pane's bar at {other_bar}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
