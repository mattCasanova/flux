//! Per-pane input bars — the prompt area at the bottom of each cooked
//! pane (per-split input, 2026-08-23). Claude-style box: a rule above
//! AND below the editor lines, so the input reads as its own region
//! with breathing room before the window edge. `❯ ` prompt prefix
//! (`  ` continuation indent for multi-line); the focused pane's bar
//! carries the block cursor, unfocused bars draw dim. Alt-screen panes
//! have no bar (their pane's `chrome_rows` is 0).

use crate::core::CellInstance;
use crate::renderer::Renderer;
use flux_types::num;

/// Prompt prefix for line 0.
const PROMPT: &str = "❯ ";
/// Continuation indent for lines 1+. Same width as the prompt so
/// columns stay aligned.
const CONTINUATION: &str = "  ";
/// Character width of both prefixes (must match). Public so the app
/// can place things (the autocomplete popup) under the cursor column.
pub const PREFIX_CHARS: usize = 2;

/// One pane's input bar, positioned by the app's layout.
#[derive(Debug, Clone)]
pub struct InputBar {
    /// Top-left pixel of the bar (divider row).
    pub origin: [f32; 2],
    /// Bar width in pixels (the pane's width).
    pub width: f32,
    /// Editor buffer (may hold `\n`).
    pub text: String,
    /// Cursor `(row, col)` in character coordinates — Some only on the
    /// focused pane's bar.
    pub cursor: Option<(usize, usize)>,
    /// Colors for parts of `text`, by character position (newlines
    /// counted). Empty for one plain color.
    pub paint: Vec<InputPaint>,
}

/// How to draw characters `start..end` of an input bar's text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputPaint {
    /// Index of the first character painted.
    pub start: usize,
    /// Index one past the last character painted.
    pub end: usize,
    /// `None` keeps the bar's own text color.
    pub color: Option<flux_types::Color>,
    /// Draw a line under these characters.
    pub underline: bool,
}

impl Renderer {
    /// Rebuild every pane's input bar.
    pub fn set_input_bars(&mut self, bars: &[InputBar]) {
        let cell_w = self.atlas.cell_width;
        let cell_h = self.atlas.cell_height;
        let baseline = self.atlas.baseline_offset;
        let style = self.default_style;

        let mut instances = std::mem::take(&mut self.input_instances);
        instances.clear();

        let divider_color = self.ui.input_rule;
        let prompt_color = self.ui.input_prompt;
        let fg_color = self.ui.input_text;
        let dim_color = self.ui.input_dim;
        let bg_color = self.clear_color;
        let cursor_color = self.ui.cursor;

        for bar in bars {
            let [bar_x, bar_y] = bar.origin;
            let focused = bar.cursor.is_some();
            let lines: Vec<&str> = bar.text.split('\n').collect();
            let max_cols = num::usize_from_f32(bar.width / cell_w);

            // Rules above and below the editor lines — the input reads
            // as a bordered box (Claude-style).
            let divider_thickness = 1.0;
            let line_count = lines.len().max(1);
            let rule = |y: f32, instances: &mut Vec<CellInstance>| {
                instances.push(CellInstance {
                    position: [bar_x, y - divider_thickness * 0.5],
                    size: [bar.width.max(0.0), divider_thickness],
                    glyph_uv: [0.0, 0.0, 0.0, 0.0],
                    fg_color: [
                        divider_color.r,
                        divider_color.g,
                        divider_color.b,
                        divider_color.a,
                    ],
                    bg_color: [
                        divider_color.r,
                        divider_color.g,
                        divider_color.b,
                        divider_color.a,
                    ],
                    shape: [0.0; 4],
                });
            };
            rule(bar_y + cell_h * 0.5, &mut instances);
            rule(
                bar_y + num::f32_from_usize(1 + line_count) * cell_h + cell_h * 0.5,
                &mut instances,
            );

            let (prompt_fg, text_fg) = if focused {
                (prompt_color, fg_color)
            } else {
                (dim_color, dim_color)
            };

            // The paint for each character of the whole text.
            let mut painted: Vec<(Option<flux_types::Color>, bool)> = Vec::new();
            if focused && !bar.paint.is_empty() {
                painted.resize(bar.text.chars().count(), (None, false));
                for paint in &bar.paint {
                    let end = paint.end.min(painted.len());
                    for slot in painted.iter_mut().take(end).skip(paint.start) {
                        *slot = (paint.color, paint.underline);
                    }
                }
            }
            // Where each line starts in that text.
            let mut line_start = 0;

            for (line_idx, line_text) in lines.iter().enumerate() {
                let line_y = bar_y + num::f32_from_usize(1 + line_idx) * cell_h;
                let prefix = if line_idx == 0 { PROMPT } else { CONTINUATION };

                for (i, ch) in prefix.chars().enumerate() {
                    if i >= max_cols {
                        break;
                    }
                    let x = bar_x + num::f32_from_usize(i) * cell_w;
                    if ch != ' ' {
                        self.render_glyph(
                            ch,
                            style,
                            x,
                            line_y,
                            baseline,
                            prompt_fg,
                            bg_color,
                            &mut instances,
                        );
                    }
                }

                // Cursor block — pushed before the glyph so the glyph
                // paints on top with inverted colors.
                let cursor_here = bar
                    .cursor
                    .filter(|&(row, _)| row == line_idx && self.cursor_on);
                let block = self.cursor_style == crate::CursorStyle::Block;
                let mut late_cursor: Option<CellInstance> = None;
                if let Some((_, cursor_col)) = cursor_here {
                    let cx = bar_x + num::f32_from_usize(PREFIX_CHARS + cursor_col) * cell_w;
                    let (position, size) = self.cursor_rect(cx, line_y);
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
                    // A block goes under its character; an underline
                    // over it, or a letter's tail would cut it.
                    if block {
                        instances.push(cursor);
                    } else {
                        late_cursor = Some(cursor);
                    }
                }

                for (i, ch) in line_text.chars().enumerate() {
                    if PREFIX_CHARS + i >= max_cols {
                        break;
                    }
                    let x = bar_x + num::f32_from_usize(PREFIX_CHARS + i) * cell_w;
                    let (color, underline) = painted
                        .get(line_start + i)
                        .copied()
                        .unwrap_or((None, false));
                    let own = color.unwrap_or(text_fg);
                    if underline && cursor_here.is_none_or(|(_, col)| col != i) {
                        // A line one pixel thick under the cell's text.
                        let c = [own.r, own.g, own.b, own.a];
                        instances.push(CellInstance {
                            position: [x, (line_y + cell_h - 2.0).round()],
                            size: [cell_w, 1.0],
                            glyph_uv: [0.0, 0.0, 0.0, 0.0],
                            fg_color: c,
                            bg_color: c,
                            shape: [0.0; 4],
                        });
                    }
                    if ch == ' ' {
                        continue;
                    }
                    let is_under_cursor = block && cursor_here.is_some_and(|(_, col)| col == i);
                    let (fg, bg) = if is_under_cursor {
                        (self.ui.cursor_text, cursor_color)
                    } else {
                        (own, bg_color)
                    };
                    self.render_glyph(ch, style, x, line_y, baseline, fg, bg, &mut instances);
                }
                instances.extend(late_cursor);
                // The newline is a character of the text too.
                line_start += line_text.chars().count() + 1;
            }
        }

        self.input_instances = instances;
        self.rebuild_combined_buffer();
    }
}
