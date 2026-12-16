//! Scenes of cells drawn in a way of their own: characters two cells
//! wide on painted backgrounds, dim text, hidden text, struck text,
//! color emoji, and the cursor on each.

use super::panes::{cell, colored, grid_in, view, write, write_wide};
use crate::stage::{Camera, Stage};
use flux_renderer::{CursorStyle, Renderer};
use flux_types::{CellData, CellFlags, Color, ResolvedTheme, TerminalGrid};

const RED: Color = Color::new(0.9, 0.3, 0.3, 1.0);
const BLUE: Color = Color::new(0.1, 0.2, 0.5, 1.0);

/// The first rows of a grid of wide characters: on the theme, on a
/// painted background, and selected, each with its name.
fn three_backgrounds() -> [(&'static str, CellData); 3] {
    [
        ("on the theme", cell(CellFlags::empty())),
        ("red on blue", colored(RED, BLUE, CellFlags::empty())),
        ("selected", cell(CellFlags::SELECTION)),
    ]
}

/// Wide characters on every kind of background, each row named in
/// plain text after it. Row 8 has a letter written on the second
/// cell of each character, which then keeps only its own cell.
fn wide_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
    let mut grid = grid_in(renderer, stage, (600.0, 400.0));
    let more = [
        (
            "selected, red on blue",
            colored(RED, BLUE, CellFlags::SELECTION),
        ),
        ("a search match", cell(CellFlags::SEARCH_MATCH)),
        (
            "underlined on blue",
            colored(RED, BLUE, CellFlags::UNDERLINE),
        ),
        ("bold on blue", colored(RED, BLUE, CellFlags::BOLD)),
        ("dim on blue", colored(RED, BLUE, CellFlags::DIM)),
    ];
    for (row, (name, like)) in three_backgrounds().into_iter().chain(more).enumerate() {
        write_wide(&mut grid, (row, 2), "日本語漢字", like);
        write(&mut grid, (row, 16), name, cell(CellFlags::empty()));
    }
    let on_blue = colored(RED, BLUE, CellFlags::empty());
    write_wide(&mut grid, (8, 2), "日本語", on_blue);
    for col in [3, 5, 7] {
        write(&mut grid, (8, col), "x", on_blue);
    }
    write(&mut grid, (8, 16), "written over", cell(CellFlags::empty()));
    let last = grid.cols.saturating_sub(1);
    let wide = colored(RED, BLUE, CellFlags::WIDE_CHAR);
    write(&mut grid, (9, last), "語", wide);
    grid
}

/// Each style of text at full strength and, beside it, dim: on the
/// theme, bold, in a color, reversed, on a painted background,
/// selected, underlined.
fn dim_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
    let theme = ResolvedTheme::default();
    let mut grid = grid_in(renderer, stage, (600.0, 400.0));
    let reversed = |flags| colored(theme.background, theme.foreground, flags);
    let pairs = [
        ("plain", cell(CellFlags::empty())),
        ("bold", cell(CellFlags::BOLD)),
        ("italic", cell(CellFlags::ITALIC)),
        ("red", colored(RED, theme.background, CellFlags::empty())),
        ("reversed", reversed(CellFlags::empty())),
        ("red on blue", colored(RED, BLUE, CellFlags::empty())),
        ("selected", cell(CellFlags::SELECTION)),
        ("underlined", cell(CellFlags::UNDERLINE)),
        ("█▓▒░ blocks", cell(CellFlags::empty())),
    ];
    for (row, (text, like)) in pairs.into_iter().enumerate() {
        let dim = CellData {
            flags: like.flags | CellFlags::DIM,
            ..like
        };
        write(&mut grid, (row, 2), &format!("{text} gjpqy"), like);
        write(&mut grid, (row, 26), &format!("{text}, dim"), dim);
    }
    grid
}

