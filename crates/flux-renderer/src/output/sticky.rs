//! The header that sticks to a pane's top edge (#28): a block's
//! command, drawn over the top row while the block's own header rows
//! are scrolled off above, and the block's dots in its last cell
//! while the pointer is over the block.

use flux_types::{StickyHeader, cells, num};

use crate::core::CellInstance;
use crate::renderer::Renderer;

/// The dots' character: as the grid shows them on a block's header.
const DOTS: char = '⋮';

impl Renderer {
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
        if let Some(col) = dots_col {
            let x = pad_x + num::f32_from_usize(col) * cell_w;
            self.render_glyph(DOTS, style, x, pad_y, baseline, fg, bar_bg, instances);
        }
    }
}
