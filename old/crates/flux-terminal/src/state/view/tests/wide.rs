//! A character two cells wide in the snapshot: its second half is
//! flagged, an erased second half is not, and a selection or a
//! search match on either half is on both.

use super::*;
use crate::state::SelectMode;

/// The flags of the first `count` cells of the top row.
fn flags_of(grid: &TerminalGrid, count: usize) -> Vec<CellFlags> {
    (0..count).map(|col| grid.get(0, col).flags).collect()
}

/// A wide character's second cell is flagged as its second half.
/// Erased from there to the end of the line, that cell is a plain
/// blank in the background it was erased with, and is no longer a
/// half of anything, though the first cell still holds the
/// character.
#[test]
fn the_second_half_is_flagged_until_it_is_erased() {
    let theme = ResolvedTheme::default();
    let wide = CellFlags::WIDE_CHAR;
    let half = CellFlags::WIDE_SPACER;
    let none = CellFlags::empty();
    let mut state = TerminalState::new(20, 4, 100, theme.clone());
    state.feed("\x1b[44m日x\x1b[0m".as_bytes());
    let grid = state.grid_snapshot();
    assert_eq!(flags_of(&grid, 4), [wide, half, none, none]);
    assert_eq!(grid.get(0, 1).bg, theme.ansi(4));

    // To column 2 (the second half), then erase to the line's end.
    state.feed(b"\x1b[2G\x1b[K");
    let grid = state.grid_snapshot();
    assert_eq!(flags_of(&grid, 4), [wide, none, none, none]);
    assert_eq!(grid.get(0, 0).character, '日');
    assert_eq!(grid.get(0, 0).bg, theme.ansi(4));
    assert_eq!(grid.get(0, 1).character, ' ');
    assert_eq!(grid.get(0, 1).bg, theme.background);
}

/// Which of the first four cells of `a日b` are selected, and what
/// is copied, for a selection from one cell's side to another's.
fn selected(from: (usize, bool), to: (usize, bool)) -> (Vec<bool>, Option<String>) {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.feed("a日b".as_bytes());
    state.start_selection(SelectMode::Char, from.0, 0, from.1);
    state.update_selection(to.0, 0, to.1);
    let grid = state.grid_snapshot();
    let marked = flags_of(&grid, 4)
        .iter()
        .map(|flags| flags.contains(CellFlags::SELECTION))
        .collect();
    (marked, state.selection_text())
}

/// A wide character is one thing: selected when either of its cells
/// is, on both cells, and copied whole. `a` is cell 0, `日` cells 1
/// and 2, `b` cell 3; a side is `true` for a cell's right half.
#[test]
fn a_selection_on_either_half_of_a_wide_character_takes_both() {
    let text = |text: &str| Some(text.to_string());
    // Starting on the second half.
    assert_eq!(
        selected((2, false), (3, true)),
        (vec![false, true, true, true], text("日b"))
    );
    // Ending on the first half.
    assert_eq!(
        selected((0, false), (1, true)),
        (vec![true, true, true, false], text("a日"))
    );
    // Only the second half.
    assert_eq!(
        selected((2, false), (2, true)),
        (vec![false, true, true, false], text("日"))
    );
    // Beside it, not on it.
    assert_eq!(
        selected((3, false), (3, true)),
        (vec![false, false, false, true], text("b"))
    );
    assert_eq!(
        selected((0, false), (0, true)),
        (vec![true, false, false, false], text("a"))
    );
}

/// A row of six cells: a wide character at 0 and 1, a letter at 2,
/// a wide character at 3 whose second half was erased, and a letter
/// at 5. Each cell with the flags given beside what makes it so.
fn row_with(extra: [CellFlags; 6]) -> TerminalGrid {
    let wide = CellFlags::WIDE_CHAR;
    let half = CellFlags::WIDE_SPACER;
    let none = CellFlags::empty();
    let mut grid = TerminalGrid::new(6, 1);
    let cells = [
        ('日', wide),
        (' ', half),
        ('a', none),
        ('本', wide),
        (' ', none),
        ('b', none),
    ];
    for (col, ((character, flags), extra)) in cells.into_iter().zip(extra).enumerate() {
        let cell = CellData {
            character,
            flags: flags | extra,
            ..CellData::default()
        };
        grid.set(0, col, cell);
    }
    grid
}

/// The selection and the two search marks on either cell of a wide
/// pair go on both; no other flag does, and no other cell is
/// touched: not a letter beside the pair, nor a wide character whose
/// second half was erased, nor the blank after it.
#[test]
fn marks_are_shared_by_a_wide_pair_and_by_nothing_else() {
    let none = CellFlags::empty();
    let selection = CellFlags::SELECTION;
    let found = CellFlags::SEARCH_MATCH;
    let focus = CellFlags::SEARCH_MATCH | CellFlags::SEARCH_FOCUS;
    let bold = CellFlags::BOLD | CellFlags::UNDERLINE | CellFlags::DIM | CellFlags::HIDDEN;
    // What is on each cell going in; what is on cells 0 and 1 after.
    let cases = [
        (
            [selection, none, none, none, none, none],
            [selection, selection],
        ),
        (
            [none, selection, none, none, none, none],
            [selection, selection],
        ),
        ([found, none, none, none, none, none], [found, found]),
        ([none, focus, none, none, none, none], [focus, focus]),
        (
            [selection, found, none, none, none, none],
            [selection | found, selection | found],
        ),
        ([bold, none, none, none, none, none], [bold, none]),
        ([none, bold, none, none, none, none], [none, bold]),
        (
            [bold | selection, none, none, none, none, none],
            [bold | selection, selection],
        ),
        (
            [none, none, selection, selection, none, selection],
            [none, none],
        ),
        ([none, none, none, none, focus, none], [none, none]),
    ];
    for (extra, pair) in cases {
        let before = row_with(extra);
        let mut grid = row_with(extra);
        share_marks_of_wide_pairs(&mut grid);
        let mut wanted = row_with(extra);
        for (col, marks) in pair.into_iter().enumerate() {
            let cell = *before.get(0, col);
            let flags = cell.flags | marks;
            wanted.set(0, col, CellData { flags, ..cell });
        }
        assert_eq!(grid.cells, wanted.cells, "{extra:?}");
    }
}

/// A search match that ends on the first half of a wide character
/// tints both its cells.
#[test]
fn a_search_match_on_half_a_wide_character_marks_both_cells() {
    let mut grid = row_with([CellFlags::empty(); 6]);
    let first = *grid.get(0, 0);
    let flags = first.flags | CellFlags::SEARCH_MATCH | CellFlags::SEARCH_FOCUS;
    grid.set(0, 0, CellData { flags, ..first });
    share_marks_of_wide_pairs(&mut grid);
    assert_eq!(
        grid.get(0, 1).flags,
        CellFlags::WIDE_SPACER | flags.difference(CellFlags::WIDE_CHAR)
    );
}
