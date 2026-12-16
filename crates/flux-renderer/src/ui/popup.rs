//! The completion menu, its detail card, and the find bar.
//!
//! The menu is a floating card above the cursor: each row an icon,
//! the name, and the kind in words. Built from the kit, in two
//! fonts: a name is in the terminal's own (it is what will be typed
//! into the input box under it), the kind in the UI font. Beside it
//! a second card says more about the row stood on.

use crate::atlas::{GlyphStyle, Icon, UiLine, UiWeight};
use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::kit::{Band, Canvas, ListRow, cut_to_cells, list_row_height, measure};
use flux_types::{Color, Rect, UiColors, num};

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

/// Where the completion menu is on screen, while it is up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MenuPlace {
    /// Its rows: the box they fill, the height of one, how many.
    rows: Option<(Rect, f32, usize)>,
    /// The whole card.
    rect: Option<Rect>,
    /// The card beside it, if one is shown.
    detail_rect: Option<Rect>,
}

impl MenuPlace {
    /// No menu on screen.
    pub(crate) const fn new() -> Self {
        Self {
            rows: None,
            rect: None,
            detail_rect: None,
        }
    }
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
            out.push(cut_to_cells(&rest.iter().collect::<String>(), cells));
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

/// Where the menu is asked for: its pane's left edge and width in
/// pixels, the cursor's column in that pane, and the top of the
/// cursor's row.
struct Anchor {
    pane_x: f32,
    pane_w: f32,
    col: usize,
    row_y: f32,
}

/// The menu, placed: its card, how a row's width is shared out, and
/// the sizes it is drawn at, in pixels.
struct Menu {
    rect: Rect,
    columns: MenuColumns,
    /// The space inside the card's edge, and inside each end of a row.
    pad: f32,
    row_pad: f32,
    row_h: f32,
    icon: f32,
    icon_gap: f32,
    label_gap: f32,
    /// How near the card comes to its pane's edges.
    margin: f32,
    /// The size of a row's kind in words.
    label_size: f32,
    /// Each row's kind in words, shaped.
    labels: Vec<UiLine>,
}

impl Menu {
    /// Lay the menu out for `candidates`. `None` where its pane has
    /// no room for even one cell of a name.
    fn place(
        canvas: &mut Canvas<'_>,
        candidates: &[(String, PopupKind)],
        anchor: &Anchor,
    ) -> Option<Self> {
        let (cell_w, _) = canvas.cell();
        let pad = canvas.pt(measure::MENU_PAD).round();
        let row_pad = canvas.pt(measure::MENU_ROW_PAD).round();
        let row_h = canvas.list_row_height();
        let icon = canvas.pt(measure::MENU_ICON).round();
        let icon_gap = canvas.pt(measure::HISTORY_ICON_GAP).round();
        let label_gap = canvas.pt(measure::MENU_LABEL_GAP).round();
        let margin = canvas.pt(measure::MENU_MARGIN).round();
        let label_size = canvas.pt(measure::LABEL_PT);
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
        let columns = menu_columns(
            longest,
            (pad + row_pad) * 2.0 + icon + icon_gap,
            label_gap + label_w,
            cell_w,
            canvas.pt(measure::MENU_LEAST),
            anchor.pane_w - margin * 2.0,
        )?;
        let height = pad * 2.0 + row_h * num::f32_from_usize(candidates.len());
        let left = menu_left(
            anchor.pane_x + num::f32_from_usize(anchor.col) * cell_w,
            columns.width,
            anchor.pane_x,
            anchor.pane_w,
            margin,
        );
        // It stands just clear of the cursor's row, and is not
        // pushed off the top of the window.
        let top = (anchor.row_y - margin - height).max(margin).round();
        Some(Self {
            rect: Rect::new(left, top, columns.width, height),
            columns,
            pad,
            row_pad,
            row_h,
            icon,
            icon_gap,
            label_gap,
            margin,
            label_size,
            labels,
        })
    }

