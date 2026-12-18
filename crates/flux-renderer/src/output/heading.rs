//! The headings Flux draws over blocks' commands ([`Heading`]): a thin
//! line over each, where its block starts, then the folder, the
//! branch, the changes, how it ended and the time, each in its color
//! from the theme, in the terminal's family, upright, at the UI's
//! size. The terminal's line spacing, weight and slant do not reach
//! them; a part past the pane's right edge is left off.

use flux_types::cells::str_cells;
use flux_types::{Color, Heading, Rect, TerminalGrid, num};

use super::PaneCells;
use crate::atlas::ui_line_height;
use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::footer::{FooterLook, change_runs};
use crate::ui::kit::{Canvas, cut_start_to_cells, measure};

/// The colors of the headings, resolved by the app from the theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadingLook {
    /// The folder, the branch and the changes: as the bottom row's.
    pub chips: FooterLook,
    /// How long the command took.
    pub time: Color,
    /// The code a failed command ended with, and the line over its
    /// block.
    pub failed: Color,
    /// The line over a block that did not fail.
    pub line: Color,
    /// The hovered block's dots, its menu's handle.
    pub dots: Color,
}

/// What `heading` shows after its folder, part by part, each part's
/// runs in their colors.
fn after_folder(heading: &Heading, look: &HeadingLook) -> Vec<Vec<(String, Color)>> {
    let mut parts = Vec::new();
    if let Some(branch) = &heading.branch {
        parts.push(vec![(format!("git:({branch})"), look.chips.branch)]);
    }
    if let Some(changes) = &heading.changes {
        parts.push(change_runs(changes, &look.chips));
    }
    if let Some(code) = heading.failed {
        parts.push(vec![(format!("\u{2718} {code}"), look.failed)]);
    }
    if let Some(time) = &heading.time {
        parts.push(vec![(time.clone(), look.time)]);
    }
    parts
}

/// What `heading` shows, part by part: its folder, cut from its
/// start as the bottom row cuts it to what the parts after it leave
/// of `room` (a cell of the code face `cell` wide, `gap` between two
/// parts), its last names after a `…`; then [`after_folder`]. A
/// folder left no room for a name goes, and the rest is drawn.
fn fitted(
    heading: &Heading,
    look: &HeadingLook,
    room: f32,
    (cell, gap): (f32, f32),
) -> Vec<Vec<(String, Color)>> {
    let rest = after_folder(heading, look);
    let Some(folder) = &heading.folder else {
        return rest;
    };
    let after: f32 = rest
        .iter()
        .map(|part| {
            let cells: usize = part.iter().map(|(text, _)| str_cells(text)).sum();
            num::f32_from_usize(cells) * cell + gap
        })
        .sum();
    let cells = num::usize_from_f32(((room - after) / cell).floor());
    let cut = cut_start_to_cells(folder, cells);
    if str_cells(&cut) < 2 {
        return rest;
    }
    std::iter::once(vec![(cut, look.chips.folder)])
        .chain(rest)
        .collect()
}

/// A row a heading is drawn on: from `x` to `right`, from `top`,
/// `height` tall.
#[derive(Debug, Clone, Copy)]
pub(super) struct HeadingRow {
    pub x: f32,
    pub right: f32,
    pub top: f32,
    pub height: f32,
}

impl Renderer {
    /// Draw `grid`'s headings on their rows of `pane`, `cols` cells
    /// wide, in `look`'s colors.
    pub(super) fn headings(
        &mut self,
        grid: &TerminalGrid,
        pane: &PaneCells,
        look: &HeadingLook,
        instances: &mut Vec<CellInstance>,
    ) {
        if grid.headings.is_empty() {
            return;
        }
        let ui = self.ui.clone();
        let right = pane.x + num::f32_from_usize(grid.cols) * pane.cell_w;
        let mut canvas = self.canvas(&ui, instances);
        for heading in &grid.headings {
            let top = pane.row_y(heading.row);
            if top + pane.cell_h > pane.bottom + 0.5 {
                continue;
            }
            let row = HeadingRow {
                x: pane.x,
                right,
                top,
                height: pane.cell_h,
            };
            draw_heading(&mut canvas, heading, look, row);
        }
    }
}

/// Draw `heading` on `row`: a line along its top, red when the
/// command failed, then its parts, centred in the row, in `look`'s
/// colors, the folder cut to the room the others leave, and as many
/// as fit.
pub(super) fn draw_heading(
    canvas: &mut Canvas<'_>,
    heading: &Heading,
    look: &HeadingLook,
    row: HeadingRow,
) {
    let size = canvas.px(measure::LABEL_PT);
    let gap = canvas.px(measure::FOOTER_GAP);
    let thick = canvas.hairline();
    let line = if heading.failed.is_some() {
        look.failed
    } else {
        look.line
    };
    canvas.fill(
        Rect::new(row.x, row.top.round(), row.right - row.x, thick),
        line,
    );
    let y = (row.top + (row.height - ui_line_height(size)) / 2.0).round();
    let cell = canvas.code("0", size).width;
    let mut x = row.x;
    'parts: for part in fitted(heading, look, row.right - row.x, (cell, gap)) {
        for (text, color) in part {
            let line = canvas.code(&text, size);
            if x + line.width > row.right {
                break 'parts;
            }
            canvas.draw(&line, x, y, color);
            x += line.width;
        }
        x += gap;
    }
}

#[cfg(test)]
mod tests {
    use flux_types::{Color, Heading};

    use super::{HeadingLook, fitted};

    const GRAY: Color = Color::new(0.5, 0.5, 0.5, 1.0);

    /// The words of each part [`fitted`] keeps of `heading` in `cells`
    /// cells of one pixel, with no gap between parts.
    fn kept(heading: &Heading, cells: usize) -> Vec<String> {
        let look = HeadingLook {
            chips: crate::ui::footer::tests_look(),
            time: GRAY,
            failed: GRAY,
            line: GRAY,
            dots: GRAY,
        };
        let room = flux_types::num::f32_from_usize(cells);
        fitted(heading, &look, room, (1.0, 0.0))
            .into_iter()
            .map(|part| part.into_iter().map(|(text, _)| text).collect())
            .collect()
    }

    /// A folder longer than its row keeps its last names, after a `…`,
    /// in what the branch and the time leave; one left no room for a
    /// name goes, and they are drawn. Wrong build: a long folder kept
    /// whole, and so nothing drawn after it.
    #[test]
    fn a_long_folder_is_cut_from_its_start_to_the_room_left() {
        let heading = Heading {
            folder: Some("/a/long/way/down/flux".into()),
            branch: Some("main".into()),
            time: Some("2ms".into()),
            ..Heading::default()
        };
        // git:(main) and 2ms: 10 and 3 cells.
        assert_eq!(
            kept(&heading, 40),
            ["/a/long/way/down/flux", "git:(main)", "2ms"]
        );
        assert_eq!(kept(&heading, 19), ["…/flux", "git:(main)", "2ms"]);
        assert_eq!(kept(&heading, 14), ["git:(main)", "2ms"]);
    }
}
