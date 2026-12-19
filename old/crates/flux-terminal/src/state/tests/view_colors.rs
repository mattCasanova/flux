//! The color and the flags each cell of a snapshot is given: the
//! sixteen named colors, the 256 by number, bold made bright, and the
//! styles a program asks for.

use std::fmt::Write as _;

use flux_types::Color;

use super::*;

/// A theme with no two colors alike, so that a color read from the
/// wrong slot shows.
fn theme_of_unlike_colors() -> ResolvedTheme {
    let mut theme = ResolvedTheme::default();
    for (slot, shade) in theme.ansi.iter_mut().zip(1u8..) {
        *slot = Color::from_rgb(shade, 100, 200);
    }
    theme.foreground = Color::from_rgb(250, 250, 250);
    theme.background = Color::from_rgb(5, 5, 5);
    theme.cursor = Color::from_rgb(9, 99, 199);
    theme
}

/// The text and background colors of the first `count` cells of the
/// top row, after `bytes` are written to a new terminal.
fn colors_of(theme: &ResolvedTheme, bytes: &str, count: usize) -> Vec<(Color, Color)> {
    let mut state = TerminalState::new(80, 4, 100, theme.clone());
    state.feed(bytes.as_bytes());
    let grid = state.grid_snapshot();
    (0..count)
        .map(|col| (grid.get(0, col).fg, grid.get(0, col).bg))
        .collect()
}

/// SGR 30-37 and 90-97 for text, 40-47 and 100-107 behind it: each
/// names one slot of the theme's sixteen.
#[test]
fn each_named_color_is_its_own_slot_of_the_theme() {
    let theme = theme_of_unlike_colors();
    let mut bytes = String::new();
    let mut wanted = Vec::new();
    // The SGR number that asks for a slot as the text's color; the
    // background's is ten more.
    let text = |slot: usize| if slot < 8 { 30 + slot } else { 82 + slot };
    for slot in 0..16usize {
        // The background is the slot counted from the other end.
        let other = 15 - slot;
        write!(bytes, "\x1b[0;{};{}mx", text(slot), text(other) + 10).unwrap();
        wanted.push((theme.ansi[slot], theme.ansi[other]));
    }
    assert_eq!(colors_of(&theme, &bytes, 16), wanted);
    // Text with no color of its own is in the theme's two defaults.
    assert_eq!(
        colors_of(&theme, "x", 1),
        [(theme.foreground, theme.background)]
    );
}

/// A color by number: the first sixteen are the theme's, then a cube
/// of six steps a side, then twenty-four grays.
#[test]
fn a_color_by_number_is_the_themes_or_the_cubes_or_a_gray() {
    let theme = theme_of_unlike_colors();
    let cases = [
        (0u8, theme.ansi[0]),
        (7, theme.ansi[7]),
        (8, theme.ansi[8]),
        (15, theme.ansi[15]),
        (16, Color::from_rgb(0, 0, 0)),
        (67, Color::from_rgb(51, 102, 153)),
        (192, Color::from_rgb(204, 255, 102)),
        (231, Color::from_rgb(255, 255, 255)),
        (232, Color::from_rgb(8, 8, 8)),
        (240, Color::from_rgb(88, 88, 88)),
        (255, Color::from_rgb(238, 238, 238)),
    ];
    let mut bytes = String::new();
    for (number, _) in cases {
        write!(bytes, "\x1b[38;5;{number};48;5;{number}mx").unwrap();
    }
    let wanted: Vec<(Color, Color)> = cases.iter().map(|&(_, color)| (color, color)).collect();
    assert_eq!(colors_of(&theme, &bytes, cases.len()), wanted);
}

/// Bold text in one of the eight plain colors, by name or by number,
/// is drawn in the bright one eight slots on. The background is
/// never made bright.
#[test]
fn bold_text_in_each_plain_color_is_drawn_in_its_bright_one() {
    let theme = theme_of_unlike_colors();
    let mut bytes = String::new();
    let mut wanted = Vec::new();
    for slot in 0..8usize {
        write!(bytes, "\x1b[0;1;{};{}mx", 30 + slot, 40 + slot).unwrap();
        write!(bytes, "\x1b[0;1;38;5;{slot};48;5;{slot}mx").unwrap();
        let colors = (theme.ansi[slot + 8], theme.ansi[slot]);
        wanted.extend([colors, colors]);
    }
    // Already bright, by name and by number, and the first of the cube.
    bytes.push_str("\x1b[0;1;90mx\x1b[0;1;38;5;8mx\x1b[0;1;38;5;15mx\x1b[0;1;38;5;16mx");
    let black = Color::from_rgb(0, 0, 0);
    for color in [theme.ansi[8], theme.ansi[8], theme.ansi[15], black] {
        wanted.push((color, theme.background));
    }
    assert_eq!(colors_of(&theme, &bytes, 20), wanted);
}

/// The styles a program asks for, as the flags the renderer reads.
#[test]
fn each_style_asked_for_is_the_cells_flag() {
    let cases = [
        ("\x1b[1mx", CellFlags::BOLD),
        ("\x1b[3mx", CellFlags::ITALIC),
        ("\x1b[4mx", CellFlags::UNDERLINE),
        ("\x1b[8mx", CellFlags::HIDDEN),
        ("\x1b[1;2mx", CellFlags::BOLD | CellFlags::DIM),
        (
            "\x1b[1;3;4mx",
            CellFlags::BOLD | CellFlags::ITALIC | CellFlags::UNDERLINE,
        ),
        ("\u{4f8b}", CellFlags::WIDE_CHAR),
        ("x", CellFlags::empty()),
    ];
    for (bytes, flags) in cases {
        let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
        state.feed(bytes.as_bytes());
        let grid = state.grid_snapshot();
        assert_eq!(grid.get(0, 0).flags, flags, "{bytes:?}");
        assert_eq!(
            grid.get(1, 0).flags,
            CellFlags::empty(),
            "a cell not written"
        );
    }
}

/// The cells between a selection's two ends are flagged, and those
/// outside it are not.
#[test]
fn the_cells_of_a_selection_are_flagged_and_no_others() {
    let mut state = TerminalState::new(10, 4, 100, ResolvedTheme::default());
    state.feed(b"\x1b[1mhello\r\nworld");
    state.start_selection(SelectMode::Char, 3, 0, false);
    state.update_selection(1, 1, true);
    let grid = state.grid_snapshot();
    let selected: Vec<(usize, usize)> = (0..4)
        .flat_map(|row| (0..10).map(move |col| (row, col)))
        .filter(|&(row, col)| grid.get(row, col).flags.contains(CellFlags::SELECTION))
        .collect();
    let mut wanted: Vec<(usize, usize)> = (3..10).map(|col| (0, col)).collect();
    wanted.extend([(1, 0), (1, 1)]);
    assert_eq!(selected, wanted);
    assert_eq!(
        grid.get(0, 3).flags,
        CellFlags::BOLD | CellFlags::SELECTION,
        "selected text keeps its style"
    );
}