    /// The top of the first row.
    fn rows_top(&self) -> f32 {
        self.rect.y + self.pad
    }

    /// The box the rows fill, the height of each, and how many.
    fn rows(&self) -> (Rect, f32, usize) {
        let count = self.labels.len();
        let rows = Rect::new(
            self.rect.x,
            self.rows_top(),
            self.columns.width,
            self.row_h * num::f32_from_usize(count),
        );
        (rows, self.row_h, count)
    }

    /// Draw the card and every row; `selected` is the lit one.
    fn draw(
        &self,
        canvas: &mut Canvas<'_>,
        candidates: &[(String, PopupKind)],
        selected: usize,
        style: GlyphStyle,
    ) {
        canvas.panel(self.rect);
        for (index, ((name, kind), label)) in candidates.iter().zip(&self.labels).enumerate() {
            let entry = Entry {
                index,
                name,
                kind: *kind,
                lit: index == selected,
            };
            self.draw_row(canvas, &entry, label, style);
        }
    }

    /// One row: its icon, as much of its name as it has cells for,
    /// and its kind in words where that is shown.
    fn draw_row(
        &self,
        canvas: &mut Canvas<'_>,
        entry: &Entry<'_>,
        label: &UiLine,
        style: GlyphStyle,
    ) {
        let (cell_w, _) = canvas.cell();
        let left = self.rect.x;
        let band = Band::new(
            self.rows_top() + num::f32_from_usize(entry.index) * self.row_h,
            self.row_h,
        );
        let (text, dim) = row_colors(canvas.ui, entry.kind, entry.lit);
        let x = left + self.pad + self.row_pad;
        let name_x = x + self.icon + self.icon_gap;
        let mark = Rect::new(
            left + self.pad,
            band.top,
            self.columns.width - self.pad * 2.0,
            self.row_h,
        );
        canvas.list_row(
            band,
            style,
            &ListRow {
                mark: entry.lit.then_some(mark),
                icon: entry.kind.icon(),
                icon_x: x,
                icon_size: self.icon,
                icon_color: text,
                text: &cut_to_cells(entry.name, self.columns.name_cells),
                text_x: name_x,
                text_color: text,
            },
        );
        if self.columns.label {
            let shown = entry.name.chars().count().min(self.columns.name_cells);
            canvas.draw(
                label,
                name_x + num::f32_from_usize(shown) * cell_w + self.label_gap,
                band.text_top(self.label_size),
                dim,
            );
        }
    }
}

/// One candidate of the menu, and where it is in the list.
struct Entry<'t> {
    index: usize,
    name: &'t str,
    kind: PopupKind,
    lit: bool,
}

/// The colors of a row's name and of its kind in words. On the lit
/// row everything is in the one color made to be read on it.
const fn row_colors(ui: &UiColors, kind: PopupKind, lit: bool) -> (Color, Color) {
    match kind {
        _ if lit => (ui.popup_selected_text, ui.popup_selected_text),
        PopupKind::Directory => (ui.popup_directory, ui.input_dim),
        PopupKind::Symlink => (ui.popup_symlink, ui.input_dim),
        PopupKind::File | PopupKind::Other => (ui.popup_file, ui.input_dim),
    }
}

/// The card beside the menu, placed: where it is, and what its
/// lines are.
struct DetailCard {
    rect: Rect,
    /// The space inside its edge.
    pad: f32,
    /// The path, on the lines it is wrapped onto.
    path: Vec<String>,
    /// The gap between the path and the facts under it.
    gap: f32,
    /// The height of a fact's row, and the cells a line has.
    fact_row: f32,
    cells: usize,
}

