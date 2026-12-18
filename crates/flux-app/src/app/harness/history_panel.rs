//! The history panel: how it fits, what it lights, and clicks on its
//! rows.

use flux_types::num;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::PopupState;
use crate::keys::Action;

use super::scratch::rgb;
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// The panel is cut to the room above the input bar. Over a pane
/// above its own it may stand, as a menu does; over the title bar
/// or its own input bar, never. With no room there is no panel.
#[test]
fn the_history_panel_is_cut_to_the_room_there_is() {
    let Some(mut t) = TestApp::new() else { return };
    for i in 0..12 {
        t.type_text(&format!("echo {i}"));
        t.key(NamedKey::Enter);
        t.feed(0, RUNNING);
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
    }
    let panes_top = t.app.term.mux.focused_pane().unwrap().viewport.y;
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.history_count(), Some(9), "room for all");
    t.key(NamedKey::Escape);

    // The top pane of two: half the window above its bar.
    t.act(Action::SplitDown);
    t.feed(1, PROMPT);
    assert!(t.app.focus_pane_direction(0, -1), "to the top pane");
    t.app.handle_resize(1600, 900);
    the_panel_over_the_top_pane_is_cut_to_fit(&mut t, panes_top);
    the_panel_of_the_pane_below_stands_over_the_one_above(&mut t, panes_top);

    // No room above the bar at all: no panel, and the walk works.
    t.app.handle_resize(1600, 380);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "echo 11");
    assert_eq!(t.history_rows(), None);
    assert_eq!(t.history_panel(), None);
}

/// In the top pane of two the panel has fewer rows than it would
/// like: it starts below the top of the panes, ends where the input
/// bar begins, wastes no room, and stays that tall as the walk moves.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn the_panel_over_the_top_pane_is_cut_to_fit(t: &mut TestApp, panes_top: f32) {
    let bar = t.app.view.renderer.as_ref().unwrap().input_bar_measure();
    let pane = t.app.term.mux.focused_pane().unwrap().viewport;
    assert_eq!(pane.y, panes_top);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "echo 11");
    let (_, _, count) = t.history_rows().expect("a panel, cut down");
    assert!((1..9).contains(&count), "{count} rows");
    let panel = t.history_panel().unwrap();
    assert!(
        panel.y >= panes_top,
        "its top ({}) is above the panes ({panes_top})",
        panel.y
    );
    // It ends where the input bar begins, and one more row would
    // not have fitted.
    let bar_top = pane.y + pane.height - bar.height(1);
    assert!((panel.y + panel.height - bar_top).abs() < 1.0);
    let (_, row_h) = t.app.view.renderer.as_ref().unwrap().history_measures();
    assert!(panel.y - row_h < panes_top, "room was left unused");
    // Walking above what is shown moves the list, still that tall.
    for _ in 0..count + 2 {
        t.key(NamedKey::ArrowUp);
    }
    assert_eq!(t.history_count(), Some(count));
    t.key(NamedKey::Escape);
}

/// From the pane below, it stands over the pane above: a pane's own
/// height is not the limit.
fn the_panel_of_the_pane_below_stands_over_the_one_above(t: &mut TestApp, panes_top: f32) {
    assert!(t.app.focus_pane_direction(0, 1), "to the bottom pane");
    let below = t.app.term.mux.focused_pane().unwrap().viewport;
    t.key(NamedKey::ArrowUp);
    let (_, _, count) = t.history_rows().expect("a panel");
    assert_eq!(count, 9, "room for all, over the pane above");
    let panel = t.history_panel().unwrap();
    assert!(panel.y < below.y && panel.y >= panes_top);
    t.key(NamedKey::Escape);
    assert!(t.app.focus_pane_direction(0, -1));
}

/// The row stood on is lit, and in a pane too narrow for a command
/// and its time the time is left out, not drawn over the command.
#[test]
fn the_history_panel_lights_the_command_stood_on() {
    let Some(mut t) = TestApp::new() else { return };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let history = t.app.typing.history.clone();
    for (ago, command) in [(7_200, "git pull"), (3_600, "cargo build"), (60, "ls")] {
        history.append_at(command.into(), Some(now - ago));
    }
    t.key(NamedKey::ArrowUp);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "cargo build");
    let (top, tall, count) = t
        .app
        .view
        .renderer
        .as_ref()
        .unwrap()
        .history_rows()
        .unwrap();
    assert_eq!(count, 3);
    let pane = t.app.term.mux.focused_pane().unwrap().viewport;
    let lit = rgb(t.app.prefs.theme.ui.popup_selected_bg);
    let plain = rgb(t.app.prefs.theme.ui.popup_bg);
    assert_ne!(lit, plain);
    t.app.update_display();
    let frame = t.app.view.renderer.as_mut().unwrap().capture().unwrap();
    // Just inside the right edge of each row, past any text.
    let x = num::u32_from_f32(pane.x + pane.width * 0.6);
    let row = |index: usize| {
        frame.pixel(
            x,
            num::u32_from_f32(top + tall * (num::f32_from_usize(index) + 0.5)),
        )
    };
    assert_eq!(row(0), plain);
    assert_eq!(row(1), lit, "the row stood on");
    assert_eq!(row(2), plain);
}

