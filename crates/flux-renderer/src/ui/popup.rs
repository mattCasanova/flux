//! The completion menu, its detail card, and the find bar.
//!
//! The menu is a floating card above the cursor: each row an icon,
//! the name, and the kind in words. Built from the kit, in two
//! fonts: a name is in the terminal's own (it is what will be typed
//! into the input box under it), the kind in the UI font. Beside it
//! a second card says more about the row stood on.

use crate::atlas::{Icon, UiWeight, ui_line_height};
use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::kit::{Canvas, measure};
use flux_types::{Rect, num};

/// Candidate kind for popup rendering: decides the text color, the
/// icon and the label at the end of the row.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PopupKind {
    /// A folder.
    Directory,
    /// A regular file.
    File,
    /// A symbolic link.
    Symlink,
    /// Anything else: the menu calls it "Special".
    Other,
}

impl PopupKind {
    /// The word shown after the name, so the kind does not rest on
    /// color alone.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Directory => "Directory",
            Self::File => "File",
            Self::Symlink => "Link",
            Self::Other => "Special",
        }
    }

    const fn icon(self) -> Icon {
        match self {
            Self::Directory => Icon::Folder,
            Self::File | Self::Symlink | Self::Other => Icon::File,
        }
    }
}

/// More about the row stood on, for the card beside the menu: its
/// path, and a few facts each on a line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuDetail {
    /// In the terminal's font, on as many lines as it needs (up to
    /// three).
    pub path: String,
    /// In the UI font: the kind, the size, when it changed.
    pub facts: Vec<String>,
    /// Who may do what with it, as `ls -l` writes it (`rw-r--r--`):
    /// in the terminal's font, where its nine places line up.
    pub mode: Option<String>,
}

/// How a row's width is shared out.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MenuColumns {
    /// Cells of a name shown; a longer name is cut.
    name_cells: usize,
    /// Whether the kind is written after the name.
    label: bool,
    /// The whole card's width in pixels.
    width: f32,
}

/// Share out a row. `longest` is the longest name in cells, `fixed`
/// the pixels a row needs besides its name and label (padding, icon,
/// gaps), `label` the widest label with the gap before it, and
/// `most` the widest the card may be (its pane, less a margin).
///
/// The name gives way first, down to [`measure::MENU_LEAST_NAME`]
/// cells; then the label goes; then the name gives way again. `None`
/// when not even one cell of a name fits: nothing is drawn rather
/// than spill onto the pane next door.
fn menu_columns(
    longest: usize,
    fixed: f32,
    label: f32,
    cell_w: f32,
    least: f32,
    most: f32,
) -> Option<MenuColumns> {
    if cell_w.is_nan() || cell_w <= 0.0 {
        return None;
    }
    let longest = longest.clamp(1, measure::MENU_MOST_NAME);
    let cells = |pixels: f32| num::usize_from_f32((pixels.max(0.0) / cell_w).floor());
    let with_label = cells(most - fixed - label);
    let (name_cells, label_shown) = if with_label >= longest.min(measure::MENU_LEAST_NAME) {
        (with_label.min(longest), true)
    } else {
        (cells(most - fixed).min(longest), false)
    };
    if name_cells == 0 {
        return None;
    }
    let width =
        fixed + num::f32_from_usize(name_cells) * cell_w + if label_shown { label } else { 0.0 };
    Some(MenuColumns {
        name_cells,
        label: label_shown,
        width: width.max(least).min(most).round(),
    })
}

/// The card's left edge: at the cursor, slid left if it would run
/// past its pane's right edge, but never left of the pane.
fn menu_left(cursor_x: f32, width: f32, pane_x: f32, pane_w: f32, margin: f32) -> f32 {
    cursor_x
        .min(pane_x + pane_w - margin - width)
        .max(pane_x + margin)
        .round()
}

/// `name` in at most `cells` characters, cut with a mark.
fn fit_name(name: &str, cells: usize) -> String {
    if name.chars().count() <= cells {
        name.to_string()
    } else if cells == 0 {
        String::new()
    } else {
        name.chars()
            .take(cells - 1)
            .chain(std::iter::once('…'))
            .collect()
    }
}

