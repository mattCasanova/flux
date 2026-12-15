//! The overlay panel — one modal box drawn over a dimmed window.
//!
//! Two features share it: the shortcut cheat sheet (several columns of
//! headed rows, nothing selected) and the command palette (a search
//! line, one column, a highlighted row). The app decides the content;
//! this module decides where every string goes ([`layout`], pure and
//! tested) and paints it.

use crate::atlas::{Icon, UiWeight, ui_line_height};
use crate::renderer::Renderer;
use crate::ui::kit;
use flux_types::{Color, Rect};

/// What to show. Rows are counted across sections for `selected`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayPanel {
    pub title: String,
    /// The text typed so far. `Some` draws a search line with a cursor
    /// and pins the panel near the top so results growing or
    /// shrinking do not move it.
    pub query: Option<String>,
    pub sections: Vec<OverlaySection>,
    /// Highlighted row, counted across all sections.
    pub selected: Option<usize>,
    /// Columns the sections flow into (at least 1).
    pub columns: usize,
    /// Dim line along the bottom: how to use or leave the panel.
    pub footer: String,
    /// Least width of one column, in cells. The palette sets it to
    /// fit its widest possible row, so the box keeps one width while
    /// the results change under it. 0 = size to the content.
    pub min_column_cells: usize,
    /// Leave the window behind the panel undimmed: for a panel whose
    /// choices show in that window as they are highlighted.
    pub clear_backdrop: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlaySection {
    pub heading: Option<String>,
    pub rows: Vec<OverlayRow>,
}

/// One line: what it is on the left, its shortcut on the right.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayRow {
    pub label: String,
    pub hint: String,
}

/// How a run of text is colored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Title,
    Heading,
    Label,
    Hint,
    Dim,
    Prompt,
}

/// A string placed at a cell position inside the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Run {
    col: usize,
    row: usize,
    text: String,
    style: Style,
}

/// Where everything goes, in cells relative to the panel's top-left.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Layout {
    cols: usize,
    rows: usize,
    runs: Vec<Run>,
    /// Highlight bar behind the selected row: (col, row, width).
    selection: Option<(usize, usize, usize)>,
    /// Cursor block after the query text: (col, row).
    cursor: Option<(usize, usize)>,
    /// Width of one column of rows, in cells.
    column_cells: usize,
    /// The bar of every row shown, selected or not, with the row's
    /// index: (index, col, row, width). What a pointer can land on.
    bars: Vec<(usize, usize, usize, usize)>,
}

/// What of the overlay a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayHit {
    /// No overlay there: the dimmed window, or no overlay at all.
    Outside,
    /// The panel, but no row of it.
    Panel,
    /// The row with this index, counted across sections as
    /// [`OverlayPanel::selected`] is.
    Row(usize),
}

/// The panel's look, in points.
const PANEL_RADIUS: f32 = 10.0;
const ROW_RADIUS: f32 = 6.0;
const PANEL_SHADOW_BLUR: f32 = 28.0;
const PANEL_SHADOW_DROP: f32 = 10.0;
const PANEL_SHADOW_ALPHA: f32 = 0.5;
/// Text size and the height of one row of the panel, in points.
const TEXT_PT: f32 = 13.0;
const TITLE_PT: f32 = 15.0;
const ROW_PT: f32 = 22.0;
/// The panel is laid out on a grid of rows and narrow columns. A
/// column is this share of the text size: a little more than the
/// UI font's average letter, so a string of n letters nearly always
/// fits n columns. One that does not is cut when it is drawn.
const UNIT_PER_TEXT: f32 = 0.5;
/// The search icon at the start of the search line, in points.
const SEARCH_ICON_PT: f32 = 14.0;
/// Width of the text cursor in the search line, in points.
const CARET_PT: f32 = 1.5;
/// How far the search field reaches above and below its row.
const FIELD_BLEED_PT: f32 = 5.0;
/// Least space between a label and its hint, in points.
const HINT_GAP_PT: f32 = 14.0;

/// Grid columns between the panel edge and its text.
const PAD_COLS: usize = 2;
const PAD_ROWS: usize = 1;
/// Cells between two columns of rows.
const COLUMN_GAP: usize = 4;
/// Least space between a label and its hint.
const HINT_GAP: usize = 3;
/// A column is never narrower than this, so a short list still reads
/// as a panel and a palette does not jitter as results change.
const MIN_COLUMN: usize = 40;
/// The room kept before the search text, in cells: a search icon is
/// drawn there. (The text itself is only a stand-in for the layout.)
const PROMPT: &str = "❯  ";

