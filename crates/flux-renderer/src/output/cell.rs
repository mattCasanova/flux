//! How one cell of a pane's grid is shown: how many cells its
//! character covers, whether its text is drawn at all, and in what
//! color.

use flux_types::{CellData, CellFlags, Color, TerminalGrid};

/// How much of its own color dim text (SGR 2) keeps; the rest is the
/// background behind it. 0.66 is the strength Alacritty dims by. It
/// multiplies the color toward black; here the text goes toward its
/// background, as in iTerm2, so dim text is fainter on a light theme
/// too, and looks as it does in Alacritty on a dark one.
pub(super) const DIM_STRENGTH: f32 = 0.66;

/// Whether a cell holds no character to draw.
#[inline]
const fn is_blank(cell: &CellData) -> bool {
    matches!(cell.character, ' ' | '\0')
}

/// Whether (`row`, `col`) holds the first half of a wide character
/// whose second half is the cell after it. A wide character in the
/// last column, or one whose second cell was erased or written on
/// (it is then no spacer), has only its own cell.
#[inline]
fn starts_wide(grid: &TerminalGrid, row: usize, col: usize) -> bool {
    row < grid.rows
        && col + 1 < grid.cols
        && grid.get(row, col).flags.contains(CellFlags::WIDE_CHAR)
        && grid
            .get(row, col + 1)
            .flags
            .contains(CellFlags::WIDE_SPACER)
}

/// How many cells the character at (`row`, `col`) covers: two for a
/// wide character with its second half after it, else one.
#[inline]
pub(super) fn cells_wide(grid: &TerminalGrid, row: usize, col: usize) -> usize {
    if starts_wide(grid, row, col) { 2 } else { 1 }
}

/// Whether (`row`, `col`) holds a wide character that has only its
/// own cell: its second half was erased or written on, or it is in
/// the last column. Its glyph is still two cells wide.
#[inline]
pub(super) fn cut_wide(grid: &TerminalGrid, row: usize, col: usize) -> bool {
    row < grid.rows
        && col < grid.cols
        && grid.get(row, col).flags.contains(CellFlags::WIDE_CHAR)
        && !starts_wide(grid, row, col)
}

/// The column in which the character over (`row`, `col`) starts:
/// the one before, if this is the second half of a wide character.
#[inline]
pub(super) fn first_col(grid: &TerminalGrid, row: usize, col: usize) -> usize {
    match col.checked_sub(1) {
        Some(before) if starts_wide(grid, row, before) => before,
        _ => col,
    }
}

/// Whether a cell's character is drawn: it has one, and it is not
/// hidden (SGR 8). Hidden text is still in the grid, so a selection
/// copies it.
#[inline]
pub(super) const fn shows_text(cell: &CellData) -> bool {
    !is_blank(cell) && !cell.flags.contains(CellFlags::HIDDEN)
}

