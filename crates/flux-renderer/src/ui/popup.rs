//! Autocomplete popup rendering.
//!
//! Draws a floating list of candidates above the input bar cursor,
//! using the `popup_instances` vec. Selected row gets a highlight bg.

use crate::core::CellInstance;
use crate::renderer::Renderer;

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

/// Candidate kind for popup rendering: decides the text color, the
/// icon and the label at the end of the row.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PopupKind {
    Directory,
    File,
    Symlink,
    Other,
}

impl PopupKind {
    /// The word shown after the name, so the kind does not rest on
    /// color alone.
    pub fn label(self) -> &'static str {
        match self {
            PopupKind::Directory => "Directory",
            PopupKind::File => "File",
            PopupKind::Symlink => "Link",
            PopupKind::Other => "Special",
        }
    }
}

/// Columns before the name: one of padding, the icon, one gap.
const ICON_COLS: usize = 3;
/// Columns between the name and its kind label.
const LABEL_GAP: usize = 2;
/// Padding after the label.
const RIGHT_PAD: usize = 1;
const MIN_COLS: usize = 16;
const MAX_COLS: usize = 56;

/// Column widths of one popup: `[pad icon gap][name][gap][label][pad]`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct PopupColumns {
    /// Whole popup, in cells.
    width: usize,
    /// Cells the name may use; longer names end in `…`.
    name: usize,
    /// Column where every label starts, so they line up.
    label_start: usize,
}

/// Size the popup to its widest name and widest label. When the two
/// do not fit in `MAX_COLS` the name gives way, never the label.
fn popup_columns(candidates: &[(String, PopupKind)]) -> PopupColumns {
    let widest_name = candidates
        .iter()
        .map(|(name, _)| name.chars().count())
        .max()
        .unwrap_or(0);
    let widest_label = candidates
        .iter()
        .map(|(_, kind)| kind.label().len())
        .max()
        .unwrap_or(0);
    let fixed = ICON_COLS + LABEL_GAP + widest_label + RIGHT_PAD;
    let width = (fixed + widest_name).clamp(MIN_COLS, MAX_COLS);
    let name = width - fixed;
    PopupColumns {
        width,
        name,
        label_start: ICON_COLS + name + LABEL_GAP,
    }
}