/// Hidden text between two brackets that are not hidden: on the
/// theme, on a painted background, underlined, selected, dim and
/// bold, and wide.
fn hidden_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
    let mut grid = grid_in(renderer, stage, (600.0, 400.0));
    let rows = [
        ("on the theme", cell(CellFlags::empty())),
        ("red on blue", colored(RED, BLUE, CellFlags::empty())),
        ("underlined", colored(RED, BLUE, CellFlags::UNDERLINE)),
        ("selected", cell(CellFlags::SELECTION)),
        ("dim and bold", cell(CellFlags::DIM | CellFlags::BOLD)),
    ];
    for (row, (name, like)) in rows.into_iter().enumerate() {
        let hidden = CellData {
            flags: like.flags | CellFlags::HIDDEN,
            ..like
        };
        write(&mut grid, (row, 2), "[", like);
        write(&mut grid, (row, 3), "secret █", hidden);
        write(&mut grid, (row, 11), "]", like);
        write(&mut grid, (row, 16), name, cell(CellFlags::empty()));
    }
    let hidden = colored(RED, BLUE, CellFlags::HIDDEN);
    write_wide(&mut grid, (5, 2), "日本語", hidden);
    write(&mut grid, (5, 16), "wide", cell(CellFlags::empty()));
    grid
}

/// Wide characters, red on blue, whose second halves were erased
/// with the theme's background: every second cell from some column
/// on is a plain blank and no spacer. Row 0 is whole, to compare;
/// row 1 is erased from its first character's second half, row 2
/// from its third's. An erased half shows the theme, and what is
/// left of its character is the left half.
fn half_erased_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
    let mut grid = grid_in(renderer, stage, (600.0, 400.0));
    let on_blue = colored(RED, BLUE, CellFlags::empty());
    for (row, erased_from) in [(0, 12), (1, 3), (2, 7)] {
        write_wide(&mut grid, (row, 2), "日本語漢字", on_blue);
        for col in erased_from..12 {
            write(&mut grid, (row, col), " ", cell(CellFlags::empty()));
        }
    }
    for (row, name) in ["whole", "erased from column 3", "erased from column 7"]
        .into_iter()
        .enumerate()
    {
        write(&mut grid, (row, 16), name, cell(CellFlags::empty()));
    }
    grid
}

/// Wide characters selected in part, as the snapshot hands them
/// over (a character is selected in both its cells or in neither):
/// row 0 selected up to the gap between its second and third
/// characters, row 1 from its second character on (a selection that
/// began on that character's second half), row 2 a search match on
/// its third character alone.
fn part_selected_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
    let mut grid = grid_in(renderer, stage, (600.0, 400.0));
    let rows = [
        ("selected to the gap", 2..6, CellFlags::SELECTION),
        ("selected from the second", 4..12, CellFlags::SELECTION),
        ("a match on the third", 6..8, CellFlags::SEARCH_MATCH),
    ];
    for (row, (name, marked, mark)) in rows.into_iter().enumerate() {
        write_wide(&mut grid, (row, 2), "日本語漢字", cell(CellFlags::empty()));
        for col in marked {
            let mut marked = *grid.get(row, col);
            marked.flags |= mark;
            grid.set(row, col, marked);
        }
        write(&mut grid, (row, 16), name, cell(CellFlags::empty()));
    }
    grid
}

/// Struck-through text: plain, bold, dim, in color on a painted
/// background, underlined as well, selected, hidden between two
/// brackets (no line), and wide.
fn struck_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
    let mut grid = grid_in(renderer, stage, (600.0, 400.0));
    let struck = CellFlags::STRIKE;
    let rows = [
        ("plain", cell(struck)),
        ("bold", cell(struck | CellFlags::BOLD)),
        ("dim", cell(struck | CellFlags::DIM)),
        ("red on blue", colored(RED, BLUE, struck)),
        ("underlined", cell(struck | CellFlags::UNDERLINE)),
        ("selected", cell(struck | CellFlags::SELECTION)),
    ];
    for (row, (name, like)) in rows.into_iter().enumerate() {
        write(&mut grid, (row, 2), "struck gjpqy", like);
        write(&mut grid, (row, 18), name, cell(CellFlags::empty()));
    }
    write(&mut grid, (6, 2), "[", cell(struck));
    write(
        &mut grid,
        (6, 3),
        "secret",
        cell(struck | CellFlags::HIDDEN),
    );
    write(&mut grid, (6, 9), "]", cell(struck));
    write(&mut grid, (6, 18), "hidden", cell(CellFlags::empty()));
    write_wide(&mut grid, (7, 2), "日本語", colored(RED, BLUE, struck));
    write(&mut grid, (7, 18), "wide", cell(CellFlags::empty()));
    grid
}

