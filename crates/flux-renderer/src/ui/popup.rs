//! Autocomplete popup rendering.
//!
//! Draws a floating list of candidates above the input bar cursor,
//! using the `popup_instances` vec. Selected row gets a highlight bg.

use crate::atlas::{UiWeight, ui_line_height};
use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::kit;
use flux_types::{Color, Rect};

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

/// A notice's measures, in points: a pill near the top of the
/// content, set in the UI font.
const NOTICE_TEXT_PT: f32 = 13.0;
const NOTICE_HEIGHT_PT: f32 = 28.0;
const NOTICE_PAD_PT: f32 = 14.0;
const NOTICE_RADIUS_PT: f32 = 8.0;
/// Space above the pill, and kept clear at each end of its strip.
const NOTICE_MARGIN_PT: f32 = 8.0;

/// Columns before the name: one of padding, the icon, one gap.
const ICON_COLS: usize = 3;
/// Columns between the name and its kind label.
const LABEL_GAP: usize = 2;
/// Padding after the label.
const RIGHT_PAD: usize = 1;
const MIN_COLS: usize = 16;
const MAX_COLS: usize = 56;
/// A pane too narrow to give the name this many cells beside the
/// label drops the label and keeps the name.
const MIN_NAME_COLS: usize = 8;

/// Column widths of one popup: `[pad icon gap][name][gap][label][pad]`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct PopupColumns {
    /// Whole popup, in cells. Never wider than the pane.
    width: usize,
    /// Cells the name may use; longer names end in `…`.
    name: usize,
    /// Column where every label starts, so they line up. `None` when
    /// the pane is too narrow for labels.
    label_start: Option<usize>,
}

/// Size the popup to its widest name and widest label, inside a pane
/// `pane_cols` wide. When both do not fit the name gives way first;
/// in a pane too narrow even for that, the labels go.
fn popup_columns(candidates: &[(String, PopupKind)], pane_cols: usize) -> PopupColumns {
    debug_assert!(!candidates.is_empty(), "an empty popup is never laid out");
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
    let with_label = ICON_COLS + LABEL_GAP + widest_label + RIGHT_PAD;
    let bare = ICON_COLS + RIGHT_PAD;
    let limit = MAX_COLS.min(pane_cols);

    if limit >= with_label + MIN_NAME_COLS.min(widest_name) {
        let width = (with_label + widest_name).max(MIN_COLS).min(limit);
        let name = width - with_label;
        PopupColumns {
            width,
            name,
            label_start: Some(ICON_COLS + name + LABEL_GAP),
        }
    } else {
        let width = (bare + widest_name).min(limit);
        PopupColumns {
            width,
            name: width.saturating_sub(bare),
            label_start: None,
        }
    }
}

/// The name as drawn: whole if it fits in `cols`, else cut with `…`.
fn fit_name(name: &str, cols: usize) -> String {
    if name.chars().count() <= cols {
        return name.to_string();
    }
    if cols == 0 {
        return String::new();
    }
    let mut cut: String = name.chars().take(cols - 1).collect();
    cut.push('…');
    cut
}

