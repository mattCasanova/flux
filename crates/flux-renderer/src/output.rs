//! Pane grid rendering — `set_pane_grid`.
//!
//! Takes one pane's `flux_types::TerminalGrid` and rebuilds that
//! pane's instances: per-cell backgrounds, glyphs, and the optional
//! shell cursor block. Handles the bottom-anchor y-shift in cooked mode.

mod anchor;
mod cell;
mod padding;
mod ruled;
mod snap;

pub(crate) use padding::PaddingVote;

use crate::atlas::GlyphStyle;
use crate::core::{CellInstance, color_matches};
use crate::renderer::{CursorStyle, Renderer};
use anchor::bottom_anchor_shift;
use cell::{cells_wide, cut_wide, first_col, shows_text, text_color};
use flux_types::{
    CellData, CellFlags, Color, StickyHeader, TerminalGrid, UiColors, cells, num, tinted,
};

/// Where and how one pane's grid is painted.
#[derive(Debug, Clone, Copy)]
pub struct PaneView {
    /// Top-left pixel of the pane's cell (0,0).
    pub origin: [f32; 2],
    /// Bottom-anchor rows on the cursor/anchor row (cooked mode).
    pub bottom_anchor: bool,
    /// Draw the shell's cursor block.
    pub show_cursor: bool,
    /// This pane decides the window padding color (alt-screen sync,
    /// scrolled tint). Exactly one pane per frame should.
    pub drives_clear_color: bool,
}

/// What every row of one pane's grid is drawn with: where the pane
/// is, the cell's size, and what does not change from cell to cell.
struct PaneCells {
    /// Top-left pixel of the pane's cell (0,0), and how far down its
    /// rows are shifted (a bottom-anchored grid).
    x: f32,
    top: f32,
    y_shift: f32,
    cell_w: f32,
    cell_h: f32,
    baseline: f32,
    /// Nothing may paint below this: not into the input bar, not
    /// into a split neighbor.
    bottom: f32,
    /// A cell whose background is this color is not painted: it is
    /// the window's own.
    clear: Color,
    /// Where the line under underlined text and the line through
    /// struck text go, and how thick they are.
    lines: crate::atlas::TextLines,
    /// How thick a light box drawing line is, in whole pixels: the
    /// same in every cell of the pane.
    light: u32,
    /// The cell (col, row) a block cursor starts on, if one is shown.
    block_cursor: Option<(usize, usize)>,
}

/// Where a row of a pane is drawn to: its cells, and what goes over
/// all of them: the lines under and through its text, and the glyphs
/// of a cell of several code points, which may be wider than their
/// cell (a sign asked for as an emoji) and would be cut by the next
/// cell's background.
struct RowOut<'a> {
    cells: &'a mut Vec<CellInstance>,
    lines: Vec<CellInstance>,
}

/// Where one character of a row is drawn: its top-left pixel, how
/// many cells it covers, and whether a block cursor is under it.
#[derive(Clone, Copy)]
struct CellAt<'a> {
    x: f32,
    y: f32,
    span: usize,
    under_cursor: bool,
    /// The cell before holds a wide character that has only its own
    /// cell (its second half was erased), so its glyph runs on over
    /// this one and has to be painted out.
    after_cut_wide: bool,
    /// All the cell's code points, when it holds more than its one
    /// character: they are shaped and drawn together.
    joined: Option<&'a str>,
}

impl PaneCells {
    /// The top of row `row`, in pixels.
    #[inline]
    fn row_y(&self, row: usize) -> f32 {
        self.top + num::f32_from_usize(row) * self.cell_h + self.y_shift
    }
}

/// The tint laid over a cell: a search match's (the focused match's
/// own), else the selection's, else none. (The flags come from the
/// terminal's content-anchored selection, so they are already right
/// for a scrolled view.)
#[inline]
const fn cell_tint(cell: &CellData, ui: &UiColors) -> Option<Color> {
    if cell.flags.contains(CellFlags::SEARCH_MATCH) {
        if cell.flags.contains(CellFlags::SEARCH_FOCUS) {
            Some(ui.search_focus)
        } else {
            Some(ui.search_match)
        }
    } else if cell.flags.contains(CellFlags::SELECTION) {
        Some(ui.selection)
    } else {
        None
    }
}