impl DetailCard {
    /// Lay the card out beside `menu`, level with the row at
    /// `lit_row`, between the pane's left edge and the window's right
    /// (`bounds`). `None` where there is nothing to say, or no side
    /// has room for it.
    fn place(
        canvas: &Canvas<'_>,
        detail: &MenuDetail,
        menu: &Menu,
        lit_row: usize,
        bounds: (f32, f32),
    ) -> Option<Self> {
        if detail.path.is_empty() && detail.facts.is_empty() && detail.mode.is_none() {
            return None;
        }
        let (cell_w, cell_h) = canvas.cell();
        let edge = menu.margin + menu.pad;
        let (card_x, width) = detail_side(
            menu.rect,
            canvas.pt(measure::MENU_DETAIL_WIDTH).round(),
            canvas.pt(measure::MENU_DETAIL_LEAST).round(),
            bounds,
            edge,
        )?;
        let pad = canvas.pt(measure::CARD_PAD).round();
        let fact_row = canvas.pt(measure::CARD_ROW).round();
        let cells = num::usize_from_f32(((width - pad * 2.0).max(0.0) / cell_w).floor());
        let path = wrapped(&detail.path, cells, measure::MENU_DETAIL_PATH_LINES);
        let path_h = cell_h * num::f32_from_usize(path.len());
        let gap = if path.is_empty() || (detail.facts.is_empty() && detail.mode.is_none()) {
            0.0
        } else {
            (canvas.pt(measure::CARD_GAP).round() * 0.5).round()
        };
        let fact_rows = detail.facts.len() + usize::from(detail.mode.is_some());
        let height = pad * 2.0 + path_h + gap + fact_row * num::f32_from_usize(fact_rows);
        let row_y = menu.rows_top() + num::f32_from_usize(lit_row) * menu.row_h - menu.pad;
        let top = detail_top(row_y, height, menu.rect.y + menu.rect.height, edge);
        Some(Self {
            rect: Rect::new(card_x, top, width, height),
            pad,
            path,
            gap,
            fact_row,
            cells,
        })
    }

    /// Draw the card: the path, the facts each on a line, and who
    /// may do what with it.
    fn draw(&self, canvas: &mut Canvas<'_>, detail: &MenuDetail, style: GlyphStyle) {
        let ui = canvas.ui;
        let (_, cell_h) = canvas.cell();
        let small = canvas.pt(measure::DETAIL_PT);
        canvas.panel(self.rect);
        let x = self.rect.x + self.pad;
        let mut y = self.rect.y + self.pad;
        for line in &self.path {
            canvas.mono(line, style, x, y, ui.input_text);
            y += cell_h;
        }
        y += self.gap;
        for fact in &detail.facts {
            let room = self.rect.width - self.pad * 2.0;
            let line = canvas.text(fact, small, UiWeight::Regular, room);
            let band = Band::new(y, self.fact_row);
            canvas.draw(&line, x, band.text_top(small), ui.input_dim);
            y += self.fact_row;
        }
        if let Some(mode) = &detail.mode {
            let band = Band::new(y, self.fact_row);
            let mode = cut_to_cells(mode, self.cells);
            canvas.mono(&mode, style, x, band.center(cell_h), ui.input_dim);
        }
    }
}