/// The name as drawn: whole if it fits in `cols`, else cut with `…`.
fn fit_name(name: &str, cols: usize) -> String {
    if name.chars().count() <= cols {
        return name.to_string();
    }
    let mut cut: String = name.chars().take(cols.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

/// The icon for `kind` as solid rectangles `[x, y, w, h]` inside the
/// cell at `(x, y)`. Drawn from rectangles, not glyphs, so it looks the
/// same in every font.
fn icon_rects(kind: PopupKind, x: f32, y: f32, cell_w: f32, cell_h: f32) -> Vec<[f32; 4]> {
    let line = (cell_h / 14.0).round().max(1.0);
    match kind {
        PopupKind::Directory => {
            // A folder: a short tab on a wide body.
            let w = (cell_w * 1.0).floor();
            let h = (cell_h * 0.42).floor().max(3.0);
            let tab_h = (h * 0.3).ceil();
            let top = (y + (cell_h - h - tab_h) / 2.0).floor();
            vec![[x, top, (w * 0.45).ceil(), tab_h], [x, top + tab_h, w, h]]
        }
        PopupKind::File | PopupKind::Symlink => {
            // A page: an upright outline. A link gets a filled lower
            // half, the way a shortcut badge marks an icon.
            let w = (cell_w * 0.8).floor().max(3.0);
            let h = (cell_h * 0.6).floor().max(4.0);
            let left = (x + (cell_w - w) / 2.0).floor();
            let top = (y + (cell_h - h) / 2.0).floor();
            let mut rects = vec![
                [left, top, w, line],
                [left, top + h - line, w, line],
                [left, top, line, h],
                [left + w - line, top, line, h],
            ];
            if kind == PopupKind::Symlink {
                let half = (h / 2.0).floor();
                rects.push([left, top + h - half, w, half]);
            }
            rects
        }
        PopupKind::Other => {
            // A plain square: sockets, devices and the like.
            let side = (cell_w * 0.5).floor().max(2.0);
            vec![[
                (x + (cell_w - side) / 2.0).floor(),
                (y + (cell_h - side) / 2.0).floor(),
                side,
                side,
            ]]
        }
    }
}

/// `fg` moved halfway toward `bg`: the quiet color of the kind label.
fn dimmed(fg: flux_types::Color, bg: flux_types::Color) -> flux_types::Color {
    flux_types::Color {
        r: (fg.r + bg.r) / 2.0,
        g: (fg.g + bg.g) / 2.0,
        b: (fg.b + bg.b) / 2.0,
        a: fg.a,
    }
}

impl Renderer {
    /// Render the autocomplete popup above the cursor.
    ///
    /// `candidates` is the visible list of `(name, kind)` pairs; each
    /// row shows an icon, the name and the kind in words.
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

        let columns = popup_columns(candidates);

        let [popup_left_x, popup_top_y] = popup_origin(PopupAnchor {
            pane_x: pane_span[0],
            pane_w: pane_span[1],
            col: anchor_col,
            row_y: anchor_row_y,
            rows: candidates.len(),
            width_cols: columns.width,
            cell_w,
            cell_h,
        });

        let bg_normal = self.ui.popup_bg;
        let bg_selected = self.ui.popup_selected_bg;
        let fg_dir = self.ui.popup_directory;
        let fg_file = self.ui.popup_file;
        let fg_symlink = self.ui.popup_symlink;
        let solid = |rect: [f32; 4], c: flux_types::Color| CellInstance {
            position: [rect[0], rect[1]],
            size: [rect[2], rect[3]],
            glyph_uv: [0.0, 0.0, 0.0, 0.0],
            fg_color: [c.r, c.g, c.b, c.a],
            bg_color: [c.r, c.g, c.b, c.a],
        };

        for (row_idx, (name, kind)) in candidates.iter().enumerate() {
            let y = popup_top_y + (row_idx as f32) * cell_h;
            let is_selected = row_idx == selected;
            let bg = if is_selected { bg_selected } else { bg_normal };
            let col_x = |col: usize| popup_left_x + col as f32 * cell_w;

            // Full-row background.
            let row = [popup_left_x, y, columns.width as f32 * cell_w, cell_h];
            instances.push(solid(row, bg));

            let fg = match kind {
                PopupKind::Directory => fg_dir,
                PopupKind::File => fg_file,
                PopupKind::Symlink => fg_symlink,
                PopupKind::Other => fg_file,
            };

            for rect in icon_rects(*kind, col_x(1), y, cell_w, cell_h) {
                instances.push(solid(rect, fg));
            }

            for (i, ch) in fit_name(name, columns.name).chars().enumerate() {
                if ch != ' ' {
                    let x = col_x(ICON_COLS + i);
                    self.render_glyph(ch, style, x, y, baseline, fg, bg, &mut instances);
                }
            }

            let label_fg = dimmed(fg_file, bg);
            for (i, ch) in kind.label().chars().enumerate() {
                let x = col_x(columns.label_start + i);
                self.render_glyph(ch, style, x, y, baseline, label_fg, bg, &mut instances);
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

    fn rows(names: &[(&str, PopupKind)]) -> Vec<(String, PopupKind)> {
        names.iter().map(|(n, k)| (n.to_string(), *k)).collect()
    }

    #[test]
    fn popup_fits_the_widest_name_and_the_widest_label() {
        let c = popup_columns(&rows(&[
            ("laravel-rust/", PopupKind::Directory),
            ("notes.md", PopupKind::File),
        ]));
        // 3 icon + 13 name + 2 gap + 9 "Directory" + 1 pad.
        assert_eq!(c.width, 28);
        assert_eq!(c.name, 13);
        assert_eq!(c.label_start, 18);
    }

    #[test]
    fn a_long_name_gives_way_and_the_label_stays_whole() {
        let long = "x".repeat(200);
        let c = popup_columns(&rows(&[(&long, PopupKind::Directory)]));
        assert_eq!(c.width, MAX_COLS);
        assert_eq!(c.label_start + "Directory".len() + RIGHT_PAD, c.width);
        let shown = fit_name(&long, c.name);
        assert_eq!(shown.chars().count(), c.name);
        assert!(shown.ends_with('…'));
    }

    #[test]
    fn short_lists_keep_the_minimum_width() {
        let c = popup_columns(&rows(&[("a", PopupKind::File)]));
        assert_eq!(c.width, MIN_COLS);
        assert_eq!(c.label_start + "File".len() + RIGHT_PAD, c.width);
    }

    #[test]
    fn a_name_that_fits_is_shown_whole() {
        assert_eq!(fit_name("deploy/", 7), "deploy/");
        assert_eq!(fit_name("deploy/", 6), "deplo…");
    }

    #[test]
    fn every_icon_stays_inside_its_cell() {
        let kinds = [
            PopupKind::Directory,
            PopupKind::File,
            PopupKind::Symlink,
            PopupKind::Other,
        ];
        // Cell sizes from a tiny font to a large one on a 2x screen.
        for (cw, ch) in [(5.0, 10.0), (8.0, 17.0), (9.6, 20.0), (22.0, 45.0)] {
            for kind in kinds {
                let rects = icon_rects(kind, 100.0, 200.0, cw, ch);
                assert!(!rects.is_empty(), "{kind:?} draws nothing");
                for [x, y, w, h] in rects {
                    assert!(w >= 1.0 && h >= 1.0, "{kind:?} at {cw}x{ch}: empty rect");
                    assert!(
                        x >= 100.0 && x + w <= 100.0 + cw,
                        "{kind:?} at {cw}x{ch}: x"
                    );
                    assert!(
                        y >= 200.0 && y + h <= 200.0 + ch,
                        "{kind:?} at {cw}x{ch}: y"
                    );
                }
            }
        }
    }

    #[test]
    fn each_kind_has_its_own_icon_and_label() {
        let kinds = [
            PopupKind::Directory,
            PopupKind::File,
            PopupKind::Symlink,
            PopupKind::Other,
        ];
        for (i, a) in kinds.iter().enumerate() {
            for b in &kinds[i + 1..] {
                assert_ne!(a.label(), b.label());
                assert_ne!(
                    icon_rects(*a, 0.0, 0.0, 10.0, 20.0),
                    icon_rects(*b, 0.0, 0.0, 10.0, 20.0)
                );
            }
        }
    }
}