/// A cell's background: its own, with its tint (see [`cell_tint`])
/// over it at the tint's own alpha.
#[inline]
fn tinted_bg(cell: &CellData, ui: &UiColors) -> Color {
    match cell_tint(cell, ui) {
        Some(tint) => tinted(cell.bg, tint),
        None => cell.bg,
    }
}

impl Renderer {
    /// Render a terminal grid — each cell at its grid position.
    ///
    /// The grid is bottom-anchored on the shell's cursor row: whichever row
    /// the shell is currently writing to is placed at the bottom of the
    /// output area, and earlier rows stack above it. Before the shell has
    /// produced enough output to fill the grid, the top of the output area
    /// is just blank. Once the shell overflows the grid and `alacritty_terminal`
    /// starts scrolling, the anchor is at row `rows-1` and behavior matches a
    /// normal top-anchored terminal.
    ///
    /// The shell's own cursor block is drawn only when `view.show_cursor`
    /// (the PTY owns the keyboard); at the prompt Flux's input editor
    /// owns cursor display.
    ///
    /// Render one pane's grid at `view.origin`. Instances are kept per
    /// pane so several panes can be on screen; the pane's row shift is
    /// remembered for mouse mapping. Only the pane with
    /// `drives_clear_color` decides the window's padding color.
    pub fn set_pane_grid(&mut self, pane_id: u64, grid: &TerminalGrid, view: PaneView) {
        let y_shift_rows = if view.bottom_anchor {
            bottom_anchor_shift(grid, self.clear_color)
        } else {
            0
        };
        self.pane_y_shift.insert(pane_id, y_shift_rows);
        if view.drives_clear_color {
            self.effective_clear_color = self.padding_color(grid, view.bottom_anchor);
        }
        // A blinking cursor in its off half is simply not there.
        let shown = view.show_cursor && self.cursor_on && !grid.cursor_hidden;
        // A cursor on the second half of a wide character is on the
        // character: it starts a column back and covers both cells.
        let cursor_cell = grid
            .cursor
            .filter(|_| shown)
            .map(|(col, row)| (first_col(grid, row, col), row));
        let block = self.cursor_style == CursorStyle::Block;
        // Only a block covers its character.
        let block_cursor = cursor_cell.filter(|_| block);
        let pane = self.pane_cells(grid, view, y_shift_rows, block_cursor);

        let mut instances = self.pane_instances.remove(&pane_id).unwrap_or_default();
        instances.clear();
        let mut lines = Vec::new();
        // A block cursor goes under its character, which is then
        // drawn inverted on it. An underline goes over everything in
        // its cell — the cell's own background, the tail of a `g` —
        // or it would be painted out.
        let cursor = cursor_cell.and_then(|(col, row)| {
            let span = cells_wide(grid, row, col);
            self.pane_cursor((col, row), span, &pane)
        });
        instances.extend(cursor.filter(|_| block));
        for row in 0..grid.rows {
            let row_y = pane.row_y(row);
            if row_y + pane.cell_h > pane.bottom + 0.5 {
                break; // shifted below the pane — clipped
            }
            let mut out = RowOut {
                cells: &mut instances,
                lines: std::mem::take(&mut lines),
            };
            self.pane_row(grid, row, &pane, &mut out);
            lines = out.lines;
            // Over every cell of the row: a glyph's box is painted
            // with its background and would cut a line drawn first,
            // or a glyph that runs on from the cell before.
            instances.append(&mut lines);
        }
        instances.extend(cursor.filter(|_| !block));
        if let Some(sticky) = &grid.sticky_header {
            self.sticky_header(sticky, view.origin, grid.cols, &mut instances);
        }

        self.pane_instances.insert(pane_id, instances);
        self.set_scrollbar(pane_id, grid, view);
        self.rebuild_combined_buffer();
    }

