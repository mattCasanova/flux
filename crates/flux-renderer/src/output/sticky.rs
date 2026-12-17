//! The header that sticks to a pane's top edge (#28): a block's
//! command, drawn over the top row while the block's own header rows
//! are scrolled off above, and the block's dots in its last cell
//! while the pointer is over the block. A block Flux heads sticks as
//! it shows: its heading over its command, on the pane's background.

use flux_types::{CellFlags, Color, Heading, Point, Rect, StickyHeader, TerminalGrid, cells, num};

use super::heading::{HeadingRow, draw_heading};
use super::{HeadingLook, PaneCells, PaneView};
use crate::core::CellInstance;
use crate::renderer::Renderer;

/// The dots' character: as the grid shows them on a block's header.
const DOTS: char = '⋮';

/// Where a pinned heading is drawn: on `pane`, `cols` cells wide, in
/// `look`'s colors, on the pane's own `background`; with a rule under
/// it unless the next block's line is there.
#[derive(Clone, Copy)]
pub(super) struct StickyPlace<'a> {
    pub pane: &'a PaneCells,
    pub cols: usize,
    pub look: &'a HeadingLook,
    pub background: Color,
    pub ruled: bool,
}

/// The first characters of `text` that fit in `room` cells.
fn fitting(text: &str, room: usize) -> String {
    cells::placed(text)
        .take_while(|at| at.col + at.cells <= room)
        .map(|at| at.character)
        .collect()
}

impl Renderer {
    /// Draw `grid`'s sticky header, if it has one, over the top of
    /// `pane`, drawn as `view` says.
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
        let Some(heading) = &sticky.heading else {
            self.sticky_header(sticky, view.origin, grid.cols, instances);
            return;
        };
        // The pane's own background: the window's, where its cells
        // are left unpainted.
        let background = if view.drives_clear_color {
            self.effective_clear_color
        } else {
            self.clear_color
        };
        // The next block's heading right under it has a line of its own.
        let under = sticky.rows();
        let place = StickyPlace {
            pane,
            cols: grid.cols,
            look: &view.headings,
            background,
            ruled: !grid.headings.iter().any(|next| next.row == under),
        };
        self.sticky_heading(sticky, heading, &place, instances);
    }

    /// Draw `sticky`, a block Flux heads with `heading`, over the top
    /// rows of the pane at `place`: the heading over the command in
    /// bold, as the block shows them, less the rows the next block's
    /// header has pushed out; then a quiet rule under it, parting it
    /// from the output it covers.
    pub(super) fn sticky_heading(
        &mut self,
        sticky: &StickyHeader,
        heading: &Heading,
        place: &StickyPlace<'_>,
        instances: &mut Vec<CellInstance>,
    ) {
        let StickyPlace {
            pane,
            cols,
            look,
            background,
            ruled,
        } = *place;
        let (cell_w, cell_h) = (pane.cell_w, pane.cell_h);
        let top = pane.row_y(0);
        let height = num::f32_from_usize(sticky.rows()) * cell_h;
        if height <= 0.0 || top + height > pane.bottom + 0.5 {
            return;
        }
        let right = pane.x + num::f32_from_usize(cols) * cell_w;
        let style = self.cell_style(CellFlags::BOLD);
        let plain = self.default_style;
        let ui = self.ui.clone();
        let mut canvas = self.canvas(&ui, instances);
        let rule = canvas.hairline();
        canvas.fill(Rect::new(pane.x, top, right - pane.x, height), background);
        if sticky.lift == 0 {
            let row = HeadingRow {
                x: pane.x,
                right,
                top,
                height: cell_h,
            };
            draw_heading(&mut canvas, heading, look, row);
        }
        let room = cols.saturating_sub(usize::from(sticky.dots));
        let command = Point::new(pane.x, top + height - cell_h);
        canvas.mono(
            &fitting(&sticky.command, room),
            style,
            command,
            ui.sticky_text,
        );
        if sticky.dots {
            let dots = Point::new(right - cell_w, top);
            canvas.mono(&DOTS.to_string(), plain, dots, ui.sticky_text);
        }
        if ruled {
            let under = Rect::new(pane.x, top + height - rule, right - pane.x, rule);
            canvas.fill(under, ui.input_rule);
        }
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
        if let Some(col) = dots_col {
            let x = pad_x + num::f32_from_usize(col) * cell_w;
            self.render_glyph(DOTS, style, x, pad_y, baseline, fg, bar_bg, instances);
        }
    }
}