/// The history search and the completion menu are never both up, and
/// the panel is not drawn over the menu.
#[test]
fn the_history_panel_and_the_completion_menu_take_turns() {
    let Some(mut t) = TestApp::new() else { return };
    let rows = |t: &TestApp| t.app.view.renderer.as_ref().unwrap().history_rows();
    let dir = std::env::temp_dir().join(format!("flux-harness-hist-{}", std::process::id()));
    for name in ["alpha", "albatross"] {
        std::fs::create_dir_all(dir.join(name)).unwrap();
    }
    t.feed(
        0,
        format!("\x1b]7;file://localhost{}\x1b\\", dir.display()).as_bytes(),
    );
    t.app.typing.history.append("cd al".into());
    t.app.typing.history.append("ls".into());

    // Ctrl+R with the menu up: the menu goes, the search has the keys.
    t.type_text("cd al");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    assert_eq!(
        t.app.term.input_ref().unwrap().search_query(),
        Some("cd al")
    );
    assert!(rows(&t).is_some());
    t.key(NamedKey::ArrowUp);
    assert!(rows(&t).is_some(), "Up moved in the search, not a menu");

    // Tab leaves the search with the command in the box and opens
    // the menu on it: the panel gives way.
    t.key(NamedKey::Tab);
    assert_eq!(t.input(), "cd al");
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    assert_eq!(rows(&t), None, "the panel is under the menu");
    t.key(NamedKey::Escape);
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A click on a row of the history panel puts that command in the
/// input box, to edit or run, and takes the panel down. A click
/// anywhere else on the panel is not a click on the pane under it.
#[test]
fn a_click_on_a_history_row_takes_that_command() {
    let Some(mut t) = TestApp::new() else { return };
    for command in ["git pull", "cargo build", "ls -la"] {
        t.app.typing.history.append(command.into());
    }
    t.feed(0, b"some output to select\r\n");
    t.type_text("draft");
    t.key(NamedKey::ArrowUp);
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let (top, row_h, count) = renderer.history_rows().unwrap();
    let panel = renderer.history_panel_rect().unwrap();
    assert_eq!(count, 3);
    let x = f64::from(panel.x + panel.width * 0.5);

    // The title row: nothing happens, and the block under the panel
    // is not picked out.
    t.click(x, f64::from(panel.y + 4.0));
    assert_eq!(t.input(), "ls -la");
    assert!(
        t.app
            .view
            .renderer
            .as_ref()
            .unwrap()
            .history_rows()
            .is_some()
    );
    assert!(!t.app.term.terminal().unwrap().has_block_selection());

    // The middle row.
    t.click(x, f64::from(top + row_h * 1.5));
    assert_eq!(t.input(), "cargo build");
    assert_eq!(t.app.view.renderer.as_ref().unwrap().history_rows(), None);
    assert!(!t.app.term.input_ref().unwrap().is_in_history_recall());
    let sent = t.written(0);
    t.type_text(" --release");
    t.key(NamedKey::Enter);
    assert!(
        t.written(0)
            .get(sent.len()..)
            .unwrap()
            .starts_with("cargo build --release")
    );
}

/// The rows of the history list and of the completion menu, and how
/// many of the menu's fit in 600 pixels, with the terminal's lines
/// spaced `line_height` apart.
fn list_rows(line_height: f32) -> Option<(f32, usize)> {
    let t = TestApp::bare_with(|config| config.font.line_height = line_height)?;
    let renderer = t.app.view.renderer.as_ref()?;
    Some((
        renderer.history_measures().1,
        renderer.autocomplete_fit(600.0),
    ))
}

/// The lists are chrome: the terminal's line spacing spaces the
/// shell's lines, not their rows. Wrong build: rows three times as
/// tall at a line height of 3, and fewer of them fit.
#[test]
fn the_terminals_line_spacing_leaves_the_lists_rows_alone() {
    let (Some(spaced), Some(tight)) = (list_rows(3.0), list_rows(1.0)) else {
        return;
    };
    assert_eq!(spaced, tight);
}