    /// What the rows of `grid` are drawn with, its rows shifted down
    /// by `y_shift_rows`. `block_cursor` is the cell a block cursor
    /// covers, if one is shown.
    fn pane_cells(
        &self,
        grid: &TerminalGrid,
        view: PaneView,
        y_shift_rows: usize,
        block_cursor: Option<(usize, usize)>,
    ) -> PaneCells {
        let cell_h = self.atlas.cell_height;
        let [x, top] = view.origin;
        PaneCells {
            x,
            top,
            y_shift: num::f32_from_usize(y_shift_rows) * cell_h,
            cell_w: self.atlas.cell_width,
            cell_h,
            baseline: self.atlas.baseline_offset,
            bottom: top + num::f32_from_usize(grid.rows) * cell_h,
            // Cells whose bg matches the padding are skipped as an
            // optimization — only valid for the pane that owns the
            // padding color; every other pane paints all its cells.
            clear: if view.drives_clear_color {
                self.effective_clear_color
            } else {
                Color::new(-1.0, -1.0, -1.0, 0.0)
            },
            lines: self.atlas.text_lines,
            light: snap::light_stroke(self.atlas.cell_width),
            block_cursor,
        }
    }

    /// The shell's cursor on the cell `cell` (col, row), if that is
    /// inside the pane: the full cell height (or a bar along its
    /// foot), so it matches the line grid whatever glyph sits under
    /// it, and `span` cells wide, so it covers a wide character.
    fn pane_cursor(
        &self,
        cell: (usize, usize),
        span: usize,
        pane: &PaneCells,
    ) -> Option<CellInstance> {
        let (col, row) = cell;
        let y = pane.row_y(row);
        let inside = y + pane.cell_h <= pane.bottom + 0.5;
        if !inside {
            return None;
        }
        let x = pane.x + num::f32_from_usize(col) * pane.cell_w;
        let (position, [width, height]) = self.cursor_rect(x, y);
        let size = [width * num::f32_from_usize(span), height];
        Some(CellInstance::solid(position, size, self.ui.cursor))
    }

    /// Row `row` of a pane's grid, a character at a time. A wide
    /// character is drawn once, over both its cells: its second cell
    /// is not drawn after it, or that cell's background would cover
    /// the character's right half.
    fn pane_row(
        &mut self,
        grid: &TerminalGrid,
        row: usize,
        pane: &PaneCells,
        out: &mut RowOut<'_>,
    ) {
        let y = pane.row_y(row);
        // The column a block cursor starts in on this row, if it is here.
        let cursor_col = pane
            .block_cursor
            .and_then(|(col, on)| (on == row).then_some(col));
        let mut col = 0;
        let mut after_cut_wide = false;
        while col < grid.cols {
            let at = CellAt {
                x: pane.x + num::f32_from_usize(col) * pane.cell_w,
                y,
                span: cells_wide(grid, row, col),
                under_cursor: cursor_col == Some(col),
                after_cut_wide,
                joined: grid.joined_at(row, col),
            };
            self.pane_cell(grid.get(row, col), at, pane, out);
            after_cut_wide = cut_wide(grid, row, col);
            col += at.span;
        }
    }