/// `path` on lines of at most `cells` characters, at most `lines`
/// of them. A line ends after a `/` where it can, so a name is not
/// split; the last line is cut with a mark if there is more.
fn wrapped(path: &str, cells: usize, lines: usize) -> Vec<String> {
    if cells == 0 || lines == 0 {
        return Vec::new();
    }
    let mut rest: Vec<char> = path.chars().collect();
    let mut out = Vec::new();
    while !rest.is_empty() {
        if out.len() + 1 == lines || rest.len() <= cells {
            out.push(fit_name(&rest.iter().collect::<String>(), cells));
            break;
        }
        let end = rest
            .iter()
            .take(cells)
            .rposition(|c| *c == '/')
            .map_or(cells, |slash| slash + 1);
        out.push(rest.drain(..end).collect());
    }
    out
}

/// The detail card's left edge and width: right of the menu, or
/// left of it if that side has more room. It is `wanted` wide where
/// there is room for that, narrower where there is not, and not
/// shown (`None`) where neither side has room for `least`.
///
/// `bounds` is the left and right edge it must stay between: the
/// menu's pane on the left (beyond it may be the sidebar, which is
/// drawn over it), the window on the right.
fn detail_side(
    menu: Rect,
    wanted: f32,
    least: f32,
    bounds: (f32, f32),
    gap: f32,
) -> Option<(f32, f32)> {
    let right = bounds.1 - gap - (menu.x + menu.width + gap);
    let left = menu.x - gap - (bounds.0 + gap);
    if right >= wanted || right >= left {
        let width = right.min(wanted);
        (width >= least).then(|| ((menu.x + menu.width + gap).round(), width.round()))
    } else {
        let width = left.min(wanted);
        (width >= least).then(|| ((menu.x - gap - width).round(), width.round()))
    }
}

/// The detail card's top: level with the row stood on, but ending
/// no lower than the menu does (`menu_bottom`: under that is the
/// line being typed), and not off the top of the window.
fn detail_top(row_y: f32, height: f32, menu_bottom: f32, gap: f32) -> f32 {
    row_y.min(menu_bottom - height).max(gap).round()
}

