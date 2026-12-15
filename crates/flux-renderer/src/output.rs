//! Pane grid rendering — `set_pane_grid`.
//!
//! Takes one pane's `flux_types::TerminalGrid` and rebuilds that
//! pane's instances: per-cell backgrounds, glyphs, and the optional
//! shell cursor block. Handles the bottom-anchor y-shift in cooked mode.

use crate::atlas::GlyphStyle;
use crate::core::{CellInstance, color_matches};
use crate::renderer::Renderer;
use flux_types::{CellFlags, Color, TerminalGrid, num};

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

/// Blend a configurable tint over a cell's background — the tint's
/// own alpha channel is the blend strength; result is opaque.
fn blend_tint(bg: Color, tint: Color) -> Color {
    blend_over(bg, tint, tint.a)
}

/// Rows to shift a bottom-anchored grid down by.
///
/// Anchors on the LAST CONTENT ROW, not the raw cursor row: an inline
/// TUI (Claude Code's Ink prompts) parks its cursor on whichever row
/// is selected, and anchoring there made every arrow press shift the
/// whole frame — and pushed the UI's trailing lines below the output
/// area into the input bar (dogfood 2026-08-15, pain #23). The cursor
/// row still counts as content (a streaming command's cursor sits one
/// row past its output), so the anchor is the max of both. A grid
/// with no cursor keeps its rows in place (scrolled views).
fn bottom_anchor_shift(grid: &TerminalGrid, clear: Color) -> usize {
    let last_row = grid.rows.saturating_sub(1);
    let cursor_row = grid.cursor.map(|(_, r)| r);
    let content_row = last_content_row(grid, clear);
    let anchor_row = match (cursor_row, content_row) {
        (Some(c), Some(l)) => c.max(l),
        (Some(c), None) => c,
        (None, _) => last_row,
    };
    last_row.saturating_sub(anchor_row.min(last_row))
}

/// Last row that holds visible content: a non-blank character, or a
/// background differing from `clear` (a TUI's tinted-but-blank row is
/// content). None for an empty grid.
fn last_content_row(grid: &TerminalGrid, clear: Color) -> Option<usize> {
    (0..grid.rows).rev().find(|&row| {
        (0..grid.cols).any(|col| {
            let cell = grid.get(row, col);
            !matches!(cell.character, ' ' | '\0') || !color_matches(cell.bg, clear)
        })
    })
}

fn blend_over(bg: Color, tint: Color, alpha: f32) -> Color {
    Color::new(
        tint.r * alpha + bg.r * (1.0 - alpha),
        tint.g * alpha + bg.g * (1.0 - alpha),
        tint.b * alpha + bg.b * (1.0 - alpha),
        1.0,
    )
}

/// Frames a perimeter winner must hold before the padding adopts it —
/// keeps partial repaints (clear-then-redraw) from flickering the frame.
const ALT_BG_STABLE_FRAMES: u32 = 3;

fn quantize(color: Color) -> [u8; 4] {
    [
        num::u8_from_f32(color.r * 255.0),
        num::u8_from_f32(color.g * 255.0),
        num::u8_from_f32(color.b * 255.0),
        num::u8_from_f32(color.a * 255.0),
    ]
}

impl Renderer {
    /// Debounced perimeter-majority background for alt-screen padding.
    /// Commits a new color only when it (a) holds a strict majority of
    /// the perimeter and (b) has won for `ALT_BG_STABLE_FRAMES`
    /// consecutive frames — except the very first commit after entering
    /// the alt screen, which is immediate so vim doesn't flash the
    /// theme color on launch. No stable majority → theme background.
    fn debounced_edge_bg(&mut self, grid: &TerminalGrid) -> Color {
        let (winner, votes, total) = dominant_edge_bg_stats(grid);
        let key = quantize(winner);

        if self.alt_bg_candidate == Some(key) {
            self.alt_bg_streak = self.alt_bg_streak.saturating_add(1);
        } else {
            self.alt_bg_candidate = Some(key);
            self.alt_bg_streak = 1;
        }

        let has_majority = votes * 2 > total;
        let stable = self.alt_bg_streak >= ALT_BG_STABLE_FRAMES || self.alt_bg_committed.is_none();
        if has_majority && stable {
            self.alt_bg_committed = Some(winner);
        }

        self.alt_bg_committed.unwrap_or(self.clear_color)
    }
}