    /// One character of a pane's grid: its background and its glyph,
    /// and, kept for the end of the row, the line under it if it is
    /// underlined and the line through it if it is struck.
    fn pane_cell(
        &mut self,
        cell: &CellData,
        at: CellAt<'_>,
        pane: &PaneCells,
        out: &mut RowOut<'_>,
    ) {
        let instances = &mut *out.cells;
        let width = pane.cell_w * num::f32_from_usize(at.span);
        let cell_bg = tinted_bg(cell, &self.ui);
        // Paint the background across the whole cell rect when it
        // differs from the effective clear color. Skip the cursor
        // cell — the cursor block drawn earlier is already filling
        // it, and overdrawing it here would erase the cursor and
        // leave only the small inverted-color glyph rect. After a
        // wide character cut to one cell the cell is painted
        // whatever its color (the cursor's, under the cursor), to
        // cover the half of the glyph that runs on over it.
        let behind = if at.under_cursor {
            self.ui.cursor
        } else {
            cell_bg
        };
        let shows_through = at.under_cursor || color_matches(cell_bg, pane.clear);
        if at.after_cut_wide || !shows_through {
            let size = [width, pane.cell_h];
            instances.push(CellInstance::solid([at.x, at.y], size, behind));
        }
        // When the shell cursor sits on a glyph, invert its colors so
        // it reads against the cursor block (already pushed above).
        let (fg, bg) = if at.under_cursor {
            (self.ui.cursor_text, self.ui.cursor)
        } else {
            (text_color(cell, cell_bg), cell_bg)
        };
        if shows_text(cell) {
            let style = self.cell_style(cell.flags);
            let baseline = pane.baseline;
            let character = cell.character;
            if let Some(text) = at.joined {
                let glyphs = self.joined_glyphs(text, style, [at.x, at.y], fg);
                out.lines.extend(glyphs);
            } else if let Some(solids) =
                pane.ruled(character, at, self.ruled_ink(cell, at, [fg, bg]))
            {
                instances.extend(solids);
            } else {
                self.render_glyph(character, style, at.x, at.y, baseline, fg, bg, instances);
            }
        }
        // Hidden text (SGR 8) shows its background and nothing else.
        if cell.flags.contains(CellFlags::HIDDEN) {
            return;
        }
        // Underlined text (SGR 4), links, and struck text (SGR 9): a
        // line in the text's own color (the cursor's text color under
        // a block cursor), placed from the baseline.
        let lines = pane.lines;
        let mut line = |top: f32| {
            let size = [width, lines.thick];
            out.lines.push(CellInstance::solid([at.x, top], size, fg));
        };
        if cell.flags.contains(CellFlags::UNDERLINE) {
            line(lines.underline_top(at.y, pane.baseline, pane.cell_h));
        }
        if cell.flags.contains(CellFlags::STRIKE) {
            line(lines.strike_top(at.y, pane.baseline, pane.cell_h));
        }
    }

    /// The colors a character drawn by rule is drawn in: `ink`, the
    /// text color and the background behind it, with the cell's tint
    /// (see [`cell_tint`]) laid over the text color as it is over the
    /// background, so a selected or matched `█`, which covers every
    /// pixel of its cell, shows it. Not under a block cursor, whose
    /// colors win.
    fn ruled_ink(&self, cell: &CellData, at: CellAt<'_>, ink: [Color; 2]) -> [Color; 2] {
        let [text, behind] = ink;
        match cell_tint(cell, &self.ui).filter(|_| !at.under_cursor) {
            Some(tint) => [tinted(text, tint), behind],
            None => ink,
        }
    }

    /// The style a cell's glyph is drawn in. When a cell has no style
    /// flags, fall back to the config-level default — this is how
    /// `[font] weight` / `style` act as a terminal-wide baseline
    /// (matching iTerm's profile "default font" behavior). When the
    /// shell or an alt-screen program sets BOLD or ITALIC explicitly,
    /// those win, which lets vim/nano render a differentiated
    /// statusline against an italic-baseline welcome screen.
    #[inline]
    fn cell_style(&self, flags: CellFlags) -> GlyphStyle {
        if flags.intersects(CellFlags::BOLD | CellFlags::ITALIC) {
            GlyphStyle::from_flags(
                flags.contains(CellFlags::BOLD),
                flags.contains(CellFlags::ITALIC),
            )
        } else {
            self.default_style
        }
    }

    /// Floating block header (#28): pinned along the pane's top edge
    /// (at `origin`, `cols` cells wide) while the block's own header
    /// rows are scrolled off.
    fn sticky_header(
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
        // A character stands after the cells of those before it: a
        // wide one takes two, as it does in the grid below.
        for at in cells::placed(&text) {
            if at.col + at.cells > cols {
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
    }
}
