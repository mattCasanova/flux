//! Autocomplete popup rendering.
//!
//! Draws a floating list of candidates above the input bar cursor,
//! using the `popup_instances` vec. Selected row gets a highlight bg.

use crate::core::CellInstance;
use crate::renderer::Renderer;

/// Candidate kind for popup rendering — determines the text color.
#[derive(Copy, Clone, Debug)]
pub enum PopupKind {
    Directory,
    File,
    Symlink,
    Other,
}

/// Everything that decides where the popup's top-left corner goes.
#[derive(Copy, Clone, Debug)]
struct PopupAnchor {
    /// Left edge of the owning pane's input bar, in pixels.
    pane_x: f32,
    /// Width of that bar, in pixels.
    pane_w: f32,
    /// Cursor column inside the bar, prompt prefix included.
    col: usize,
    /// Top of the cursor's editor row, in pixels.
    row_y: f32,
    /// Candidate rows shown.
    rows: usize,
    width_cols: usize,
    cell_w: f32,
    cell_h: f32,
}

/// Top-left pixel of the popup: its bottom edge sits on the cursor's
/// row, its left edge under the cursor column of the owning pane. If
/// that would run past the pane's right edge (into a split neighbor
/// or off the window) it slides left, but never left of the pane.
fn popup_origin(a: PopupAnchor) -> [f32; 2] {
    let wanted_x = a.pane_x + a.col as f32 * a.cell_w;
    let max_x = a.pane_x + a.pane_w - a.width_cols as f32 * a.cell_w;
    let x = wanted_x.min(max_x).max(a.pane_x);
    let y = a.row_y - a.rows as f32 * a.cell_h;
    [x, y]
}

impl Renderer {
    /// Render the autocomplete popup above the cursor.
    ///
    /// `candidates` is the visible list of `(name, kind)` pairs.
    /// `selected` is the highlighted index within that list.
    /// `pane_span` is the pixel X and width of the owning pane's input
    /// bar — the popup belongs to that pane, wherever the sidebar and
    /// splits put it. `anchor_col` is the column in the input bar (including
    /// prefix). `anchor_row_y` is the pixel Y of the cursor's editor row.
    pub fn set_autocomplete_popup(
        &mut self,
        candidates: &[(String, PopupKind)],
        selected: usize,
        pane_span: [f32; 2],
        anchor_col: usize,
        anchor_row_y: f32,
    ) {
        let cell_w = self.atlas.cell_width;
        let cell_h = self.atlas.cell_height;
        let baseline = self.atlas.baseline_offset;
        let style = self.default_style;

        let mut instances = std::mem::take(&mut self.popup_instances);
        instances.clear();

        if candidates.is_empty() {
            self.popup_instances = instances;
            self.rebuild_combined_buffer();
            return;
        }

        // Popup width: widest candidate + 2 cols padding, clamped 16..40.
        let width_cols = candidates
            .iter()
            .map(|(name, _)| name.chars().count() + 2)
            .max()
            .unwrap_or(20)
            .clamp(16, 40);

        let [popup_left_x, popup_top_y] = popup_origin(PopupAnchor {
            pane_x: pane_span[0],
            pane_w: pane_span[1],
            col: anchor_col,
            row_y: anchor_row_y,
            rows: candidates.len(),
            width_cols,
            cell_w,
            cell_h,
        });

        let bg_normal = self.ui.popup_bg;
        let bg_selected = self.ui.popup_selected_bg;
        let fg_dir = self.ui.popup_directory;
        let fg_file = self.ui.popup_file;
        let fg_symlink = self.ui.popup_symlink;

        for (row_idx, (name, kind)) in candidates.iter().enumerate() {
            let y = popup_top_y + (row_idx as f32) * cell_h;
            let is_selected = row_idx == selected;
            let bg = if is_selected { bg_selected } else { bg_normal };

            // Full-row background.
            instances.push(CellInstance {
                position: [popup_left_x, y],
                size: [(width_cols as f32) * cell_w, cell_h],
                glyph_uv: [0.0, 0.0, 0.0, 0.0],
                fg_color: [bg.r, bg.g, bg.b, bg.a],
                bg_color: [bg.r, bg.g, bg.b, bg.a],
            });

            let fg = match kind {
                PopupKind::Directory => fg_dir,
                PopupKind::File => fg_file,
                PopupKind::Symlink => fg_symlink,
                PopupKind::Other => fg_file,
            };

            // Candidate name, 1-cell left padding.
            for (i, ch) in name.chars().enumerate() {
                if i >= width_cols - 2 {
                    break;
                }
                let x = popup_left_x + ((i + 1) as f32) * cell_w;
                if ch != ' ' {
                    self.render_glyph(ch, style, x, y, baseline, fg, bg, &mut instances);
                }
            }
        }

        self.popup_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Render the search bar (F14) in the top-right corner of the
    /// content area: `🔍 query▏  n/N`. Reuses `popup_instances` — the
    /// autocomplete popup and the search bar never show together.
    pub fn set_search_bar(&mut self, query: &str, position: Option<usize>, total: usize) {
        let cell_w = self.atlas.cell_width;
        let cell_h = self.atlas.cell_height;
        let baseline = self.atlas.baseline_offset;
        let style = self.default_style;
        let window_w = self.gpu.surface_config.width as f32;
        let top_y = self.content_top + self.padding_y * 0.5;

        let mut instances = std::mem::take(&mut self.popup_instances);
        instances.clear();

        let status = if total == 0 {
            if query.is_empty() {
                String::new()
            } else {
                "no matches".to_string()
            }
        } else {
            match position {
                Some(p) => format!("{p}/{total}"),
                None => format!("{total}"),
            }
        };
        // ` ⌕ query▏  status ` — the caret is a thin cell after the query.
        let text = format!(" ⌕ {query}▏  {status} ");
        let width_cols = text.chars().count().max(24);
        let left_x = (window_w - self.padding_x - width_cols as f32 * cell_w).max(0.0);

        let bg = self.ui.popup_bg;
        let fg = self.ui.input_text;
        let accent = self.ui.search_match;
        let dim = self.ui.input_dim;

        instances.push(CellInstance {
            position: [left_x, top_y],
            size: [width_cols as f32 * cell_w, cell_h],
            glyph_uv: [0.0, 0.0, 0.0, 0.0],
            fg_color: [bg.r, bg.g, bg.b, bg.a],
            bg_color: [bg.r, bg.g, bg.b, bg.a],
        });
        // Accent stripe on the left edge.
        instances.push(CellInstance {
            position: [left_x, top_y],
            size: [2.0, cell_h],
            glyph_uv: [0.0, 0.0, 0.0, 0.0],
            fg_color: [accent.r, accent.g, accent.b, accent.a],
            bg_color: [accent.r, accent.g, accent.b, accent.a],
        });

        let query_len = query.chars().count();
        for (i, ch) in text.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            // Positions: 1 = magnifier, 3..3+len = query, then caret, then status.
            let color = if i == 1 {
                accent
            } else if i > 3 + query_len {
                dim
            } else {
                fg
            };
            let x = left_x + i as f32 * cell_w;
            self.render_glyph(ch, style, x, top_y, baseline, color, bg, &mut instances);
        }

        self.popup_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Show a one-line notice centered near the top of the content area
    /// (close confirmations and the like). Own instance list, so it can
    /// coexist with the search bar / autocomplete.
    pub fn set_notice(&mut self, text: &str) {
        let cell_w = self.atlas.cell_width;
        let cell_h = self.atlas.cell_height;
        let baseline = self.atlas.baseline_offset;
        let style = self.default_style;
        let window_w = self.gpu.surface_config.width as f32;
        let top_y = self.content_top + self.padding_y * 0.5;

        let mut instances = std::mem::take(&mut self.notice_instances);
        instances.clear();

        let text = format!(" {text} ");
        let width = text.chars().count() as f32 * cell_w;
        let left_x = ((window_w - width) * 0.5).max(0.0);
        let bg = self.ui.notice_bg;
        let fg = self.ui.notice_text;
        instances.push(CellInstance {
            position: [left_x, top_y],
            size: [width, cell_h],
            glyph_uv: [0.0, 0.0, 0.0, 0.0],
            fg_color: [bg.r, bg.g, bg.b, bg.a],
            bg_color: [bg.r, bg.g, bg.b, bg.a],
        });
        for (i, ch) in text.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let x = left_x + i as f32 * cell_w;
            self.render_glyph(ch, style, x, top_y, baseline, fg, bg, &mut instances);
        }
        self.notice_instances = instances;
        self.rebuild_combined_buffer();
    }