/// The most common cell background along the grid perimeter — what an
/// alt-screen program "means" by its background color, robust against
/// individually tinted rows (statuslines, highlighted entries, Claude
/// Code's prompt rows). The full perimeter (not just top/bottom rows)
/// keeps a single full-width statusline from tying the vote. Returns
/// `(winner, votes_for_winner, total_votes)` so callers can require a
/// strict majority.
fn dominant_edge_bg_stats(grid: &TerminalGrid) -> (Color, usize, usize) {
    let mut counts: std::collections::HashMap<[u8; 4], (usize, Color)> =
        std::collections::HashMap::new();
    let mut total = 0usize;
    let mut tally = |bg: Color| {
        counts.entry(quantize(bg)).or_insert((0, bg)).0 += 1;
        total += 1;
    };

    let last_row = grid.rows - 1;
    let last_col = grid.cols - 1;
    for col in 0..grid.cols {
        tally(grid.get(0, col).bg);
        if last_row > 0 {
            tally(grid.get(last_row, col).bg);
        }
    }
    // Side columns, excluding the corners already counted above.
    for row in 1..last_row.max(1) {
        tally(grid.get(row, 0).bg);
        if last_col > 0 {
            tally(grid.get(row, last_col).bg);
        }
    }

    counts
        .into_values()
        .max_by_key(|(count, _)| *count)
        .map_or_else(
            || (Color::new(0.0, 0.0, 0.0, 1.0), 0, total.max(1)),
            |(votes, color)| (color, votes, total),
        )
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
        let cell_w = self.atlas.cell_width;
        let cell_h = self.atlas.cell_height;
        let baseline = self.atlas.baseline_offset;
        let pad_x = view.origin[0];
        let pad_y = view.origin[1];

        let y_shift_rows = if view.bottom_anchor {
            bottom_anchor_shift(grid, self.clear_color)
        } else {
            0
        };
        self.pane_y_shift.insert(pane_id, y_shift_rows);
        let y_shift = num::f32_from_usize(y_shift_rows) * cell_h;

        // Padding / clear color policy:
        // - Alt screen: per `alt_bg_policy` — default syncs to the
        //   program's background (majority vote over the grid perimeter,
        //   NOT a single-cell sample: Claude Code tints individual rows
        //   and a corner sample flashed the padding) so vim et al fill
        //   the window edge-to-edge. Debounced: a new winner is only
        //   committed after a stable streak, and it must hold a true
        //   majority of the perimeter — else the theme bg is used.
        // - Cooked + scrolled into history: optional `scrolled_bg` tint
        //   as a "not at the live tail" cue.
        // - Otherwise: the user's theme background.
        if view.drives_clear_color {
            self.effective_clear_color = if !view.bottom_anchor && grid.rows > 0 && grid.cols > 0 {
                match self.alt_bg_policy {
                    crate::renderer::AltBgPolicy::Sync => self.debounced_edge_bg(grid),
                    crate::renderer::AltBgPolicy::Theme => self.clear_color,
                    crate::renderer::AltBgPolicy::Fixed(color) => color,
                }
            } else {
                // Leaving (or never on) the alt screen: reset the debounce
                // so the next alt-screen program starts a fresh election.
                self.alt_bg_candidate = None;
                self.alt_bg_streak = 0;
                self.alt_bg_committed = None;
                if grid.display_offset > 0
                    && let Some(scrolled) = self.scrolled_bg
                {
                    scrolled
                } else {
                    self.clear_color
                }
            };
        }

        let mut instances = self.pane_instances.remove(&pane_id).unwrap_or_default();
        instances.clear();
        // Cells whose bg matches the padding are skipped as an
        // optimization — only valid for the pane that owns the padding
        // color; every other pane paints all its cells.
        let clear = if view.drives_clear_color {
            self.effective_clear_color
        } else {
            Color::new(-1.0, -1.0, -1.0, 0.0)
        };

        // Draw the shell's cursor block first (so any underlying glyph paints on top).
        // Uses the full cell height so the cursor matches the line grid
        // uniformly regardless of which glyph sits under it.
        // Nothing may paint below the pane's grid area — not into the
        // input bar, not into a split neighbor.
        let pane_bottom = pad_y + num::f32_from_usize(grid.rows) * cell_h;

        // A blinking cursor in its off half is simply not there.
        let show_cursor = view.show_cursor && self.cursor_on;
        let mut late_cursor: Option<CellInstance> = None;
        if show_cursor
            && !grid.cursor_hidden
            && let Some((col, row)) = grid.cursor
            && pad_y + num::f32_from_usize(row) * cell_h + y_shift + cell_h <= pane_bottom + 0.5
        {
            let cursor_x = pad_x + num::f32_from_usize(col) * cell_w;
            let cursor_y = pad_y + num::f32_from_usize(row) * cell_h + y_shift;
            let cursor_color = self.ui.cursor;
            let (position, size) = self.cursor_rect(cursor_x, cursor_y);
            let cursor = CellInstance {
                position,
                size,
                glyph_uv: [0.0, 0.0, 0.0, 0.0],
                fg_color: [
                    cursor_color.r,
                    cursor_color.g,
                    cursor_color.b,
                    cursor_color.a,
                ],
                bg_color: [
                    cursor_color.r,
                    cursor_color.g,
                    cursor_color.b,
                    cursor_color.a,
                ],
                shape: [0.0; 4],
            };
            // A block goes under its character, which is then drawn
            // inverted on it. An underline goes over everything in
            // its cell — the cell's own background, the tail of a
            // `g` — or it would be painted out.
            if self.cursor_style == crate::CursorStyle::Block {
                instances.push(cursor);
            } else {
                late_cursor = Some(cursor);
            }
        }

        for row in 0..grid.rows {
            let row_y = pad_y + num::f32_from_usize(row) * cell_h + y_shift;
            if row_y + cell_h > pane_bottom + 0.5 {
                break; // shifted below the pane — clipped
            }
            for col in 0..grid.cols {
                let cell = grid.get(row, col);
                let cell_x = pad_x + num::f32_from_usize(col) * cell_w;
                let cell_y = row_y;
                // Only a block covers its character, which is then
                // drawn in the cursor's own text color.
                let is_under_cursor = show_cursor
                    && self.cursor_style == crate::CursorStyle::Block
                    && !grid.cursor_hidden
                    && grid.cursor == Some((col, row));

                // Selected cells get the selection tint blended over
                // their background — the flag comes from the terminal's
                // content-anchored selection, so it's already correct
                // for scrolled viewports.
                let cell_bg = if cell.flags.contains(CellFlags::SEARCH_MATCH) {
                    if cell.flags.contains(CellFlags::SEARCH_FOCUS) {
                        blend_tint(cell.bg, self.ui.search_focus)
                    } else {
                        blend_tint(cell.bg, self.ui.search_match)
                    }
                } else if cell.flags.contains(CellFlags::SELECTION) {
                    blend_tint(cell.bg, self.ui.selection)
                } else {
                    cell.bg
                };

                // Paint the cell's background across the whole cell rect
                // when it differs from the effective clear color. Skip the
                // cursor cell — the cursor block drawn earlier is already
                // filling that cell, and overdrawing it here would erase the
                // cursor and leave only the small inverted-color glyph rect.
                if !is_under_cursor && !color_matches(cell_bg, clear) {
                    instances.push(CellInstance {
                        position: [cell_x, cell_y],
                        size: [cell_w, cell_h],
                        glyph_uv: [0.0, 0.0, 0.0, 0.0],
                        fg_color: [cell_bg.r, cell_bg.g, cell_bg.b, cell_bg.a],
                        bg_color: [cell_bg.r, cell_bg.g, cell_bg.b, cell_bg.a],
                        shape: [0.0; 4],
                    });
                }

                // Underlined text (SGR 4), and links: a line under
                // the cell, in the text's own color.
                if cell.flags.contains(CellFlags::UNDERLINE) && !is_under_cursor {
                    let thick = (cell_h * 0.06).round().max(1.0);
                    let color = [cell.fg.r, cell.fg.g, cell.fg.b, cell.fg.a];
                    instances.push(CellInstance {
                        position: [cell_x, (cell_y + cell_h - thick * 2.0).round()],
                        size: [cell_w, thick],
                        glyph_uv: [0.0, 0.0, 0.0, 0.0],
                        fg_color: color,
                        bg_color: color,
                        shape: [0.0; 4],
                    });
                }
                if cell.character == ' ' || cell.character == '\0' {
                    continue;
                }

                // When a cell has no style flags, fall back to the config-
                // level default — this is how `[font] weight` / `style` act
                // as a terminal-wide baseline (matching iTerm's profile
                // "default font" behavior). When the shell or an alt-screen
                // program sets BOLD or ITALIC explicitly, those win, which
                // lets vim/nano render a differentiated statusline against
                // an italic-baseline welcome screen.
                let has_flags = cell.flags.intersects(CellFlags::BOLD | CellFlags::ITALIC);
                let style = if has_flags {
                    GlyphStyle::from_flags(
                        cell.flags.contains(CellFlags::BOLD),
                        cell.flags.contains(CellFlags::ITALIC),
                    )
                } else {
                    self.default_style
                };

                // When the shell cursor sits on a glyph, invert its colors so it
                // reads against the cursor block (already pushed above).
                let (fg, bg) = if is_under_cursor {
                    (self.ui.cursor_text, self.ui.cursor)
                } else {
                    (cell.fg, cell_bg)
                };
                self.render_glyph(
                    cell.character,
                    style,
                    cell_x,
                    cell_y,
                    baseline,
                    fg,
                    bg,
                    &mut instances,
                );
            }
        }

        instances.extend(late_cursor);

        // Floating block header (#28): pinned along the pane's top
        // edge while the block's own header rows are scrolled off.
        if let Some(sticky) = &grid.sticky_header {
            let bar_bg = if sticky.failed {
                self.ui.sticky_failed_bg
            } else {
                self.ui.sticky_bg
            };
            let fg = if sticky.failed {
                self.ui.sticky_failed_text
            } else {
                self.ui.sticky_text
            };
            let width = num::f32_from_usize(grid.cols) * cell_w;
            instances.push(CellInstance {
                position: [pad_x, pad_y],
                size: [width, cell_h],
                glyph_uv: [0.0, 0.0, 0.0, 0.0],
                fg_color: [bar_bg.r, bar_bg.g, bar_bg.b, bar_bg.a],
                bg_color: [bar_bg.r, bar_bg.g, bar_bg.b, bar_bg.a],
                shape: [0.0; 4],
            });
            let marker = if sticky.running { "… " } else { "❯ " };
            let text: String = marker.chars().chain(sticky.command.chars()).collect();
            let baseline = self.atlas.baseline_offset;
            let style = self.default_style;
            for (i, ch) in text.chars().enumerate() {
                if num::f32_from_usize(i + 1) * cell_w > width {
                    break;
                }
                if ch == ' ' {
                    continue;
                }
                let color = if i < marker.chars().count() {
                    self.ui.accent
                } else {
                    fg
                };
                self.render_glyph(
                    ch,
                    style,
                    pad_x + num::f32_from_usize(i) * cell_w,
                    pad_y,
                    baseline,
                    color,
                    bar_bg,
                    &mut instances,
                );
            }
        }

        self.pane_instances.insert(pane_id, instances);
        self.set_scrollbar(pane_id, grid, view);
        self.rebuild_combined_buffer();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_types::CellData;

    fn grid_with_bgs(rows: usize, cols: usize, default: Color) -> TerminalGrid {
        let mut grid = TerminalGrid::new(cols, rows);
        for r in 0..rows {
            for c in 0..cols {
                grid.set(
                    r,
                    c,
                    CellData {
                        bg: default,
                        ..CellData::default()
                    },
                );
            }
        }
        grid
    }

    #[test]
    fn uniform_background_wins_with_full_majority() {
        let bg = Color::new(0.1, 0.2, 0.3, 1.0);
        let grid = grid_with_bgs(24, 80, bg);
        let (winner, votes, total) = dominant_edge_bg_stats(&grid);
        assert_eq!(winner, bg);
        assert_eq!(votes, total);
    }

    #[test]
    fn single_tinted_corner_does_not_flip_the_padding() {
        let bg = Color::new(0.1, 0.2, 0.3, 1.0);
        let tint = Color::new(0.4, 0.3, 0.2, 1.0);
        let mut grid = grid_with_bgs(24, 80, bg);
        // A tinted element scrolled into the top-left corner (the old
        // single-cell sample would have adopted it).
        for c in 0..10 {
            grid.set(
                0,
                c,
                CellData {
                    bg: tint,
                    ..CellData::default()
                },
            );
        }
        let (winner, votes, total) = dominant_edge_bg_stats(&grid);
        assert_eq!(winner, bg);
        assert!(votes * 2 > total, "true background holds a majority");
    }

    #[test]
    fn statusline_bottom_row_does_not_outvote_normal_bg() {
        let bg = Color::new(0.1, 0.2, 0.3, 1.0);
        let status = Color::new(0.5, 0.5, 0.5, 1.0);
        let mut grid = grid_with_bgs(24, 80, bg);
        // vim-style full-width statusline on the bottom row: 80 status
        // cells vs 80 top-row cells + 44 side-column cells of Normal —
        // Normal must win decisively.
        for c in 0..80 {
            grid.set(
                23,
                c,
                CellData {
                    bg: status,
                    ..CellData::default()
                },
            );
        }
        let (winner, votes, total) = dominant_edge_bg_stats(&grid);
        assert_eq!(winner, bg);
        assert!(votes * 2 > total);
    }

    #[test]
    fn even_split_has_no_majority() {
        let a = Color::new(0.1, 0.2, 0.3, 1.0);
        let b = Color::new(0.5, 0.5, 0.5, 1.0);
        // Two-row grid: top row all `a`, bottom row all `b` — a 50/50
        // perimeter (sides contribute nothing on a 2-row grid). Neither
        // color may claim a strict majority, so the debounce falls back
        // to the theme background.
        let mut grid = grid_with_bgs(2, 40, a);
        for c in 0..40 {
            grid.set(
                1,
                c,
                CellData {
                    bg: b,
                    ..CellData::default()
                },
            );
        }
        let (_, votes, total) = dominant_edge_bg_stats(&grid);
        assert!(votes * 2 <= total, "no strict majority on an even split");
    }
}