impl Renderer {
    /// Show the completion menu above the cursor.
    ///
    /// `candidates` is the visible list of `(name, kind)` pairs;
    /// `selected` the lit one. `pane_span` is the pixel X and width of
    /// the owning pane's input bar: the menu belongs to that pane,
    /// wherever the sidebar and splits put it. `anchor_col` is the
    /// cursor's column in the input bar (prompt included) and
    /// `anchor_row_y` the top of its row. `detail` is what the card
    /// beside the menu says about the lit row, if anything.
    pub fn set_autocomplete_popup(
        &mut self,
        candidates: &[(String, PopupKind)],
        selected: usize,
        pane_span: [f32; 2],
        anchor_col: usize,
        anchor_row_y: f32,
        detail: Option<&MenuDetail>,
    ) {
        let mut instances = std::mem::take(&mut self.popup_instances);
        instances.clear();
        self.menu_rows = None;
        self.menu_rect = None;
        self.menu_detail_rect = None;
        if !candidates.is_empty() {
            let style = self.default_style;
            let ui = self.ui.clone();
            let window = (
                num::f32_from_u32(self.gpu.surface_config.width),
                num::f32_from_u32(self.gpu.surface_config.height),
            );
            let mut canvas = Canvas::new(
                &mut self.atlas,
                &self.gpu.queue,
                self.ui_scale,
                &ui,
                &mut instances,
            );
            let (cell_w, cell_h) = canvas.cell();
            let pad = canvas.pt(measure::MENU_PAD).round();
            let row_pad = canvas.pt(measure::MENU_ROW_PAD).round();
            let row_h = (cell_h + canvas.pt(measure::HISTORY_ROW_PAD))
                .max(canvas.pt(measure::HISTORY_ROW_LEAST))
                .round();
            let icon = canvas.pt(measure::MENU_ICON).round();
            let icon_gap = canvas.pt(measure::HISTORY_ICON_GAP).round();
            let label_gap = canvas.pt(measure::MENU_LABEL_GAP).round();
            let margin = canvas.pt(measure::MENU_MARGIN).round();
            let label_size = canvas.pt(measure::LABEL_PT);
            let small = canvas.pt(measure::DETAIL_PT);

            let labels: Vec<_> = candidates
                .iter()
                .map(|(_, kind)| canvas.text(kind.label(), label_size, UiWeight::Regular, f32::MAX))
                .collect();
            let label_w = labels.iter().map(|line| line.width).fold(0.0, f32::max);
            let longest = candidates
                .iter()
                .map(|(name, _)| name.chars().count())
                .max()
                .unwrap_or(0);
            let fixed = (pad + row_pad) * 2.0 + icon + icon_gap;
            let columns = menu_columns(
                longest,
                fixed,
                label_gap + label_w,
                cell_w,
                canvas.pt(measure::MENU_LEAST),
                pane_span[1] - margin * 2.0,
            );
            if let Some(columns) = columns {
                let height = pad * 2.0 + row_h * num::f32_from_usize(candidates.len());
                let left = menu_left(
                    pane_span[0] + num::f32_from_usize(anchor_col) * cell_w,
                    columns.width,
                    pane_span[0],
                    pane_span[1],
                    margin,
                );
                // It stands just clear of the cursor's row, and is
                // not pushed off the top of the window.
                let top = (anchor_row_y - margin - height).max(margin).round();
                let rect = Rect::new(left, top, columns.width, height);
                canvas.panel(rect);

                let rows_top = top + pad;
                for (index, ((name, kind), label)) in candidates.iter().zip(&labels).enumerate() {
                    let y = rows_top + num::f32_from_usize(index) * row_h;
                    let lit = index == selected;
                    if lit {
                        canvas.row_mark(
                            Rect::new(left + pad, y, columns.width - pad * 2.0, row_h),
                            ui.popup_selected_bg,
                        );
                    }
                    // On the lit row everything is in the one color
                    // made to be read on it.
                    let (text, dim) = match kind {
                        _ if lit => (ui.popup_selected_text, ui.popup_selected_text),
                        PopupKind::Directory => (ui.popup_directory, ui.input_dim),
                        PopupKind::Symlink => (ui.popup_symlink, ui.input_dim),
                        PopupKind::File | PopupKind::Other => (ui.popup_file, ui.input_dim),
                    };
                    let x = left + pad + row_pad;
                    canvas.icon(
                        kind.icon(),
                        x,
                        y + ((row_h - icon) * 0.5).round(),
                        icon,
                        text,
                    );
                    let name_x = x + icon + icon_gap;
                    canvas.mono(
                        &fit_name(name, columns.name_cells),
                        style,
                        name_x,
                        y + ((row_h - cell_h) * 0.5).round(),
                        text,
                    );
                    if columns.label {
                        let shown = name.chars().count().min(columns.name_cells);
                        canvas.draw(
                            label,
                            name_x + num::f32_from_usize(shown) * cell_w + label_gap,
                            y + ((row_h - ui_line_height(label_size)) * 0.5).round(),
                            dim,
                        );
                    }
                }
                self.menu_rows = Some((
                    Rect::new(
                        left,
                        rows_top,
                        columns.width,
                        row_h * num::f32_from_usize(candidates.len()),
                    ),
                    row_h,
                    candidates.len(),
                ));
                self.menu_rect = Some(rect);

                // The card beside it, level with the lit row, where
                // a side has room for it.
                let side = detail_side(
                    rect,
                    canvas.pt(measure::MENU_DETAIL_WIDTH).round(),
                    canvas.pt(measure::MENU_DETAIL_LEAST).round(),
                    (pane_span[0], window.0),
                    margin + pad,
                );
                if let Some(detail) =
                    detail.filter(|d| !d.path.is_empty() || !d.facts.is_empty() || d.mode.is_some())
                    && let Some((card_x, width)) = side
                {
                    let card_pad = canvas.pt(measure::CARD_PAD).round();
                    let fact_row = canvas.pt(measure::CARD_ROW).round();
                    let cells =
                        num::usize_from_f32(((width - card_pad * 2.0).max(0.0) / cell_w).floor());
                    let path = wrapped(&detail.path, cells, measure::MENU_DETAIL_PATH_LINES);
                    let gap = canvas.pt(measure::CARD_GAP).round();
                    let path_h = cell_h * num::f32_from_usize(path.len());
                    let between =
                        if path.is_empty() || (detail.facts.is_empty() && detail.mode.is_none()) {
                            0.0
                        } else {
                            (gap * 0.5).round()
                        };
                    let fact_rows = detail.facts.len() + usize::from(detail.mode.is_some());
                    let height = card_pad * 2.0
                        + path_h
                        + between
                        + fact_row * num::f32_from_usize(fact_rows);
                    let row_y = rows_top
                        + num::f32_from_usize(selected.min(candidates.len() - 1)) * row_h
                        - pad;
                    {
                        let card = Rect::new(
                            card_x,
                            detail_top(row_y, height, rect.y + rect.height, margin + pad),
                            width,
                            height,
                        );
                        canvas.panel(card);
                        let x = card.x + card_pad;
                        let mut y = card.y + card_pad;
                        for line in &path {
                            canvas.mono(line, style, x, y, ui.input_text);
                            y += cell_h;
                        }
                        y += between;
                        for fact in &detail.facts {
                            let line =
                                canvas.text(fact, small, UiWeight::Regular, width - card_pad * 2.0);
                            canvas.draw(
                                &line,
                                x,
                                y + ((fact_row - ui_line_height(small)) * 0.5).round(),
                                ui.input_dim,
                            );
                            y += fact_row;
                        }
                        if let Some(mode) = &detail.mode {
                            canvas.mono(
                                &fit_name(mode, cells),
                                style,
                                x,
                                y + ((fact_row - cell_h) * 0.5).round(),
                                ui.input_dim,
                            );
                        }
                        self.menu_detail_rect = Some(card);
                    }
                }
            }
        }
        self.popup_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// How many rows of the completion menu fit in `room` pixels
    /// (from the top of the panes to the cursor's row). The app
    /// gives no more: a taller menu would cover the line being
    /// typed.
    pub fn autocomplete_fit(&self, room: f32) -> usize {
        let row_h = (self.atlas.cell_height + self.pt(measure::HISTORY_ROW_PAD))
            .max(self.pt(measure::HISTORY_ROW_LEAST))
            .round();
        let frame =
            (self.pt(measure::MENU_PAD).round() + self.pt(measure::MENU_MARGIN).round()) * 2.0;
        num::usize_from_f32(((room - frame) / row_h).floor().max(0.0))
    }

    /// The whole card of the completion menu, if it is up.
    pub const fn autocomplete_rect(&self) -> Option<Rect> {
        self.menu_rect
    }

    /// Which row of the completion menu is at (`x`, `y`), if the
    /// menu is up and the point is on one.
    pub fn autocomplete_row_at(&self, x: f32, y: f32) -> Option<usize> {
        let (rows, row_h, count) = self.menu_rows?;
        if x < rows.x || x >= rows.x + rows.width || y < rows.y {
            return None;
        }
        let index = num::usize_from_f32((y - rows.y) / row_h);
        (index < count).then_some(index)
    }

    /// The rows of the completion menu on screen: the box they fill,
    /// the height of each, and how many. `None` when it is not up.
    pub const fn autocomplete_rows(&self) -> Option<(Rect, f32, usize)> {
        self.menu_rows
    }

    /// Where the card beside the completion menu is, if it is shown.
    pub const fn autocomplete_detail_rect(&self) -> Option<Rect> {
        self.menu_detail_rect
    }

    /// Render the search bar (F14) in the top-right corner of the
    /// content area: `🔍 query▏  n/N`. Reuses `popup_instances` — the
    /// autocomplete popup and the search bar never show together.
    pub fn set_search_bar(&mut self, query: &str, position: Option<usize>, total: usize) {
        let cell_w = self.atlas.cell_width;
        let cell_h = self.atlas.cell_height;
        let baseline = self.atlas.baseline_offset;
        let style = self.default_style;
        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let top_y = self.content_top + self.padding_y * 0.5;

        let mut instances = std::mem::take(&mut self.popup_instances);
        instances.clear();
        self.menu_rows = None;
        self.menu_rect = None;
        self.menu_detail_rect = None;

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
        let left_x =
            (window_w - self.padding_x - num::f32_from_usize(width_cols) * cell_w).max(0.0);

        let bg = self.ui.popup_bg;
        let fg = self.ui.input_text;
        let accent = self.ui.search_match;
        let dim = self.ui.input_dim;

        instances.push(CellInstance {
            position: [left_x, top_y],
            size: [num::f32_from_usize(width_cols) * cell_w, cell_h],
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
            let x = left_x + num::f32_from_usize(i) * cell_w;
            self.render_glyph(ch, style, x, top_y, baseline, color, bg, &mut instances);
        }

        self.popup_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Hide the autocomplete popup.
    pub fn hide_autocomplete_popup(&mut self) {
        self.menu_rows = None;
        self.menu_rect = None;
        self.menu_detail_rect = None;
        if !self.popup_instances.is_empty() {
            self.popup_instances.clear();
            self.rebuild_combined_buffer();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: f32 = 10.0;
    const FIXED: f32 = 60.0;
    const LABEL: f32 = 80.0;

    fn columns(longest: usize, most: f32) -> Option<MenuColumns> {
        menu_columns(longest, FIXED, LABEL, CELL, 120.0, most)
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the layout is sums of these sizes, which are exact; a pixel off by any amount is the bug"
    )]
    fn the_menu_is_as_wide_as_its_longest_name_and_label() {
        let fits = columns(12, 1000.0).unwrap();
        assert_eq!((fits.name_cells, fits.label), (12, true));
        assert_eq!(fits.width, FIXED + 120.0 + LABEL);
        // Short lists keep a least width.
        assert_eq!(columns(1, 1000.0).unwrap().width, FIXED + 10.0 + LABEL);
        assert_eq!(
            menu_columns(1, 10.0, 0.0, CELL, 120.0, 1000.0)
                .unwrap()
                .width,
            120.0
        );
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the layout is sums of these sizes, which are exact; a pixel off by any amount is the bug"
    )]
    fn a_long_name_gives_way_and_the_label_stays() {
        let cut = columns(40, FIXED + LABEL + 200.0).unwrap();
        assert_eq!((cut.name_cells, cut.label), (20, true));
        assert_eq!(cut.width, FIXED + LABEL + 200.0);
        // No name is given more than the most.
        let long = columns(500, 100_000.0).unwrap();
        assert_eq!(long.name_cells, measure::MENU_MOST_NAME);
    }

    #[test]
    fn a_narrow_pane_loses_the_label_then_the_name_then_the_menu() {
        let least = num::f32_from_usize(measure::MENU_LEAST_NAME) * CELL;
        // Room for the least of a name beside the label: both.
        assert!(columns(40, FIXED + LABEL + least).unwrap().label);
        // A pixel less: the label goes and the name has its room.
        let bare = columns(40, FIXED + LABEL + least - 1.0).unwrap();
        assert!(!bare.label);
        assert_eq!(bare.name_cells, measure::MENU_LEAST_NAME + 7);
        // A short name needs less to keep its label.
        assert!(columns(3, FIXED + LABEL + 30.0).unwrap().label);
        // Never wider than its pane.
        for most in [70.0, 100.0, 250.0, 400.0] {
            let got = columns(40, most).unwrap();
            assert!(got.width <= most, "{got:?} in {most}");
        }
        // Not one cell of a name: nothing.
        assert_eq!(columns(40, FIXED + 9.0), None);
        assert_eq!(menu_columns(40, FIXED, LABEL, 0.0, 120.0, 500.0), None);
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the layout is sums of these sizes, which are exact; a pixel off by any amount is the bug"
    )]
    fn the_menu_starts_at_the_cursor_and_stays_in_its_pane() {
        // Pane from 100 to 700, a margin of 4.
        assert_eq!(menu_left(300.0, 200.0, 100.0, 600.0, 4.0), 300.0);
        assert_eq!(
            menu_left(650.0, 200.0, 100.0, 600.0, 4.0),
            496.0,
            "slid left"
        );
        assert_eq!(menu_left(50.0, 200.0, 100.0, 600.0, 4.0), 104.0);
        // Wider than its pane's room: at the pane's left, not left of it.
        assert_eq!(menu_left(300.0, 900.0, 100.0, 600.0, 4.0), 104.0);
    }

    #[test]
    fn a_name_is_cut_with_a_mark() {
        assert_eq!(fit_name("src", 8), "src");
        assert_eq!(fit_name("resources/", 10), "resources/");
        assert_eq!(fit_name("resources/", 6), "resou…");
        assert_eq!(fit_name("resources/", 1), "…");
        assert_eq!(fit_name("resources/", 0), "");
    }

    #[test]
    fn a_path_is_wrapped_onto_a_few_lines() {
        assert_eq!(wrapped("crates/flux", 20, 3), vec!["crates/flux"]);
        // A line ends after a slash where it can.
        assert_eq!(
            wrapped("crates/flux-terminal/src/state/search.rs", 34, 3),
            vec!["crates/flux-terminal/src/state/", "search.rs"]
        );
        assert_eq!(
            wrapped("crates/flux-terminal/src/state/search.rs", 26, 3),
            vec!["crates/flux-terminal/src/", "state/search.rs"]
        );
        // A name longer than a line is split where the line ends.
        assert_eq!(
            wrapped("a-very-long-name-with-no-slash.txt", 16, 3),
            vec!["a-very-long-name", "-with-no-slash.t", "xt"]
        );
        // Out of lines: the last is cut with a mark.
        assert_eq!(
            wrapped("crates/flux-terminal/src/state/search.rs", 10, 2),
            vec!["crates/", "flux-term…"]
        );
        assert!(wrapped("abc", 0, 3).is_empty());
        assert!(wrapped("", 10, 3).is_empty());
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the layout is sums of these sizes, which are exact; a pixel off by any amount is the bug"
    )]
    fn the_detail_card_goes_where_there_is_room() {
        let menu = Rect::new(200.0, 300.0, 250.0, 120.0);
        // Right of the menu, as wide as wanted.
        assert_eq!(
            detail_side(menu, 300.0, 150.0, (0.0, 1000.0), 8.0),
            Some((458.0, 300.0))
        );
        // Less room than wanted: narrower, still on the right.
        assert_eq!(
            detail_side(menu, 300.0, 150.0, (0.0, 700.0), 8.0),
            Some((458.0, 234.0))
        );
        // More room on the left: there, against the menu.
        let far = Rect::new(600.0, 300.0, 250.0, 120.0);
        assert_eq!(
            detail_side(far, 300.0, 150.0, (0.0, 1000.0), 8.0),
            Some((292.0, 300.0))
        );
        // The left room ends at the pane's edge (a sidebar is beyond
        // it): the card is cut to what is there, or not shown.
        assert_eq!(
            detail_side(far, 300.0, 150.0, (400.0, 1000.0), 8.0),
            Some((408.0, 184.0))
        );
        assert_eq!(detail_side(far, 300.0, 150.0, (460.0, 1000.0), 8.0), None);
        // Neither side has the least: none.
        let wide = Rect::new(100.0, 300.0, 800.0, 120.0);
        assert_eq!(detail_side(wide, 300.0, 150.0, (0.0, 1000.0), 8.0), None);

        // Level with its row; ending no lower than the menu; not
        // off the top of the window.
        assert_eq!(detail_top(330.0, 80.0, 600.0, 8.0), 330.0);
        assert_eq!(detail_top(590.0, 80.0, 600.0, 8.0), 520.0);
        assert_eq!(detail_top(-20.0, 80.0, 600.0, 8.0), 8.0);
        assert_eq!(detail_top(50.0, 80.0, 60.0, 8.0), 8.0);
    }

    #[test]
    fn each_kind_has_its_label_and_an_icon() {
        let kinds = [
            PopupKind::Directory,
            PopupKind::File,
            PopupKind::Symlink,
            PopupKind::Other,
        ];
        let labels: std::collections::HashSet<_> = kinds.iter().map(|k| k.label()).collect();
        assert_eq!(labels.len(), kinds.len());
        assert_eq!(PopupKind::Directory.icon(), Icon::Folder);
        assert_eq!(PopupKind::File.icon(), Icon::File);
    }
}