/// The color a cell's text, and the line under it, is drawn in over
/// the background `bg`: its own, or for dim text its own weakened
/// toward that background.
#[inline]
pub(super) fn text_color(cell: &CellData, bg: Color) -> Color {
    if !cell.flags.contains(CellFlags::DIM) {
        return cell.fg;
    }
    let mix = |text: f32, behind: f32| text * DIM_STRENGTH + behind * (1.0 - DIM_STRENGTH);
    Color::new(
        mix(cell.fg.r, bg.r),
        mix(cell.fg.g, bg.g),
        mix(cell.fg.b, bg.b),
        cell.fg.a,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row eight cells long: `日` wide at 1 with its second half
    /// at 2; `本` wide at 3, its second half erased (a blank that is
    /// no spacer) at 4; a spacer at 6 after an `x`, which is not
    /// wide; `語` wide in the last column.
    fn row() -> TerminalGrid {
        let mut grid = TerminalGrid::new(8, 1);
        let cell = |character, flags| CellData {
            character,
            flags,
            ..CellData::default()
        };
        grid.set(0, 1, cell('日', CellFlags::WIDE_CHAR));
        grid.set(0, 2, cell(' ', CellFlags::WIDE_SPACER));
        grid.set(0, 3, cell('本', CellFlags::WIDE_CHAR));
        grid.set(0, 5, cell('x', CellFlags::empty()));
        grid.set(0, 6, cell(' ', CellFlags::WIDE_SPACER));
        grid.set(0, 7, cell('語', CellFlags::WIDE_CHAR));
        grid
    }

    /// A wide character covers its cell and its second half after
    /// it. One whose second half was erased (the next cell is blank
    /// but no spacer) covers one, and so does every other cell. A
    /// place off the grid covers one and reads no cell.
    #[test]
    fn a_wide_character_covers_two_cells_when_its_second_half_is_there() {
        let grid = row();
        let wide: Vec<usize> = (0..8).map(|col| cells_wide(&grid, 0, col)).collect();
        assert_eq!(wide, [1, 2, 1, 1, 1, 1, 1, 1]);
        assert_eq!(cells_wide(&grid, 0, 8), 1);
        assert_eq!(cells_wide(&grid, 1, 1), 1);
        assert_eq!(cells_wide(&grid, 500, 500), 1);
    }

    /// A wide character is cut when its second half is not after
    /// it: erased, or past the last column. A whole one is not, nor
    /// is a cell that is not wide, nor a place off the grid.
    #[test]
    fn a_wide_character_without_its_second_half_is_cut() {
        let grid = row();
        let cut: Vec<usize> = (0..8).filter(|&col| cut_wide(&grid, 0, col)).collect();
        assert_eq!(cut, [3, 7]);
        assert!(!cut_wide(&grid, 0, 8));
        assert!(!cut_wide(&grid, 1, 3));
    }

    /// The second half of a wide character belongs to the column
    /// before; every other cell is its own first column.
    #[test]
    fn the_second_half_of_a_wide_character_starts_a_column_back() {
        let grid = row();
        let first: Vec<usize> = (0..8).map(|col| first_col(&grid, 0, col)).collect();
        assert_eq!(first, [0, 1, 1, 3, 4, 5, 6, 7], "only 2 is a second half");
        assert_eq!(first_col(&grid, 500, 500), 500);
    }

    /// Text is drawn unless the cell is blank or hidden.
    #[test]
    fn blank_and_hidden_cells_show_no_text() {
        let cell = |character, flags| CellData {
            character,
            flags,
            ..CellData::default()
        };
        assert!(shows_text(&cell('a', CellFlags::empty())));
        assert!(shows_text(&cell('a', CellFlags::DIM | CellFlags::BOLD)));
        assert!(!shows_text(&cell('a', CellFlags::HIDDEN)));
        assert!(!shows_text(&cell('a', CellFlags::HIDDEN | CellFlags::BOLD)));
        assert!(!shows_text(&cell(' ', CellFlags::empty())));
        assert!(!shows_text(&cell('\0', CellFlags::empty())));
    }

    /// Dim text keeps 0.66 of its color and takes the rest from the
    /// background it is drawn on, whatever else the cell is; text
    /// that is not dim is its own color.
    #[test]
    fn dim_text_is_weakened_toward_its_background() {
        let fg = Color::new(1.0, 0.5, 0.0, 1.0);
        let bg = Color::new(0.0, 0.5, 1.0, 1.0);
        let cell = |flags| CellData {
            character: 'a',
            fg,
            bg,
            flags,
        };
        let close = |a: Color, b: Color| {
            [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a]
                .iter()
                .all(|gap| gap.abs() < 1e-6)
        };
        let dimmed = Color::new(0.66, 0.5, 0.34, 1.0);
        for flags in [CellFlags::DIM, CellFlags::DIM | CellFlags::BOLD] {
            let shown = text_color(&cell(flags), bg);
            assert!(close(shown, dimmed), "{flags:?}: {shown:?}");
        }
        // Over another background (a selection's tint) it goes
        // toward that one.
        let white = Color::new(1.0, 1.0, 1.0, 1.0);
        let on_white = text_color(&cell(CellFlags::DIM), white);
        assert!(close(on_white, Color::new(1.0, 0.67, 0.34, 1.0)));
        for flags in [CellFlags::empty(), CellFlags::BOLD, CellFlags::HIDDEN] {
            assert!(close(text_color(&cell(flags), bg), fg), "{flags:?}");
        }
    }
}