/// What the find bar says after the query: where among the matches
/// the view is, how many there are, or that there are none.
fn find_status(query: &str, position: Option<usize>, total: usize) -> String {
    match (total, position) {
        (0, _) if query.is_empty() => String::new(),
        (0, _) => "no matches".to_string(),
        (_, Some(at)) => format!("{at}/{total}"),
        (_, None) => format!("{total}"),
    }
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
        self.forget_menu();
        if !candidates.is_empty() {
            let style = self.default_style;
            let ui = self.ui.clone();
            let window_w = num::f32_from_u32(self.gpu.surface_config.width);
            let [pane_x, pane_w] = pane_span;
            let anchor = Anchor {
                pane_x,
                pane_w,
                col: anchor_col,
                row_y: anchor_row_y,
            };
            let mut canvas = self.canvas(&ui, &mut instances);
            if let Some(menu) = Menu::place(&mut canvas, candidates, &anchor) {
                menu.draw(&mut canvas, candidates, selected, style);
                // The card beside it, level with the lit row, where
                // a side has room for it.
                let lit_row = selected.min(candidates.len() - 1);
                let card = detail.and_then(|detail| {
                    DetailCard::place(&canvas, detail, &menu, lit_row, (pane_x, window_w))
                });
                if let (Some(card), Some(detail)) = (&card, detail) {
                    card.draw(&mut canvas, detail, style);
                }
                self.menu = MenuPlace {
                    rows: Some(menu.rows()),
                    rect: Some(menu.rect),
                    detail_rect: card.map(|card| card.rect),
                };
            }
        }
        self.popup_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Forget where the completion menu and its card were.
    const fn forget_menu(&mut self) {
        self.menu = MenuPlace::new();
    }

    /// How many rows of the completion menu fit in `room` pixels
    /// (from the top of the panes to the cursor's row). The app
    /// gives no more: a taller menu would cover the line being
    /// typed.
    pub fn autocomplete_fit(&self, room: f32) -> usize {
        let row_h = list_row_height(self.atlas.cell_height, self.ui_scale);
        let frame =
            (self.pt(measure::MENU_PAD).round() + self.pt(measure::MENU_MARGIN).round()) * 2.0;
        num::usize_from_f32(((room - frame) / row_h).floor().max(0.0))
    }

    /// The whole card of the completion menu, if it is up.
    pub const fn autocomplete_rect(&self) -> Option<Rect> {
        self.menu.rect
    }

    /// Which row of the completion menu is at (`x`, `y`), if the
    /// menu is up and the point is on one.
    pub fn autocomplete_row_at(&self, x: f32, y: f32) -> Option<usize> {
        let (rows, row_h, count) = self.menu.rows?;
        if x < rows.x || x >= rows.x + rows.width || y < rows.y {
            return None;
        }
        let index = num::usize_from_f32((y - rows.y) / row_h);
        (index < count).then_some(index)
    }

    /// The rows of the completion menu on screen: the box they fill,
    /// the height of each, and how many. `None` when it is not up.
    pub const fn autocomplete_rows(&self) -> Option<(Rect, f32, usize)> {
        self.menu.rows
    }

    /// Where the card beside the completion menu is, if it is shown.
    pub const fn autocomplete_detail_rect(&self) -> Option<Rect> {
        self.menu.detail_rect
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
        self.forget_menu();

        let status = find_status(query, position, total);
        // ` ⌕ query▏  status ` — the caret is a thin cell after the query.
        let text = format!(" ⌕ {query}▏  {status} ");
        let width = num::f32_from_usize(text.chars().count().max(24)) * cell_w;
        let left_x = (window_w - self.padding_x - width).max(0.0);

        let bg = self.ui.popup_bg;
        let accent = self.ui.search_match;
        instances.push(CellInstance::solid([left_x, top_y], [width, cell_h], bg));
        // Accent stripe on the left edge.
        instances.push(CellInstance::solid([left_x, top_y], [2.0, cell_h], accent));

        let query_len = query.chars().count();
        for (i, ch) in text.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            // Positions: 1 = magnifier, 3..3+len = query, then caret, then status.
            let color = if i == 1 {
                accent
            } else if i > 3 + query_len {
                self.ui.input_dim
            } else {
                self.ui.input_text
            };
            let x = left_x + num::f32_from_usize(i) * cell_w;
            self.render_glyph(ch, style, x, top_y, baseline, color, bg, &mut instances);
        }

        self.popup_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Hide the autocomplete popup.
    pub fn hide_autocomplete_popup(&mut self) {
        self.forget_menu();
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
        assert_eq!(cut_to_cells("src", 8), "src");
        assert_eq!(cut_to_cells("resources/", 10), "resources/");
        assert_eq!(cut_to_cells("resources/", 6), "resou…");
        assert_eq!(cut_to_cells("resources/", 1), "…");
        assert_eq!(cut_to_cells("resources/", 0), "");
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