/// Color emoji, each two cells wide: on the theme, on a painted
/// background, selected, dim and bold (they keep their colors),
/// underlined, struck, and hidden (not drawn). The last row has
/// plain text straight after each.
fn emoji_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
    let mut grid = grid_in(renderer, stage, (600.0, 400.0));
    let more = [
        ("dim and bold", cell(CellFlags::DIM | CellFlags::BOLD)),
        ("underlined", cell(CellFlags::UNDERLINE)),
        ("struck", cell(CellFlags::STRIKE)),
        ("hidden", colored(RED, BLUE, CellFlags::HIDDEN)),
    ];
    for (row, (name, like)) in three_backgrounds().into_iter().chain(more).enumerate() {
        write_wide(
            &mut grid,
            (row, 2),
            "\u{1F642}\u{1F680}\u{2705}\u{1F525}\u{1F389}",
            like,
        );
        write(&mut grid, (row, 16), name, cell(CellFlags::empty()));
    }
    for (index, face) in ["\u{1F642}", "\u{1F680}", "\u{2705}"]
        .into_iter()
        .enumerate()
    {
        let col = 2 + index * 5;
        write_wide(&mut grid, (7, col), face, cell(CellFlags::empty()));
        write(&mut grid, (7, col + 2), "ok", cell(CellFlags::empty()));
    }
    grid
}

/// Wide characters on painted backgrounds, dim text, hidden text,
/// struck text and emoji, and the cursor on each of them.
pub(crate) fn pane_cell_scenes(camera: &mut Camera) {
    type Grid = fn(&Renderer, Stage) -> TerminalGrid;
    let grids: [(&str, Grid); 7] = [
        ("pane-wide-half-erased", half_erased_grid),
        ("pane-wide-selected-in-part", part_selected_grid),
        ("pane-wide-on-colors", wide_grid),
        ("pane-dim", dim_grid),
        ("pane-hidden", hidden_grid),
        ("pane-struck", struck_grid),
        ("pane-emoji", emoji_grid),
    ];
    for (name, grid) in grids {
        camera.shot(name, |renderer, stage| {
            let grid = grid(renderer, stage);
            let origin = [stage.px(8.0), stage.px(42.0)];
            renderer.set_pane_grid(1, &grid, view(origin, false, false));
        });
    }
    let block = CursorStyle::Block;
    let cursors: [(&str, Grid, (usize, usize), CursorStyle); 8] = [
        ("cursor-on-wide-on-colors", wide_grid, (4, 1), block),
        (
            "cursor-on-wide-on-colors-right-half",
            wide_grid,
            (5, 1),
            block,
        ),
        (
            "cursor-on-wide-on-colors-underline",
            wide_grid,
            (5, 1),
            CursorStyle::Underline,
        ),
        ("cursor-on-wide-written-over", wide_grid, (4, 8), block),
        ("cursor-on-dim", dim_grid, (27, 3), block),
        ("cursor-on-hidden", hidden_grid, (4, 1), block),
        ("cursor-on-struck", struck_grid, (4, 3), block),
        ("cursor-on-emoji", emoji_grid, (5, 1), block),
    ];
    for (name, grid, cursor, how) in cursors {
        camera.shot(name, |renderer, stage| {
            let mut grid = grid(renderer, stage);
            grid.cursor = Some(cursor);
            renderer.set_cursor(how, true);
            let origin = [stage.px(8.0), stage.px(42.0)];
            renderer.set_pane_grid(1, &grid, view(origin, false, true));
        });
    }
}
