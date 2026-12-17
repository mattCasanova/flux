//! Scenes of the line under underlined text and the line through
//! struck text, at three line heights: the lines go by the text's
//! baseline, so they are in the same place on the letters in each.
//! And of cells that hold several code points: a letter and its
//! combining accent, a sign and its emoji selector.

use super::panes::{cell, colored, grid_in, view, write, write_wide};
use crate::stage::{Camera, Stage};
use flux_renderer::{CursorStyle, GlyphStyle, Renderer};
use flux_types::{CellData, CellFlags, Color, TerminalGrid, cells};

const RED: Color = Color::new(0.9, 0.3, 0.3, 1.0);
const BLUE: Color = Color::new(0.1, 0.2, 0.5, 1.0);

/// Text with tails and capitals underlined, struck, and both; the
/// same in italic and on a painted background; wide characters and
/// emoji with both lines. The cursor is on the first row's `g`.
fn lined_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
    let mut grid = grid_in(renderer, stage, (600.0, 500.0));
    let (under, struck) = (CellFlags::UNDERLINE, CellFlags::STRIKE);
    let rows = [
        ("underlined", cell(under)),
        ("struck", cell(struck)),
        ("both", cell(under | struck)),
        ("italic, both", cell(under | struck | CellFlags::ITALIC)),
        ("red on blue, both", colored(RED, BLUE, under | struck)),
    ];
    for (row, (name, like)) in rows.into_iter().enumerate() {
        write(&mut grid, (row, 2), "Ag gjpqy_|", like);
        write(&mut grid, (row, 14), name, cell(CellFlags::empty()));
    }
    let both = cell(under | struck);
    write_wide(
        &mut grid,
        (5, 2),
        "\u{65e5}\u{672c}\u{1F642}\u{1F680}",
        both,
    );
    write(&mut grid, (5, 14), "wide, both", cell(CellFlags::empty()));
    grid.cursor = Some((4, 0));
    grid
}

/// The same text at a line height of 0.5 (the lines stay inside
/// their cells), 1.2 and 4, with a block cursor on an underlined
/// letter.
pub(crate) fn text_line_scenes(camera: &mut Camera) {
    for (name, line_height) in [
        ("pane-lines-tight", 0.5),
        ("pane-lines", 1.2),
        ("pane-lines-loose", 4.0),
    ] {
        let stage = camera.stage;
        let mut renderer = camera.renderer_with("Menlo", line_height, GlyphStyle::Regular);
        let grid = lined_grid(&renderer, stage);
        renderer.set_cursor(CursorStyle::Block, true);
        let origin = [stage.px(8.0), stage.px(42.0)];
        renderer.set_pane_grid(1, &grid, view(origin, false, true));
        camera.snap(name, &renderer);
    }
}

/// Write `text` from (`row`, `col`) as a terminal would: a code
/// point of no width joins the cell before it.
fn write_joined(grid: &mut TerminalGrid, at: (usize, usize), text: &str, like: CellData) {
    let (row, mut col) = at;
    for character in text.chars() {
        if cells::char_cells(character) == 0 {
            grid.join(row, col.saturating_sub(1), &[character]);
        } else {
            write(grid, (row, col), &character.to_string(), like);
            col += 1;
        }
    }
}

/// Words written with combining accents (as macOS spells file
/// names), plain, bold italic, on a painted background and selected;
/// signs asked for as emoji, each with a space after it, beside the
/// same signs alone; and the cursor on an accented letter.
pub(crate) fn joined_scenes(camera: &mut Camera) {
    camera.shot("pane-joined", |renderer, stage| {
        let mut grid = grid_in(renderer, stage, (600.0, 400.0));
        let words = "cafe\u{301} nai\u{308}ve man\u{303}ana A\u{30a}";
        let rows = [
            ("accents", cell(CellFlags::empty())),
            ("bold italic", cell(CellFlags::BOLD | CellFlags::ITALIC)),
            ("red on blue", colored(RED, BLUE, CellFlags::UNDERLINE)),
            ("selected", cell(CellFlags::SELECTION)),
        ];
        for (row, (name, like)) in rows.into_iter().enumerate() {
            write_joined(&mut grid, (row, 2), words, like);
            write(&mut grid, (row, 26), name, cell(CellFlags::empty()));
        }
        let signs = "\u{2764}\u{fe0f} \u{2714}\u{fe0f} \u{2600}\u{fe0f} \u{26a0}\u{fe0f} ";
        write_joined(&mut grid, (4, 2), signs, cell(CellFlags::empty()));
        write(
            &mut grid,
            (4, 26),
            "asked for as emoji",
            cell(CellFlags::empty()),
        );
        let alone = "\u{2764} \u{2714} \u{2600} \u{26a0} ";
        write_joined(&mut grid, (5, 2), alone, cell(CellFlags::empty()));
        write(
            &mut grid,
            (5, 26),
            "the signs alone",
            cell(CellFlags::empty()),
        );
        grid.cursor = Some((5, 0));
        renderer.set_cursor(CursorStyle::Block, true);
        let origin = [stage.px(8.0), stage.px(42.0)];
        renderer.set_pane_grid(1, &grid, view(origin, false, true));
    });
}