#[cfg(test)]
mod anchor_tests {
    use super::*;
    use flux_types::CellData;

    const CLEAR: Color = Color::new(0.1, 0.1, 0.2, 1.0);

    fn grid_with(
        rows: usize,
        content: &[(usize, &str)],
        cursor: Option<(usize, usize)>,
    ) -> TerminalGrid {
        let mut grid = TerminalGrid::new(40, rows);
        for cell in &mut grid.cells {
            cell.bg = CLEAR;
        }
        for &(row, text) in content {
            for (col, ch) in text.chars().enumerate() {
                grid.set(
                    row,
                    col,
                    CellData {
                        character: ch,
                        fg: Color::default(),
                        bg: CLEAR,
                        flags: CellFlags::empty(),
                    },
                );
            }
        }
        grid.cursor = cursor;
        grid
    }

    /// The Claude Code trust-prompt scenario: a 6-row inline UI with
    /// the cursor parked on the selected menu row. The shift must pin
    /// the UI's LAST line to the bottom and stay put as the cursor
    /// moves between menu rows — anchoring on the cursor made every
    /// arrow press jump the frame and bled the trailing lines into
    /// the input bar.
    #[test]
    fn tui_anchor_is_stable_across_cursor_movement_and_never_overflows() {
        let ui: &[(usize, &str)] = &[
            (0, "Accessing workspace:"),
            (2, "> 1. Yes, I trust this folder"),
            (3, "  2. No, exit"),
            (5, "Enter to confirm - Esc to cancel"),
        ];
        let on_row2 = bottom_anchor_shift(&grid_with(24, ui, Some((0, 2))), CLEAR);
        let on_row3 = bottom_anchor_shift(&grid_with(24, ui, Some((0, 3))), CLEAR);
        assert_eq!(
            on_row2, on_row3,
            "moving the selection must not move the frame"
        );
        // Last content row (5) lands on the bottom row (23): shift 18,
        // and rows 0..=5 all stay inside the 24-row area.
        assert_eq!(on_row2, 18);
    }

