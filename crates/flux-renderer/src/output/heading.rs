//! The headings Flux draws over blocks' commands ([`Heading`]): a thin
//! line over each, where its block starts, then the folder, the
//! branch, the changes, how it ended and the time, each in its color
//! from the theme, in the terminal's family, upright, at the UI's
//! size. The terminal's line spacing, weight and slant do not reach
//! them; a part past the pane's right edge is left off.

use flux_types::{Color, Heading, Rect, TerminalGrid};

use super::PaneCells;
use crate::atlas::ui_line_height;
use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::footer::{FooterLook, change_runs};
use crate::ui::kit::{Canvas, measure};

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

/// What `heading` shows, part by part, each part's runs in their
/// colors.
fn parts(heading: &Heading, look: &HeadingLook) -> Vec<Vec<(String, Color)>> {
    let mut parts = Vec::new();
    if let Some(folder) = &heading.folder {
        parts.push(vec![(folder.clone(), look.chips.folder)]);
    }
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
        let right = pane.x + flux_types::num::f32_from_usize(grid.cols) * pane.cell_w;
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
/// colors, as many as fit.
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
    let mut x = row.x;
    'parts: for part in parts(heading, look) {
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