/// The icon for `kind` as solid rectangles `[x, y, w, h]` inside the
/// cell at `(x, y)`. Drawn from rectangles, not glyphs, so it looks the
/// same in every font.
fn icon_rects(kind: PopupKind, x: f32, y: f32, cell_w: f32, cell_h: f32) -> Vec<[f32; 4]> {
    // Snap the cell to whole pixels first, rounding inward, so no
    // rectangle below can land outside it.
    let (x, y) = (x.ceil(), y.ceil());
    let (cell_w, cell_h) = (
        (cell_w - 1.0).floor().max(1.0),
        (cell_h - 1.0).floor().max(1.0),
    );
    let line = (cell_h / 14.0).round().max(1.0);
    match kind {
        PopupKind::Directory => {
            // A folder: a short tab on a wide body.
            let w = cell_w;
            let h = (cell_h * 0.42).floor().max(3.0);
            let tab_h = (h * 0.3).ceil();
            let top = (y + (cell_h - h - tab_h) / 2.0).floor();
            vec![[x, top, (w * 0.45).ceil(), tab_h], [x, top + tab_h, w, h]]
        }
        PopupKind::File | PopupKind::Symlink => {
            // A page: an upright outline. A link gets a filled lower
            // half, the way a shortcut badge marks an icon.
            let w = (cell_w * 0.8).floor().max(3.0).min(cell_w);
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
            let side = (cell_w * 0.5).floor().max(2.0).min(cell_w);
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

/// How a notice reads: something to act on, or something to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeTone {
    /// Asks for care: a close that needs a second press, a failure.
    Warning,
    /// States a fact: the pane is zoomed, a file is opening.
    Info,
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

        let pane_cols = (pane_span[1] / cell_w).floor() as usize;
        let columns = popup_columns(candidates, pane_cols);

        if columns.width <= ICON_COLS {
            // A pane too narrow to show even an icon and one letter:
            // draw nothing rather than spill onto its neighbor.
            self.popup_instances = instances;
            self.rebuild_combined_buffer();
            return;
        }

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
            shape: [0.0; 4],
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
            if let Some(label_start) = columns.label_start {
                for (i, ch) in kind.label().chars().enumerate() {
                    let x = col_x(label_start + i);
                    self.render_glyph(ch, style, x, y, baseline, label_fg, bg, &mut instances);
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
            shape: [0.0; 4],
        });
        // Accent stripe on the left edge.
        instances.push(CellInstance {
            position: [left_x, top_y],
            size: [2.0, cell_h],
            glyph_uv: [0.0, 0.0, 0.0, 0.0],
            fg_color: [accent.r, accent.g, accent.b, accent.a],
            bg_color: [accent.r, accent.g, accent.b, accent.a],
            shape: [0.0; 4],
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

    /// Where notices go: a strip `width` pixels wide starting `x`
    /// pixels from the window's left edge (the window less the
    /// sidebar). Takes effect at the next [`Self::set_notice`].
    pub fn set_notice_area(&mut self, x: f32, width: f32) {
        self.notice_area = (x, width);
    }

    /// Show a one-line notice centered near the top of the content area
    /// (close confirmations and the like). Own instance list, so it can
    /// coexist with the search bar / autocomplete.
    pub fn set_notice(&mut self, text: &str, tone: NoticeTone) {
        let (area_x, area_w) = self.notice_area;
        let size = self.pt(NOTICE_TEXT_PT);
        let pad_x = self.pt(NOTICE_PAD_PT).round();
        let height = self.pt(NOTICE_HEIGHT_PT).round();
        let margin = self.pt(NOTICE_MARGIN_PT).round();
        let top_y = (self.content_top + margin).round();

        let mut instances = std::mem::take(&mut self.notice_instances);
        instances.clear();
        self.notice_text = Some(text.to_string());

        // A notice too long for its strip is cut with a mark, not run
        // off the window's edge.
        let room = (area_w - (pad_x + margin) * 2.0).max(0.0);
        let line = self.fit_ui(text, size, UiWeight::Regular, room);
        let width = (line.width + pad_x * 2.0).round();
        // Centered in its strip.
        let left_x = (area_x + ((area_w - width) * 0.5).max(0.0)).round();
        let (bg, fg) = match tone {
            NoticeTone::Warning => (self.ui.notice_bg, self.ui.notice_text),
            NoticeTone::Info => (self.ui.popup_selected_bg, self.ui.input_text),
        };
        let pill = Rect::new(left_x, top_y, width, height);
        let radius = self.pt(NOTICE_RADIUS_PT);
        instances.extend(kit::shadow(
            pill,
            radius,
            self.pt(12.0),
            (0.0, self.pt(4.0)),
            Color::new(0.0, 0.0, 0.0, 0.35),
        ));
        instances.push(kit::rounded(pill, radius, bg));
        self.push_ui_line(
            &line,
            left_x + pad_x,
            top_y + ((height - ui_line_height(size)) * 0.5).round(),
            fg,
            &mut instances,
        );
        self.notice_left = Some(left_x);
        self.notice_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// The left edge of the notice on screen, in pixels, if any.
    pub fn notice_left(&self) -> Option<f32> {
        self.notice_left
    }

    /// The strip notices are centered in: left edge and width.
    pub fn notice_area(&self) -> (f32, f32) {
        self.notice_area
    }

    /// The notice on screen, if any.
    pub fn notice(&self) -> Option<&str> {
        self.notice_text.as_deref()
    }

    pub fn hide_notice(&mut self) {
        self.notice_text = None;
        self.notice_left = None;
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
        let c = popup_columns(
            &rows(&[
                ("laravel-rust/", PopupKind::Directory),
                ("notes.md", PopupKind::File),
            ]),
            200,
        );
        // 3 icon + 13 name + 2 gap + 9 "Directory" + 1 pad.
        assert_eq!(c.width, 28);
        assert_eq!(c.name, 13);
        assert_eq!(c.label_start, Some(18));
    }

    #[test]
    fn a_long_name_gives_way_and_the_label_stays_whole() {
        let long = "x".repeat(200);
        let c = popup_columns(&rows(&[(&long, PopupKind::Directory)]), 200);
        assert_eq!(c.width, MAX_COLS);
        let label_start = c.label_start.unwrap();
        assert_eq!(label_start + "Directory".len() + RIGHT_PAD, c.width);
        let shown = fit_name(&long, c.name);
        assert_eq!(shown.chars().count(), c.name);
        assert!(shown.ends_with('…'));
    }

    #[test]
    fn short_lists_keep_the_minimum_width() {
        let c = popup_columns(&rows(&[("a", PopupKind::File)]), 200);
        assert_eq!(c.width, MIN_COLS);
        assert_eq!(c.label_start, Some(ICON_COLS + c.name + LABEL_GAP));
    }

    /// Regression (review): the popup was sized without regard to its
    /// pane, so in a split it spilled over the neighbor or off the
    /// window, label first.
    #[test]
    fn popup_is_never_wider_than_its_pane() {
        let long = "x".repeat(60);
        let list = rows(&[(&long, PopupKind::Directory), ("a", PopupKind::File)]);
        for pane_cols in 0..80 {
            let c = popup_columns(&list, pane_cols);
            assert!(c.width <= pane_cols, "{pane_cols} cols: {c:?}");
            assert!(c.width <= MAX_COLS);
            match c.label_start {
                Some(start) => {
                    assert_eq!(start, ICON_COLS + c.name + LABEL_GAP);
                    assert_eq!(start + "Directory".len() + RIGHT_PAD, c.width);
                    assert!(c.name >= MIN_NAME_COLS, "{pane_cols} cols: {c:?}");
                }
                None => assert!(c.width <= ICON_COLS || ICON_COLS + c.name + RIGHT_PAD == c.width),
            }
        }
        // 50-col pane: the label stays, the name is cut to fit.
        let c = popup_columns(&list, 50);
        assert_eq!((c.width, c.name, c.label_start), (50, 35, Some(40)));
        // 20-col pane: no room for a useful name beside the label.
        let c = popup_columns(&list, 20);
        assert_eq!((c.width, c.name, c.label_start), (20, 16, None));
    }

    #[test]
    fn a_name_with_no_room_draws_nothing() {
        assert_eq!(fit_name("deploy/", 0), "");
        assert_eq!(fit_name("deploy/", 1), "…");
    }

    #[test]
    fn the_label_color_sits_between_text_and_background() {
        let c = |v: f32| flux_types::Color {
            r: v,
            g: v,
            b: v,
            a: 1.0,
        };
        let mid = dimmed(c(1.0), c(0.2));
        assert!((mid.r - 0.6).abs() < 1e-6 && (mid.a - 1.0).abs() < 1e-6);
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
        // Cell sizes from a tiny font to a large one on a 2x screen,
        // at whole and fractional origins: the cell width is a raw
        // glyph advance, so real origins are rarely whole.
        let sizes = [
            (3.5, 7.0),
            (5.0, 10.0),
            (8.4, 17.0),
            (9.63, 20.2),
            (22.0, 45.0),
        ];
        for (cw, ch) in sizes {
            for (ox, oy) in [(100.0, 200.0), (103.5, 200.4), (100.99, 200.99)] {
                for kind in kinds {
                    let rects = icon_rects(kind, ox, oy, cw, ch);
                    assert!(!rects.is_empty(), "{kind:?} draws nothing");
                    for [x, y, w, h] in rects {
                        let at = format!("{kind:?} {cw}x{ch} at ({ox}, {oy})");
                        assert!(w >= 1.0 && h >= 1.0, "{at}: empty rect");
                        assert!(x >= ox && x + w <= ox + cw, "{at}: x {x} w {w}");
                        assert!(y >= oy && y + h <= oy + ch, "{at}: y {y} h {h}");
                    }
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