    #[test]
    fn streaming_output_still_anchors_on_the_cursor_row() {
        // `ls` printed rows 0..=1; the shell cursor sits on blank row 2.
        let grid = grid_with(24, &[(0, "a"), (1, "b")], Some((0, 2)));
        assert_eq!(
            bottom_anchor_shift(&grid, CLEAR),
            21,
            "cursor row hugs the bottom"
        );
    }

    #[test]
    fn tinted_blank_rows_count_as_content() {
        let mut grid = grid_with(24, &[(0, "x")], Some((0, 0)));
        // A TUI paints row 4 with a tinted background and no glyphs.
        for col in 0..grid.cols {
            let mut cell = *grid.get(4, col);
            cell.bg = Color::new(0.5, 0.2, 0.2, 1.0);
            grid.set(4, col, cell);
        }
        assert_eq!(
            bottom_anchor_shift(&grid, CLEAR),
            19,
            "tinted row 4 is the anchor"
        );
    }

    #[test]
    fn empty_grid_and_no_cursor_cases() {
        let empty = grid_with(24, &[], Some((0, 0)));
        assert_eq!(
            bottom_anchor_shift(&empty, CLEAR),
            23,
            "cursor row 0 anchors"
        );
        let scrolled = grid_with(24, &[(0, "x")], None);
        assert_eq!(
            bottom_anchor_shift(&scrolled, CLEAR),
            0,
            "no cursor → no shift"
        );
    }
}
