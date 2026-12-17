//! The header that sticks to a pane's top edge (#28): a block's
//! command, drawn over the top row while the block's own header rows
//! are scrolled off above, and the block's dots at its right end
//! while the pointer is over the block. A block Flux heads sticks as
//! it shows: the terminal pins its header rows in the grid, and only
//! the rule under them is drawn here.

use flux_types::{Rect, StickyHeader, TerminalGrid, cells, num};

use super::dots::draw_dots;
use super::{PaneCells, PaneView};
use crate::core::CellInstance;
use crate::renderer::Renderer;

impl Renderer {
    /// Draw `grid`'s sticky header, if it has one, over the top of
    /// `pane`, drawn as `view` says. A block Flux heads has its header
    /// rows pinned in the grid, drawn as any rows are: a quiet rule
    /// under them parts them from the output they cover, unless the
    /// next block's heading, with a line of its own, is right against
    /// them.
    pub(super) fn pinned(
        &mut self,
        grid: &TerminalGrid,
        pane: &PaneCells,
        view: &PaneView,
        instances: &mut Vec<CellInstance>,
    ) {
        let Some(sticky) = &grid.sticky_header else {
            return;
        };
        if sticky.heading.is_none() {
            self.sticky_header(sticky, view.origin, grid.cols, instances);
            return;
        }
        let under = sticky.rows();
        if under == 0 {
            return;
        }
        // The foot of the last pinned row; the band may come after it,
        // and then the next row is not against it.
        let bottom = pane.row_y(under - 1) + pane.cell_h;
        let next_heading_against = grid.headings.iter().any(|next| next.row == under)
            && (pane.row_y(under) - bottom).abs() < 0.5;
        if bottom > pane.bottom + 0.5 || next_heading_against {
            return;
        }
        let ui = self.ui.clone();
        let mut canvas = self.canvas(&ui, instances);
        let rule = canvas.hairline();
        let right = pane.x + num::f32_from_usize(grid.cols) * pane.cell_w;
        canvas.fill(
            Rect::new(pane.x, bottom - rule, right - pane.x, rule),
            ui.input_rule,
        );
    }

    /// Draw `sticky` along the pane's top edge (at `origin`, `cols`
    /// cells wide). With its dots, the command stops before the last
    /// cell and the dots are drawn there.
    pub(super) fn sticky_header(
        &mut self,
        sticky: &StickyHeader,
        origin: [f32; 2],
        cols: usize,
        instances: &mut Vec<CellInstance>,
    ) {
        let (cell_w, cell_h) = (self.atlas.cell_width, self.atlas.cell_height);
        let [pad_x, pad_y] = origin;
        let (bar_bg, fg) = if sticky.failed {
            (self.ui.sticky_failed_bg, self.ui.sticky_failed_text)
        } else {
            (self.ui.sticky_bg, self.ui.sticky_text)
        };
        let width = num::f32_from_usize(cols) * cell_w;
        instances.push(CellInstance::solid([pad_x, pad_y], [width, cell_h], bar_bg));
        let marker = if sticky.running { "… " } else { "❯ " };
        let marker_chars = marker.chars().count();
        let text = format!("{marker}{}", sticky.command);
        let baseline = self.atlas.baseline_offset;
        let style = self.default_style;
        let dots_col = if sticky.dots {
            cols.checked_sub(1)
        } else {
            None
        };
        // The command's room: up to the dots, else the whole bar.
        let room = match dots_col {
            Some(col) => col,
            None => cols,
        };
        // A character stands after the cells of those before it: a
        // wide one takes two, as it does in the grid below.
        for at in cells::placed(&text) {
            if at.col + at.cells > room {
                break;
            }
            if at.character == ' ' {
                continue;
            }
            let color = if at.index < marker_chars {
                self.ui.accent
            } else {
                fg
            };
            let x = pad_x + num::f32_from_usize(at.col) * cell_w;
            self.render_glyph(
                at.character,
                style,
                x,
                pad_y,
                baseline,
                color,
                bar_bg,
                instances,
            );
        }
        if dots_col.is_some() {
            let ui = self.ui.clone();
            let mut canvas = self.canvas(&ui, instances);
            draw_dots(&mut canvas, pad_x + width, pad_y, cell_h, fg);
        }
    }
}
