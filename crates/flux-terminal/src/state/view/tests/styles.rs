//! Dim and hidden text as the snapshot hands them on: the flag each
//! is given, the color dim text is given, and that hidden text is
//! still there to copy.

use super::*;
use crate::state::SelectMode;

/// The first cell of a new terminal after `bytes`, in the default
/// theme (which draws bold text bright).
fn first_cell(bytes: &str) -> CellData {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.feed(bytes.as_bytes());
    *state.grid_snapshot().get(0, 0)
}

/// Dim text (SGR 2) has the dim flag whether or not it is bold as
/// well, and nothing else has it. (Only dim-and-bold text used to.)
#[test]
fn dim_text_is_flagged_with_or_without_bold() {
    let cases = [
        ("\x1b[2mx", CellFlags::DIM),
        ("\x1b[2;3mx", CellFlags::DIM | CellFlags::ITALIC),
        ("\x1b[1;2mx", CellFlags::DIM | CellFlags::BOLD),
        ("\x1b[2;7mx", CellFlags::DIM),
        ("\x1b[2;38;2;10;20;30mx", CellFlags::DIM),
        ("\x1b[2;8mx", CellFlags::DIM | CellFlags::HIDDEN),
        ("\x1b[1mx", CellFlags::BOLD),
        ("\x1b[2;22mx", CellFlags::empty()),
    ];
    for (bytes, flags) in cases {
        assert_eq!(first_cell(bytes).flags, flags, "{bytes:?}");
    }
}

/// The snapshot gives dim text its full color: the renderer weakens
/// it toward what is behind it. Reversed, the two colors change
/// places as for any text. Dim and bold together is bold in the
/// plain color, not the bright one: bright and dim ask for opposite
/// things, and dim was asked for by name.
#[test]
fn dim_text_keeps_its_color_and_dim_bold_is_not_made_bright() {
    let theme = ResolvedTheme::default();
    assert!(theme.bold_is_bright);
    let red = theme.ansi(1);
    let direct = Color::from_rgb(10, 20, 30);
    let cases = [
        ("\x1b[2;31mx", red, theme.background),
        ("\x1b[2;38;2;10;20;30mx", direct, theme.background),
        ("\x1b[2;7;31mx", theme.background, red),
        ("\x1b[1;31mx", theme.ansi(9), theme.background),
        ("\x1b[1;2;31mx", red, theme.background),
        ("\x1b[1;2;7;31mx", theme.background, red),
    ];
    for (bytes, fg, bg) in cases {
        let cell = first_cell(bytes);
        assert_eq!((cell.fg, cell.bg), (fg, bg), "{bytes:?}");
    }
}

/// Hidden text (SGR 8) is in the snapshot with its flag, for the
/// renderer to leave undrawn, and a selection over it copies it.
#[test]
fn hidden_text_is_flagged_and_still_copied() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.feed(b"a\x1b[8msecret\x1b[0mz");
    let grid = state.grid_snapshot();
    let shown: String = (0..8).map(|col| grid.get(0, col).character).collect();
    assert_eq!(shown, "asecretz");
    let hidden: Vec<bool> = (0..8)
        .map(|col| grid.get(0, col).flags.contains(CellFlags::HIDDEN))
        .collect();
    assert_eq!(hidden, [false, true, true, true, true, true, true, false]);
    state.start_selection(SelectMode::Char, 0, 0, false);
    state.update_selection(7, 0, true);
    assert_eq!(state.selection_text().as_deref(), Some("asecretz"));
}

/// Struck-through text (SGR 9) has its flag until SGR 29 takes it
/// off, whatever else the text is. (The snapshot used to drop it.)
#[test]
fn struck_text_is_flagged() {
    let cases = [
        ("\x1b[9mx", CellFlags::STRIKE),
        ("\x1b[1;9mx", CellFlags::STRIKE | CellFlags::BOLD),
        ("\x1b[2;9mx", CellFlags::STRIKE | CellFlags::DIM),
        ("\x1b[8;9mx", CellFlags::STRIKE | CellFlags::HIDDEN),
        ("\x1b[4;9mx", CellFlags::STRIKE | CellFlags::UNDERLINE),
        ("\x1b[9;29mx", CellFlags::empty()),
    ];
    for (bytes, flags) in cases {
        assert_eq!(first_cell(bytes).flags, flags, "{bytes:?}");
    }
}

/// Every kind of underline a program can ask for is an underline:
/// plain (SGR 4), double (4:2), curly (4:3), dotted (4:4) and dashed
/// (4:5). Flux draws one plain line for each. (All but the plain one
/// used to be dropped, and drew nothing.) SGR 24 and 4:0 take any of
/// them off. SGR 21 is not here: the parser reads it as "bold off".
#[test]
fn every_kind_of_underline_is_an_underline() {
    for on in ["4", "4:1", "4:2", "4:3", "4:4", "4:5"] {
        let cell = first_cell(&format!("\x1b[{on}mx"));
        assert_eq!(cell.flags, CellFlags::UNDERLINE, "SGR {on}");
        for off in ["24", "4:0"] {
            let cell = first_cell(&format!("\x1b[{on};{off}mx"));
            assert_eq!(cell.flags, CellFlags::empty(), "SGR {on} then {off}");
        }
    }
}

/// A cell whose character is followed by code points of no width (a
/// combining accent, a variation selector) hands them all on: the
/// cell is flagged and the grid gives its whole text. (They were
/// dropped: a decomposed `e` + acute was drawn as `e`, and a sign
/// asked for as an emoji was drawn as the plain sign.) Other cells
/// are as before.
#[test]
fn code_points_that_follow_a_character_are_handed_on() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.feed("e\u{301}x \u{2764}\u{fe0f}!".as_bytes());
    let grid = state.grid_snapshot();
    let joined: Vec<Option<&str>> = (0..6).map(|col| grid.joined_at(0, col)).collect();
    let want = [
        Some("e\u{301}"),
        None,
        None,
        Some("\u{2764}\u{fe0f}"),
        None,
        None,
    ];
    assert_eq!(joined, want);
    let flagged: Vec<bool> = (0..6)
        .map(|col| grid.get(0, col).flags.contains(CellFlags::JOINED))
        .collect();
    assert_eq!(flagged, [true, false, false, true, false, false]);
    let shown: String = (0..5).map(|col| grid.get(0, col).character).collect();
    assert_eq!(shown, "ex \u{2764}!");
}