    pub fn hide_notice(&mut self) {
        if !self.notice_instances.is_empty() {
            self.notice_instances.clear();
            self.rebuild_combined_buffer();
        }
    }

    /// Hide the autocomplete popup.
    pub fn hide_autocomplete_popup(&mut self) {
        if !self.popup_instances.is_empty() {
            self.popup_instances.clear();
            self.rebuild_combined_buffer();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor() -> PopupAnchor {
        PopupAnchor {
            pane_x: 0.0,
            pane_w: 1000.0,
            col: 2,
            row_y: 500.0,
            rows: 3,
            width_cols: 16,
            cell_w: 10.0,
            cell_h: 20.0,
        }
    }

    #[test]
    fn popup_sits_above_the_cursor_row_at_the_cursor_column() {
        assert_eq!(popup_origin(anchor()), [20.0, 440.0]);
    }

    /// Regression: the popup used the window padding as its left edge,
    /// so with the sidebar shown, or in a right-hand split, it drew
    /// over the wrong pane.
    #[test]
    fn popup_follows_its_pane() {
        let right_split = PopupAnchor {
            pane_x: 520.0,
            pane_w: 480.0,
            col: 5,
            ..anchor()
        };
        assert_eq!(popup_origin(right_split)[0], 570.0);
    }

    #[test]
    fn popup_slides_left_at_the_pane_edge_but_stays_in_its_pane() {
        // 16 cols * 10px = 160px wide; cursor at x=950 would overflow.
        let near_edge = PopupAnchor {
            pane_x: 520.0,
            pane_w: 480.0,
            col: 43,
            ..anchor()
        };
        assert_eq!(popup_origin(near_edge)[0], 840.0);
        // A left pane: the popup stops at the divider, not the window.
        let left_split = PopupAnchor {
            pane_w: 480.0,
            col: 40,
            ..anchor()
        };
        assert_eq!(popup_origin(left_split)[0], 320.0);
        // A pane narrower than the popup: pinned to the pane's edge.
        let narrow = PopupAnchor {
            pane_x: 900.0,
            pane_w: 100.0,
            col: 4,
            ..anchor()
        };
        assert_eq!(popup_origin(narrow)[0], 900.0);
    }
}
