//! The terminal as a whole: its size as the library is told it, the
//! theme, the blocks switch, how it prints, and what a new size does
//! to the blocks under a full-screen program.

use super::*;

#[test]
fn the_library_is_told_the_screens_size_and_edges() {
    let edges = |cols, rows| {
        let dims = TermDimensions { cols, rows };
        (
            (dims.total_lines(), dims.screen_lines(), dims.columns()),
            (
                dims.last_column(),
                dims.topmost_line(),
                dims.bottommost_line(),
            ),
        )
    };
    assert_eq!(
        edges(80, 24),
        ((24, 24, 80), (Column(79), Line(0), Line(23)))
    );
    assert_eq!(edges(3, 2), ((2, 2, 3), (Column(2), Line(0), Line(1))));
    assert_eq!(
        edges(0, 1).1,
        (Column(0), Line(0), Line(0)),
        "no column before the first"
    );
}

#[test]
fn a_length_of_time_reads_as_the_block_header_says_it() {
    use std::time::Duration;
    for (millis, text) in [(340, "340ms"), (2_400, "2.4s"), (187_000, "3m07s")] {
        assert_eq!(human_duration(Duration::from_millis(millis)), text);
    }
}

/// Text already on the screen takes a new theme's colors.
#[test]
fn a_new_theme_colors_what_is_already_shown() {
    let old = ResolvedTheme::default();
    let new = ResolvedTheme {
        foreground: old.background,
        background: old.foreground,
        ..old.clone()
    };
    assert_ne!(old.foreground, new.foreground);
    let mut state = TerminalState::new(20, 4, 100, old.clone());
    state.feed(b"x");
    let colors = |state: &mut TerminalState| {
        let cell = state.grid_snapshot();
        (cell.get(0, 0).fg, cell.get(0, 0).bg)
    };
    assert_eq!(colors(&mut state), (old.foreground, old.background));
    state.set_theme(new.clone());
    assert_eq!(colors(&mut state), (new.foreground, new.background));
}

#[test]
fn blocks_are_on_until_turned_off() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    let mut seen = vec![state.blocks_enabled()];
    for on in [false, true] {
        state.set_blocks_enabled(on);
        seen.push(state.blocks_enabled());
    }
    assert_eq!(seen, [true, false, true]);
}

/// Printed for a log, a terminal gives its name and none of what is
/// on it.
#[test]
fn a_terminal_prints_as_its_name_alone() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.feed(b"secret");
    assert_eq!(format!("{state:?}"), "TerminalState { .. }");
}

/// Under a full-screen program the blocks are not on the grid in
/// front: a new width there leaves them as they are until it leaves.
#[test]
fn a_new_width_under_a_full_screen_program_leaves_the_blocks_alone() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "P> ", "one", &["out"], 0);
    cycle(&mut state, "P> ", "two", &["out"], 1);
    let before = state.debug_spans();
    assert_eq!(before.len(), 2);
    state.feed(b"\x1b[?1049h");
    assert!(state.is_alt_screen());
    assert!(state.resize(60, 24));
    assert_eq!(state.debug_spans(), before);
}

/// Only a width that changed while the program had the screen sends
/// Flux looking for the blocks when it leaves: not one that changed
/// before it came, and not a new height. (Its start is cut in two
/// here, so a search would find nothing, and say so.)
#[test]
fn only_a_width_changed_under_the_program_moves_the_blocks() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "P> ", "one", &["out"], 0);
    assert!(state.resize(60, 24));
    let before = state.debug_spans();
    assert_eq!(before.len(), 1);
    let ((), log) = crate::test_log::logged(|| {
        state.feed(b"\x1b[?10");
        state.feed(b"49h");
        assert!(state.is_alt_screen());
        assert!(state.resize(60, 20));
        assert!(state.resize(60, 24));
        state.feed(b"\x1b[?1049l");
    });
    assert_eq!(state.debug_spans(), before);
    assert_eq!(crate::test_log::at(&log, log::Level::Warn), [""; 0]);
}