fn width(text: &str) -> usize {
    text.chars().count()
}

/// `text` cut to `max` cells, ending in `…` when something was cut.
fn fit(text: &str, max: usize) -> String {
    if width(text) <= max {
        return text.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let mut out: String = text.chars().take(max - 1).collect();
    out.push('…');
    out
}

/// One line of a column before it is given a position.
enum Line<'a> {
    Heading(&'a str),
    /// A row and its index across all sections.
    Row(usize, &'a OverlayRow),
    Blank,
}

/// Flow the sections into `columns` columns of roughly equal height.
/// A section never splits across columns.
fn flow(sections: &[OverlaySection], columns: usize) -> Vec<Vec<Line<'_>>> {
    let section_height = |s: &OverlaySection| s.rows.len() + usize::from(s.heading.is_some());
    // Blank line between sections that share a column.
    let total: usize =
        sections.iter().map(section_height).sum::<usize>() + sections.len().saturating_sub(1);
    let target = total.div_ceil(columns.max(1)).max(1);

    let mut out: Vec<Vec<Line<'_>>> = vec![Vec::new()];
    let mut index = 0;
    for section in sections {
        let height = section_height(section);
        let current = out.last().map_or(0, Vec::len);
        let needed = if current == 0 { height } else { height + 1 };
        // A section goes where its middle falls: it may run past the
        // target rather than leave the column half empty.
        if current > 0 && current + needed.div_ceil(2) > target && out.len() < columns {
            out.push(Vec::new());
        }
        let Some(column) = out.last_mut() else {
            unreachable!("out starts with one column and only grows");
        };
        if !column.is_empty() {
            column.push(Line::Blank);
        }
        if let Some(heading) = &section.heading {
            column.push(Line::Heading(heading));
        }
        for row in &section.rows {
            column.push(Line::Row(index, row));
            index += 1;
        }
    }
    out
}

/// Most columns a panel is re-flowed into to avoid cutting it.
const MAX_COLUMNS: usize = 4;

/// Place every string of `panel` in a box that fits `max_cols` x
/// `max_rows` cells.
///
/// A panel too tall for the window is re-flowed into more columns
/// (up to [`MAX_COLUMNS`]) while they fit at full width — a short
/// window gets a wider cheat sheet, not a cut one. What still does not
/// fit is cut visibly: long labels end in `…`, and a column that lost
/// lines ends in a `…` line.
fn layout(panel: &OverlayPanel, max_cols: usize, max_rows: usize) -> Layout {
    let first = panel.columns.max(1);
    let mut best = layout_with(panel, first, max_cols, max_rows);
    // The palette is a list under a search line: it scrolls instead.
    if panel.query.is_some() {
        return best.layout;
    }
    for columns in first + 1..=MAX_COLUMNS {
        if !best.cut {
            break;
        }
        let wider = layout_with(panel, columns, max_cols, max_rows);
        if wider.squeezed {
            break;
        }
        best = wider;
    }
    best.layout
}

struct Attempt {
    layout: Layout,
    /// Body lines were dropped for lack of height.
    cut: bool,
    /// Columns are narrower than their content wants.
    squeezed: bool,
}

fn layout_with(panel: &OverlayPanel, columns: usize, max_cols: usize, max_rows: usize) -> Attempt {
    let all_rows = || panel.sections.iter().flat_map(|s| s.rows.iter());
    let label_w = all_rows().map(|r| width(&r.label)).max().unwrap_or(0);
    let hint_w = all_rows().map(|r| width(&r.hint)).max().unwrap_or(0);
    let heading_w = panel
        .sections
        .iter()
        .filter_map(|s| s.heading.as_deref())
        .map(width)
        .max()
        .unwrap_or(0);

    // Widest a column may be so that all of them fit the window.
    let chrome = PAD_COLS * 2 + COLUMN_GAP * (columns - 1);
    let fit_w = max_cols.saturating_sub(chrome) / columns;
    // The title and footer span all columns; widen the columns until
    // they fit too, rather than cutting the one line that says how to
    // get out.
    let span_w = width(&panel.title).max(width(&panel.footer));
    let span_share = span_w
        .saturating_sub(COLUMN_GAP * (columns - 1))
        .div_ceil(columns);
    let wanted_w = (label_w + HINT_GAP + hint_w)
        .max(heading_w)
        .max(span_share)
        .max(panel.min_column_cells)
        .max(MIN_COLUMN);
    let column_w = wanted_w.min(fit_w).max(1);
    let squeezed = column_w < wanted_w;
    let cols = (chrome + column_w * columns).min(max_cols.max(1));
    let inner_w = cols.saturating_sub(PAD_COLS * 2);

    let mut runs = Vec::new();
    let mut selection = None;
    let mut bars = Vec::new();
    let mut cursor = None;
    let mut row = PAD_ROWS;

    runs.push(Run {
        col: PAD_COLS,
        row,
        text: fit(&panel.title, inner_w),
        style: Style::Title,
    });
    row += 2;

    if let Some(query) = &panel.query {
        let prompt_w = width(PROMPT);
        let room = inner_w.saturating_sub(prompt_w + 1);
        // Keep the END of a long query in view — that is where typing happens.
        let shown: String = if width(query) > room {
            let skip = width(query) - room;
            query.chars().skip(skip).collect()
        } else {
            query.clone()
        };
        runs.push(Run {
            col: PAD_COLS,
            row,
            text: PROMPT.to_string(),
            style: Style::Prompt,
        });
        cursor = Some((PAD_COLS + prompt_w + width(&shown), row));
        runs.push(Run {
            col: PAD_COLS + prompt_w,
            row,
            text: shown,
            style: Style::Label,
        });
        row += 2;
    }

    let footer_rows = if panel.footer.is_empty() { 0 } else { 2 };
    let body_top = row;
    let body_room = max_rows.saturating_sub(body_top + footer_rows + PAD_ROWS);
    let flowed = flow(&panel.sections, columns);
    let body_rows = flowed
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .min(body_room);

    let cut = flowed.iter().any(|lines| lines.len() > body_rows);
    for (column_index, lines) in flowed.iter().enumerate() {
        let col = PAD_COLS + column_index * (column_w + COLUMN_GAP);
        // A column that loses lines gives its last row to a `…`.
        let lost_lines = lines.len() > body_rows;
        let shown = if lost_lines {
            body_rows.saturating_sub(1)
        } else {
            body_rows
        };
        if lost_lines && body_rows > 0 {
            runs.push(Run {
                col,
                row: body_top + body_rows - 1,
                text: "…".into(),
                style: Style::Dim,
            });
        }
        for (line_index, line) in lines.iter().take(shown).enumerate() {
            let row = body_top + line_index;
            match line {
                Line::Blank => {}
                Line::Heading(text) => runs.push(Run {
                    col,
                    row,
                    text: fit(text, column_w),
                    style: Style::Heading,
                }),
                Line::Row(index, item) => {
                    let hint = fit(&item.hint, column_w);
                    let hint_cells = width(&hint);
                    let label_room = if hint_cells == 0 {
                        column_w
                    } else {
                        column_w.saturating_sub(hint_cells + HINT_GAP)
                    };
                    // One cell of bleed on each side of the text.
                    bars.push((*index, col - 1, row, column_w + 2));
                    if panel.selected == Some(*index) {
                        selection = Some((col - 1, row, column_w + 2));
                    }
                    runs.push(Run {
                        col,
                        row,
                        text: fit(&item.label, label_room),
                        style: Style::Label,
                    });
                    runs.push(Run {
                        col: col + column_w - hint_cells,
                        row,
                        text: hint,
                        style: Style::Hint,
                    });
                }
            }
        }
    }
    row = body_top + body_rows;

    if !panel.footer.is_empty() {
        row += 1;
        runs.push(Run {
            col: PAD_COLS,
            row,
            text: fit(&panel.footer, inner_w),
            style: Style::Dim,
        });
        row += 1;
    }

    // Whatever the window's size, nothing is placed outside the box.
    let rows = (row + PAD_ROWS).min(max_rows.max(1));
    for run in &mut runs {
        run.text = fit(&run.text, cols.saturating_sub(run.col));
    }
    runs.retain(|run| !run.text.is_empty() && run.row < rows);
    let selection = selection
        .filter(|(col, row, _)| *row < rows && *col < cols)
        .map(|(col, row, cells)| (col, row, cells.min(cols - col)));
    let cursor = cursor.filter(|(col, row)| *row < rows && *col < cols);
    let bars = bars
        .into_iter()
        .filter(|(_, col, row, _)| *row < rows && *col < cols)
        .map(|(index, col, row, cells)| (index, col, row, cells.min(cols - col)))
        .collect();
    Attempt {
        layout: Layout {
            cols,
            rows,
            runs,
            selection,
            cursor,
            column_cells: column_w,
            bars,
        },
        cut,
        squeezed,
    }
}

impl Renderer {
    /// How many body lines (headings, rows, blanks) an overlay with
    /// this shape can show in the current window. The palette uses it
    /// to decide how many results to pass.
    pub fn overlay_body_capacity(&self, has_query: bool, has_footer: bool) -> usize {
        let (_, max_rows) = self.overlay_max_cells();
        let fixed =
            PAD_ROWS * 2 + 2 + if has_query { 2 } else { 0 } + if has_footer { 2 } else { 0 };
        max_rows.saturating_sub(fixed)
    }

    /// The panel's grid on this screen, in pixels: the width of one
    /// column and the height of one row.
    fn overlay_grid(&self) -> (f32, f32) {
        let unit = (self.pt(TEXT_PT) * UNIT_PER_TEXT).round().max(1.0);
        (unit, self.pt(ROW_PT).round().max(1.0))
    }

    /// The largest panel, in cells, that leaves a margin inside the window.
    fn overlay_max_cells(&self) -> (usize, usize) {
        let window_w = self.gpu.surface_config.width as f32;
        let window_h = self.gpu.surface_config.height as f32 - self.content_top;
        let (unit, row_h) = self.overlay_grid();
        let cols = (window_w / unit) as usize;
        let rows = (window_h / row_h) as usize;
        (cols.saturating_sub(4).max(1), rows.saturating_sub(2).max(1))
    }

    /// What of the overlay the point (`x`, `y`), in pixels, is over.
    pub fn overlay_hit(&self, x: f32, y: f32) -> OverlayHit {
        let inside = |r: &Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
        if !self.overlay_rect.as_ref().is_some_and(inside) {
            return OverlayHit::Outside;
        }
        self.overlay_rows
            .iter()
            .find(|(rect, _)| inside(rect))
            .map_or(OverlayHit::Panel, |(_, index)| OverlayHit::Row(*index))
    }

    /// The middle of row `index` of the overlay on screen, in pixels:
    /// where a test clicks.
    #[doc(hidden)]
    pub fn overlay_row_center(&self, index: usize) -> Option<(f32, f32)> {
        self.overlay_rows
            .iter()
            .find(|(_, row)| *row == index)
            .map(|(rect, _)| (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5))
    }

    /// The row marked as under the pointer, if any.
    #[doc(hidden)]
    pub fn overlay_hover(&self) -> Option<usize> {
        self.overlay_hover
    }

    /// The row the overlay on screen shows as selected, if any.
    pub fn overlay_selected(&self) -> Option<usize> {
        self.overlay_panel.as_ref().and_then(|panel| panel.selected)
    }

    /// Mark the row under the pointer (or none). True if that changed
    /// what is on screen.
    pub fn set_overlay_hover(&mut self, row: Option<usize>) -> bool {
        if self.overlay_hover == row {
            return false;
        }
        self.overlay_hover = row;
        match self.overlay_panel.clone() {
            // Rows for reading are not marked: nothing to draw again.
            Some(panel) if panel.query.is_none() => false,
            Some(panel) => {
                self.set_overlay(Some(&panel));
                true
            }
            None => false,
        }
    }

    /// Show `panel` over everything else, or hide it with `None`.
    pub fn set_overlay(&mut self, panel: Option<&OverlayPanel>) {
        let mut instances = std::mem::take(&mut self.overlay_instances);
        instances.clear();
        self.overlay_rows.clear();
        self.overlay_rect = None;
        let Some(panel) = panel else {
            self.overlay_panel = None;
            self.overlay_hover = None;
            self.overlay_instances = instances;
            self.rebuild_combined_buffer();
            return;
        };
        if self.overlay_panel.as_ref() != Some(panel) {
            self.overlay_panel = Some(panel.clone());
        }

        let (cell_w, cell_h) = self.overlay_grid();
        let window_w = self.gpu.surface_config.width as f32;
        let window_h = self.gpu.surface_config.height as f32;
        let (max_cols, max_rows) = self.overlay_max_cells();
        let placed = layout(panel, max_cols, max_rows);

        let panel_w = placed.cols as f32 * cell_w;
        let panel_h = placed.rows as f32 * cell_h;
        let x = ((window_w - panel_w) * 0.5).max(0.0).floor();
        let free_h = (window_h - self.content_top - panel_h).max(0.0);
        let y = if panel.query.is_some() {
            // Pinned: results growing or shrinking must not move the box.
            self.content_top + cell_h.min(free_h)
        } else {
            self.content_top + (free_h * 0.5).floor()
        };

        let ui = self.ui.clone();
        let panel_bg = ui.popup_bg;
        // Dim everything behind (unless the panel asks not to), then
        // a 1px border and the panel.
        if !panel.clear_backdrop {
            instances.push(kit::fill(
                Rect::new(0.0, 0.0, window_w, window_h),
                Color::new(0.0, 0.0, 0.0, 0.45),
            ));
        }
        // A soft shadow lifts the panel off what is behind it; the
        // panel itself has round corners and a thin border.
        // Whole pixels: a box whose edge falls between two loses half
        // of its border there.
        let (y, panel_w, panel_h) = (y.round(), panel_w.round(), panel_h.round());
        let panel_rect = Rect::new(x, y, panel_w, panel_h);
        let radius = self.pt(PANEL_RADIUS);
        instances.extend(kit::shadow(
            panel_rect,
            radius,
            self.pt(PANEL_SHADOW_BLUR),
            (0.0, self.pt(PANEL_SHADOW_DROP)),
            Color::new(0.0, 0.0, 0.0, PANEL_SHADOW_ALPHA),
        ));
        instances.push(kit::outlined(
            panel_rect,
            radius,
            self.pt(1.0),
            panel_bg,
            ui.divider,
        ));

        let bar = |col: usize, row: usize, cells: usize| {
            Rect::new(
                x + col as f32 * cell_w,
                y + row as f32 * cell_h,
                cells as f32 * cell_w,
                cell_h,
            )
        };
        self.overlay_rect = Some(panel_rect);
        self.overlay_rows = placed
            .bars
            .iter()
            .map(|&(index, col, row, cells)| (bar(col, row, cells), index))
            .collect();
        // The row under the pointer, in a panel whose rows can be
        // picked: a fainter bar than the selected row's.
        if panel.query.is_some()
            && let Some(hover) = self.overlay_hover
            && panel.selected != Some(hover)
            && let Some(&(_, col, row, cells)) =
                placed.bars.iter().find(|(index, ..)| *index == hover)
        {
            let faint = Color::new(
                (panel_bg.r + ui.popup_selected_bg.r) * 0.5,
                (panel_bg.g + ui.popup_selected_bg.g) * 0.5,
                (panel_bg.b + ui.popup_selected_bg.b) * 0.5,
                1.0,
            );
            instances.push(kit::rounded(
                bar(col, row, cells),
                self.pt(ROW_RADIUS),
                faint,
            ));
        }
        if let Some((col, row, cells)) = placed.selection {
            instances.push(kit::rounded(
                Rect::new(
                    x + col as f32 * cell_w,
                    y + row as f32 * cell_h,
                    cells as f32 * cell_w,
                    cell_h,
                ),
                self.pt(ROW_RADIUS),
                ui.popup_selected_bg,
            ));
        }
        let text_size = self.pt(TEXT_PT);
        let title_size = self.pt(TITLE_PT);
        let right_edge = x + (placed.cols.saturating_sub(PAD_COLS)) as f32 * cell_w;
        let hint_gap = self.pt(HINT_GAP_PT);
        let top_of = |row: usize, size: f32| {
            y + row as f32 * cell_h + ((cell_h - ui_line_height(size)) * 0.5).round()
        };

        // The search line sits in its own field, and the text cursor
        // stands just after what has been typed.
        if let Some((cursor_col, row)) = placed.cursor {
            let typed = placed
                .runs
                .iter()
                .find(|run| run.row == row && run.style == Style::Label);
            let field_left = x + (PAD_COLS as f32 - 1.0) * cell_w;
            let bleed = self.pt(FIELD_BLEED_PT);
            instances.push(kit::outlined(
                Rect::new(
                    field_left,
                    y + row as f32 * cell_h - bleed,
                    right_edge + cell_w - field_left,
                    cell_h + bleed * 2.0,
                ),
                self.pt(ROW_RADIUS),
                self.pt(1.0),
                ui.popup_selected_bg,
                ui.divider,
            ));
            let (left, typed_w) = match typed {
                Some(run) => {
                    let left = x + run.col as f32 * cell_w;
                    let line = self.fit_ui_tail(
                        &run.text,
                        text_size,
                        UiWeight::Regular,
                        right_edge - left,
                    );
                    (left, line.width)
                }
                None => (x + cursor_col as f32 * cell_w, 0.0),
            };
            let caret_h = (text_size * 1.25).round();
            instances.push(kit::fill(
                Rect::new(
                    (left + typed_w + self.pt(1.0)).round(),
                    y + row as f32 * cell_h + ((cell_h - caret_h) * 0.5).round(),
                    self.pt(CARET_PT),
                    caret_h,
                ),
                ui.cursor,
            ));
        }

        // Text is placed by its real width, known only here. A hint
        // ends on its column's right edge and is kept whole while
        // there is room; the label before it gets what is left.
        let mut runs = placed.runs.iter().peekable();
        while let Some(run) = runs.next() {
            let (fg, size, weight) = match run.style {
                Style::Title => (ui.input_text, title_size, UiWeight::Semibold),
                Style::Heading => (ui.accent, text_size, UiWeight::Semibold),
                Style::Label => (ui.input_text, text_size, UiWeight::Regular),
                Style::Hint => (ui.input_dim, text_size, UiWeight::Regular),
                Style::Dim => (ui.input_dim, text_size, UiWeight::Regular),
                Style::Prompt => (ui.accent, text_size, UiWeight::Regular),
            };
            let left = x + run.col as f32 * cell_w;
            let on_cursor_row = placed.cursor.is_some_and(|(_, row)| row == run.row);
            let mut room = right_edge - left;
            // A heading or a row keeps to its own column, so one that
            // is wider than its cells cannot run into the next.
            if matches!(run.style, Style::Heading | Style::Label) && !on_cursor_row {
                let stride = placed.column_cells + COLUMN_GAP;
                let column = run.col.saturating_sub(PAD_COLS) / stride.max(1);
                let column_right =
                    x + (PAD_COLS + column * stride + placed.column_cells) as f32 * cell_w;
                room = room.min(column_right - left);
            }
            if run.style == Style::Label
                && let Some(hint) =
                    runs.next_if(|next| next.style == Style::Hint && next.row == run.row)
            {
                let hint_right = x + (hint.col + width(&hint.text)) as f32 * cell_w;
                let line = self.fit_ui(&hint.text, text_size, UiWeight::Regular, hint_right - left);
                let hint_left = hint_right - line.width;
                self.push_ui_line(
                    &line,
                    hint_left,
                    top_of(hint.row, text_size),
                    ui.input_dim,
                    &mut instances,
                );
                room = hint_left - hint_gap - left;
            }
            if run.style == Style::Prompt {
                let icon = self.pt(SEARCH_ICON_PT).round();
                let row_top = y + run.row as f32 * cell_h;
                self.push_icon(
                    Icon::Search,
                    left,
                    row_top + ((cell_h - icon) * 0.5).round(),
                    icon,
                    ui.input_dim,
                    &mut instances,
                );
                continue;
            }
            // What is typed keeps its end in view: that is where the
            // typing happens.
            let line = if on_cursor_row && run.style == Style::Label {
                self.fit_ui_tail(&run.text, size, weight, room.max(0.0))
            } else {
                self.fit_ui(&run.text, size, weight, room.max(0.0))
            };
            // A hint with no label before it still ends on its edge.
            let start = if run.style == Style::Hint {
                left + width(&run.text) as f32 * cell_w - line.width
            } else {
                left
            };
            self.push_ui_line(&line, start, top_of(run.row, size), fg, &mut instances);
        }

        self.overlay_instances = instances;
        self.rebuild_combined_buffer();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(label: &str, hint: &str) -> OverlayRow {
        OverlayRow {
            label: label.into(),
            hint: hint.into(),
        }
    }

    fn section(heading: &str, rows: &[(&str, &str)]) -> OverlaySection {
        OverlaySection {
            heading: Some(heading.into()),
            rows: rows.iter().map(|(l, h)| row(l, h)).collect(),
        }
    }

    fn run<'a>(layout: &'a Layout, text: &str) -> &'a Run {
        layout
            .runs
            .iter()
            .find(|r| r.text == text)
            .unwrap_or_else(|| panic!("no run {text:?} in {:#?}", layout.runs))
    }

    fn sheet() -> OverlayPanel {
        OverlayPanel {
            title: "Keyboard shortcuts".into(),
            query: None,
            sections: vec![
                section("Tabs", &[("New tab", "Cmd+T"), ("Close tab", "Cmd+W")]),
                section("Panes", &[("Split right", "Cmd+D")]),
                section("Edit", &[("Copy", "Cmd+C"), ("Paste", "Cmd+V")]),
            ],
            selected: None,
            columns: 2,
            footer: "Esc to close".into(),
            min_column_cells: 0,
            clear_backdrop: false,
        }
    }

    #[test]
    fn title_body_and_footer_stack_with_padding() {
        let placed = layout(&sheet(), 200, 60);
        assert_eq!(run(&placed, "Keyboard shortcuts").row, PAD_ROWS);
        let tabs = run(&placed, "Tabs");
        assert_eq!((tabs.col, tabs.row), (PAD_COLS, PAD_ROWS + 2));
        assert_eq!(run(&placed, "New tab").row, tabs.row + 1);
        let footer = run(&placed, "Esc to close");
        assert_eq!(placed.rows, footer.row + 1 + PAD_ROWS);
        assert!(placed.selection.is_none() && placed.cursor.is_none());
    }

    #[test]
    fn sections_flow_into_balanced_columns_without_splitting() {
        let placed = layout(&sheet(), 200, 60);
        let tabs = run(&placed, "Tabs");
        let panes = run(&placed, "Panes");
        let edit = run(&placed, "Edit");
        // 3 + 1 + 2 + 1 + 3 = 10 lines → target 5 per column. Panes'
        // middle falls inside the first column, so it stays with Tabs;
        // Edit starts the second at the top.
        assert_eq!(panes.col, tabs.col);
        assert_eq!(panes.row, tabs.row + 4, "blank line between sections");
        assert!(edit.col > tabs.col);
        assert_eq!(edit.row, tabs.row);
        assert_eq!(run(&placed, "Copy").col, edit.col);
    }

    #[test]
    fn hints_are_right_aligned_within_their_column() {
        let placed = layout(&sheet(), 200, 60);
        let first = run(&placed, "Cmd+T");
        let second = run(&placed, "Cmd+W");
        assert_eq!(first.col + width("Cmd+T"), second.col + width("Cmd+W"));
        // Column is MIN_COLUMN wide here; the hint ends on its edge.
        assert_eq!(first.col + width("Cmd+T"), PAD_COLS + MIN_COLUMN);
        assert_eq!(placed.cols, PAD_COLS * 2 + MIN_COLUMN * 2 + COLUMN_GAP);
    }

    #[test]
    fn palette_has_a_search_line_cursor_and_selection() {
        let palette = OverlayPanel {
            title: "Command palette".into(),
            query: Some("spl".into()),
            sections: vec![OverlaySection {
                heading: None,
                rows: vec![
                    row("Split right", "Cmd+D"),
                    row("Split down", "Cmd+Shift+D"),
                ],
            }],
            selected: Some(1),
            columns: 1,
            footer: String::new(),
            min_column_cells: 0,
            clear_backdrop: false,
        };
        let placed = layout(&palette, 200, 60);
        let query = run(&placed, "spl");
        assert_eq!(query.row, PAD_ROWS + 2);
        assert_eq!(placed.cursor, Some((query.col + 3, query.row)));
        let picked = run(&placed, "Split down");
        assert_eq!(
            placed.selection,
            Some((picked.col - 1, picked.row, MIN_COLUMN + 2))
        );
        assert_eq!(placed.rows, picked.row + 1 + PAD_ROWS, "no footer rows");
    }

    #[test]
    fn a_narrow_window_truncates_labels_and_keeps_hints() {
        let mut panel = sheet();
        panel.columns = 1;
        panel.sections = vec![section(
            "Panes",
            &[("Focus the pane on the far right side", "Cmd+Alt+Right")],
        )];
        let placed = layout(&panel, 30, 60);
        assert_eq!(placed.cols, 30);
        let hint = run(&placed, "Cmd+Alt+Right");
        assert_eq!(hint.col + width("Cmd+Alt+Right"), 30 - PAD_COLS);
        let label = placed
            .runs
            .iter()
            .find(|r| r.style == Style::Label)
            .expect("label run");
        assert!(label.text.ends_with('…'), "{:?}", label.text);
        assert!(label.col + width(&label.text) + HINT_GAP <= hint.col);
    }

    #[test]
    fn a_short_window_gets_more_columns_before_anything_is_cut() {
        let mut panel = sheet();
        panel.columns = 1;
        // Title (2) + footer (2) + padding (2) leaves 3 body lines; one
        // column needs 10. Three columns of one section each fit.
        let placed = layout(&panel, 200, 9);
        assert_eq!(placed.rows, 9);
        for text in ["Tabs", "Panes", "Edit", "Paste", "Esc to close"] {
            run(&placed, text);
        }
        assert!(!placed.runs.iter().any(|r| r.text == "…"));
        let (tabs, panes, edit) = (
            run(&placed, "Tabs"),
            run(&placed, "Panes"),
            run(&placed, "Edit"),
        );
        assert!(tabs.col < panes.col && panes.col < edit.col);
        assert_eq!((tabs.row, panes.row), (edit.row, edit.row));
    }

    #[test]
    fn what_cannot_fit_is_cut_with_a_visible_mark() {
        let mut panel = sheet();
        panel.columns = 1;
        // Too narrow for a second full-width column, too short for one.
        let placed = layout(&panel, 50, 9);
        assert_eq!(placed.rows, 9);
        run(&placed, "Tabs");
        run(&placed, "New tab");
        let mark = run(&placed, "…");
        assert_eq!(mark.row, run(&placed, "New tab").row + 1);
        assert!(!placed.runs.iter().any(|r| r.text == "Panes"));
        run(&placed, "Esc to close");
    }

    #[test]
    fn the_palette_never_reflows_into_columns() {
        let mut panel = sheet();
        panel.columns = 1;
        panel.query = Some(String::new());
        let placed = layout(&panel, 200, 11);
        let tabs = run(&placed, "Tabs");
        assert!(placed.runs.iter().all(|r| r.col <= tabs.col + MIN_COLUMN));
    }

    /// Every window size, sane or not: no panic, and nothing — text,
    /// highlight or cursor — outside the box.
    #[test]
    fn nothing_is_ever_placed_outside_the_box() {
        let mut palette = sheet();
        palette.columns = 1;
        palette.query = Some("a long query to overflow small boxes".into());
        palette.selected = Some(2);
        for panel in [sheet(), palette, OverlayPanel::default()] {
            for columns in 0..=3 {
                let panel = OverlayPanel {
                    columns,
                    ..panel.clone()
                };
                for max_cols in 0..70 {
                    for max_rows in 0..30 {
                        let placed = layout(&panel, max_cols, max_rows);
                        let at = format!("{columns} columns in {max_cols}x{max_rows}");
                        assert!(placed.cols <= max_cols.max(1), "{at}");
                        assert!(placed.rows <= max_rows.max(1), "{at}");
                        for run in &placed.runs {
                            assert!(run.row < placed.rows, "{at}: {run:?}");
                            assert!(run.col + width(&run.text) <= placed.cols, "{at}: {run:?}");
                        }
                        if let Some((col, row, cells)) = placed.selection {
                            assert!(row < placed.rows && col + cells <= placed.cols, "{at}");
                        }
                        if let Some((col, row)) = placed.cursor {
                            assert!(row < placed.rows && col < placed.cols, "{at}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_long_query_shows_its_tail() {
        let palette = OverlayPanel {
            title: "Command palette".into(),
            query: Some("abcdefghijklmnopqrstuvwxyz".into()),
            columns: 1,
            ..OverlayPanel::default()
        };
        let placed = layout(&palette, 20, 60);
        let shown = placed
            .runs
            .iter()
            .find(|r| r.style == Style::Label)
            .expect("query run");
        assert!(shown.text.ends_with('z') && !shown.text.starts_with('a'));
        let (cursor_col, _) = placed.cursor.expect("cursor");
        assert!(cursor_col < placed.cols - PAD_COLS + 1);
    }

    #[test]
    fn the_box_widens_for_its_footer_and_for_a_requested_minimum() {
        let mut panel = sheet();
        panel.columns = 1;
        panel.footer = "f".repeat(60);
        let placed = layout(&panel, 200, 60);
        assert_eq!(placed.cols, 60 + PAD_COLS * 2);
        assert_eq!(run(&placed, &panel.footer).text.len(), 60, "not cut");

        panel.footer = String::new();
        panel.min_column_cells = 70;
        assert_eq!(layout(&panel, 200, 60).cols, 70 + PAD_COLS * 2);
        // The window still wins.
        assert_eq!(layout(&panel, 50, 60).cols, 50);
    }

    #[test]
    fn an_empty_panel_is_still_a_box() {
        let placed = layout(&OverlayPanel::default(), 100, 40);
        assert!(placed.cols >= MIN_COLUMN && placed.rows >= 1);
        assert!(placed.runs.is_empty());
    }
}
