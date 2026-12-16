//! Scenes of the line under underlined text and the line through
//! struck text, at three line heights: the lines go by the text's
//! baseline, so they are in the same place on the letters in each.

use super::panes::{cell, colored, grid_in, view, write, write_wide};
use crate::stage::{Camera, Stage};
use flux_renderer::{CursorStyle, GlyphStyle, Renderer};
use flux_types::{CellFlags, Color, TerminalGrid};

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
