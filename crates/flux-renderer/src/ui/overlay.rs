//! The overlay panel — one modal box drawn over a dimmed window.
//!
//! Two features share it: the shortcut cheat sheet (several columns of
//! headed rows, nothing selected) and the command palette (a search
//! line, one column, a highlighted row). The app decides the content;
//! this module decides where every string goes ([`layout`], pure and
//! tested) and paints it.

use crate::atlas::{Icon, UiWeight};
use crate::renderer::Renderer;
use crate::ui::kit::{self, Band, Canvas, between, cut_to_cells, measure};
use flux_types::{Color, Rect, UiColors, num};

/// What to show. Rows are counted across sections for `selected`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayPanel {
    /// The panel's title line.
    pub title: String,
    /// The text typed so far. `Some` draws a search line with a cursor
    /// and pins the panel near the top so results growing or
    /// shrinking do not move it.
    pub query: Option<String>,
    /// The rows, in groups, in the order they flow into the columns.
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

/// A group of rows, under a heading if it has one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlaySection {
    /// The line over the rows. `None` draws none and takes no line.
    pub heading: Option<String>,
    /// The rows, top to bottom.
    pub rows: Vec<OverlayRow>,
}

/// One line: what it is on the left, its shortcut on the right.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayRow {
    /// What the row is, on the left.
    pub label: String,
    /// The text on the right, most often the row's shortcut. Empty for none.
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

impl Run {
    const fn new(col: usize, row: usize, text: String, style: Style) -> Self {
        Self {
            col,
            row,
            text,
            style,
        }
    }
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

    // The columns already full, and the one being filled.
    let mut out: Vec<Vec<Line<'_>>> = Vec::new();
    let mut column: Vec<Line<'_>> = Vec::new();
    let mut index = 0;
    for section in sections {
        let height = section_height(section);
        let current = column.len();
        let needed = if current == 0 { height } else { height + 1 };
        // A section goes where its middle falls: it may run past the
        // target rather than leave the column half empty.
        if current > 0 && current + needed.div_ceil(2) > target && out.len() + 1 < columns {
            out.push(std::mem::take(&mut column));
        }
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
    out.push(column);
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

/// How wide the columns are, and the box that holds them, in cells.
struct Columns {
    /// The width of one column of rows.
    width: usize,
    /// Columns are narrower than their content wants.
    squeezed: bool,
    /// The whole box, and the box less its padding left and right.
    cols: usize,
    inner: usize,
}

impl Columns {
    /// Share `max_cols` cells out among `columns` columns of `panel`.
    fn fit(panel: &OverlayPanel, columns: usize, max_cols: usize) -> Self {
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
        let cols = (chrome + column_w * columns).min(max_cols.max(1));
        Self {
            width: column_w,
            squeezed: column_w < wanted_w,
            cols,
            inner: cols.saturating_sub(PAD_COLS * 2),
        }
    }
}

/// The rows the body has: where they start, how many there are, and
/// how wide a column of them is, in cells.
struct Body {
    top: usize,
    rows: usize,
    column_w: usize,
}

/// What has been placed so far, before it is cut to the box.
#[derive(Default)]
struct Placing {
    runs: Vec<Run>,
    selection: Option<(usize, usize, usize)>,
    cursor: Option<(usize, usize)>,
    bars: Vec<(usize, usize, usize, usize)>,
}

impl Placing {
    /// The search line on `row`: room for the icon, then the end of
    /// `query` (that is where typing happens), then the cursor.
    fn search_line(&mut self, query: &str, row: usize, inner_w: usize) {
        let prompt_w = width(PROMPT);
        let room = inner_w.saturating_sub(prompt_w + 1);
        let shown: String = if width(query) > room {
            let skip = width(query) - room;
            query.chars().skip(skip).collect()
        } else {
            query.to_string()
        };
        self.runs
            .push(Run::new(PAD_COLS, row, PROMPT.to_string(), Style::Prompt));
        self.cursor = Some((PAD_COLS + prompt_w + width(&shown), row));
        self.runs
            .push(Run::new(PAD_COLS + prompt_w, row, shown, Style::Label));
    }

    /// One column of the body, its left edge at cell `col`. A column
    /// that loses lines gives its last row to a `…`.
    fn column(&mut self, lines: &[Line<'_>], col: usize, body: &Body, selected: Option<usize>) {
        let lost_lines = lines.len() > body.rows;
        let shown = if lost_lines {
            body.rows.saturating_sub(1)
        } else {
            body.rows
        };
        if lost_lines && body.rows > 0 {
            let last = body.top + body.rows - 1;
            self.runs.push(Run::new(col, last, "…".into(), Style::Dim));
        }
        for (line_index, line) in lines.iter().take(shown).enumerate() {
            let row = body.top + line_index;
            match line {
                Line::Blank => {}
                Line::Heading(text) => {
                    let text = cut_to_cells(text, body.column_w);
                    self.runs.push(Run::new(col, row, text, Style::Heading));
                }
                Line::Row(index, item) => {
                    if selected == Some(*index) {
                        self.selection = Some((col - 1, row, body.column_w + 2));
                    }
                    self.row(*index, item, (col, row), body.column_w);
                }
            }
        }
    }

    /// One row at cell `at` (col, row): its bar, its label, and its
    /// hint ending on the column's right edge.
    fn row(&mut self, index: usize, item: &OverlayRow, at: (usize, usize), column_w: usize) {
        let (col, row) = at;
        let hint = cut_to_cells(&item.hint, column_w);
        let hint_cells = width(&hint);
        let label_room = if hint_cells == 0 {
            column_w
        } else {
            column_w.saturating_sub(hint_cells + HINT_GAP)
        };
        // One cell of bleed on each side of the text.
        self.bars.push((index, col - 1, row, column_w + 2));
        let label = cut_to_cells(&item.label, label_room);
        self.runs.push(Run::new(col, row, label, Style::Label));
        let hint_col = col + column_w - hint_cells;
        self.runs.push(Run::new(hint_col, row, hint, Style::Hint));
    }

    /// Cut everything to a box `cols` by `rows` cells: whatever the
    /// window's size, nothing is placed outside the box.
    fn cut_to(mut self, cols: usize, rows: usize, column_cells: usize) -> Layout {
        for run in &mut self.runs {
            run.text = cut_to_cells(&run.text, cols.saturating_sub(run.col));
        }
        self.runs
            .retain(|run| !run.text.is_empty() && run.row < rows);
        let selection = self
            .selection
            .filter(|(col, row, _)| *row < rows && *col < cols)
            .map(|(col, row, cells)| (col, row, cells.min(cols - col)));
        let cursor = self.cursor.filter(|(col, row)| *row < rows && *col < cols);
        let bars = self
            .bars
            .into_iter()
            .filter(|(_, col, row, _)| *row < rows && *col < cols)
            .map(|(index, col, row, cells)| (index, col, row, cells.min(cols - col)))
            .collect();
        Layout {
            cols,
            rows,
            runs: self.runs,
            selection,
            cursor,
            column_cells,
            bars,
        }
    }
}

fn layout_with(panel: &OverlayPanel, columns: usize, max_cols: usize, max_rows: usize) -> Attempt {
    let grid = Columns::fit(panel, columns, max_cols);
    let mut placing = Placing::default();
    let mut row = PAD_ROWS;

    let title = cut_to_cells(&panel.title, grid.inner);
    placing
        .runs
        .push(Run::new(PAD_COLS, row, title, Style::Title));
    row += 2;

    if let Some(query) = &panel.query {
        placing.search_line(query, row, grid.inner);
        row += 2;
    }

    let footer_rows = if panel.footer.is_empty() { 0 } else { 2 };
    let body_room = max_rows.saturating_sub(row + footer_rows + PAD_ROWS);
    let flowed = flow(&panel.sections, columns);
    let longest = flowed.iter().map(Vec::len).max().unwrap_or(0);
    let body = Body {
        top: row,
        rows: longest.min(body_room),
        column_w: grid.width,
    };
    let cut = flowed.iter().any(|lines| lines.len() > body.rows);
    for (column_index, lines) in flowed.iter().enumerate() {
        let col = PAD_COLS + column_index * (grid.width + COLUMN_GAP);
        placing.column(lines, col, &body, panel.selected);
    }
    row = body.top + body.rows;

    if !panel.footer.is_empty() {
        row += 1;
        let footer = cut_to_cells(&panel.footer, grid.inner);
        placing
            .runs
            .push(Run::new(PAD_COLS, row, footer, Style::Dim));
        row += 1;
    }

    let rows = (row + PAD_ROWS).min(max_rows.max(1));
    Attempt {
        layout: placing.cut_to(grid.cols, rows, grid.width),
        cut,
        squeezed: grid.squeezed,
    }
}

/// The panel's grid on screen: where its top left corner is and how
/// big one cell of it is, in pixels.
#[derive(Clone, Copy)]
struct Grid {
    x: f32,
    y: f32,
    cell_w: f32,
    cell_h: f32,
}

impl Grid {
    /// The left edge of cell column `col`.
    fn left(&self, col: usize) -> f32 {
        self.x + num::f32_from_usize(col) * self.cell_w
    }

    /// Row `row`, top and height.
    fn band(&self, row: usize) -> Band {
        Band::new(self.y + num::f32_from_usize(row) * self.cell_h, self.cell_h)
    }

    /// The box of `cells` cells from column `col` on row `row`.
    fn bar(&self, col: usize, row: usize, cells: usize) -> Rect {
        Rect::new(
            self.left(col),
            self.band(row).top,
            num::f32_from_usize(cells) * self.cell_w,
            self.cell_h,
        )
    }
}

/// Paints a placed panel: its layout, its grid on screen, and the
/// sizes its text is set at.
struct Painter<'l> {
    placed: &'l Layout,
    grid: Grid,
    /// The right edge of the text: the panel's, less its padding.
    right_edge: f32,
    text_size: f32,
    title_size: f32,
}

impl<'l> Painter<'l> {
    fn new(canvas: &Canvas<'_>, placed: &'l Layout, grid: Grid) -> Self {
        Self {
            placed,
            grid,
            right_edge: grid.left(placed.cols.saturating_sub(PAD_COLS)),
            text_size: canvas.pt(measure::LABEL_PT),
            title_size: canvas.pt(measure::PANEL_TITLE_PT),
        }
    }

    /// How a style of run is set: its color, its size in pixels, and
    /// its weight.
    const fn ink(&self, ui: &UiColors, style: Style) -> (Color, f32, UiWeight) {
        let (text_size, title_size) = (self.text_size, self.title_size);
        match style {
            Style::Title => (ui.input_text, title_size, UiWeight::Semibold),
            Style::Heading => (ui.accent, text_size, UiWeight::Semibold),
            Style::Label => (ui.input_text, text_size, UiWeight::Regular),
            #[expect(
                clippy::match_same_arms,
                reason = "a hint and dim text are separate styles that look alike today; the table has one row for each"
            )]
            Style::Hint => (ui.input_dim, text_size, UiWeight::Regular),
            Style::Dim => (ui.input_dim, text_size, UiWeight::Regular),
            Style::Prompt => (ui.accent, text_size, UiWeight::Regular),
        }
    }

    /// The bars behind rows: a faint one under the pointer (`hover`,
    /// in a panel whose rows can be picked), then the selected row's.
    fn marks(&self, canvas: &mut Canvas<'_>, panel: &OverlayPanel, hover: Option<usize>) {
        let ui = canvas.ui;
        if panel.query.is_some()
            && let Some(hover) = hover
            && panel.selected != Some(hover)
            && let Some(&(_, col, row, cells)) =
                self.placed.bars.iter().find(|(index, ..)| *index == hover)
        {
            let faint = between(ui.popup_bg, ui.popup_selected_bg);
            canvas.row_mark(self.grid.bar(col, row, cells), faint);
        }
        if let Some((col, row, cells)) = self.placed.selection {
            canvas.row_mark(self.grid.bar(col, row, cells), ui.popup_selected_bg);
        }
    }

    /// The search line's own field, and the text cursor just after
    /// what has been typed.
    fn search_field(&self, canvas: &mut Canvas<'_>) {
        let Some((cursor_col, row)) = self.placed.cursor else {
            return;
        };
        let ui = canvas.ui;
        let band = self.grid.band(row);
        let typed = self
            .placed
            .runs
            .iter()
            .find(|run| run.row == row && run.style == Style::Label);
        let field_left = self.grid.left(PAD_COLS - 1);
        let bleed = canvas.pt(measure::SEARCH_FIELD_BLEED);
        canvas.outlined(
            Rect::new(
                field_left,
                band.top - bleed,
                self.right_edge + self.grid.cell_w - field_left,
                band.height + bleed * 2.0,
            ),
            canvas.pt(measure::RADIUS),
            canvas.pt(measure::HAIRLINE),
            // A well to type in: sunk, not lit like a chosen row.
            ui.tab_bg,
            ui.divider,
        );
        let (left, typed_w) = match typed {
            Some(run) => {
                let left = self.grid.left(run.col);
                let room = self.right_edge - left;
                let line = canvas.text_tail(&run.text, self.text_size, UiWeight::Regular, room);
                (left, line.width)
            }
            None => (self.grid.left(cursor_col), 0.0),
        };
        canvas.caret(left + typed_w, band);
    }

    /// Every run of text. Text is placed by its real width, known
    /// only here: a hint ends on its column's right edge and is kept
    /// whole while there is room; the label before it gets what is
    /// left.
    fn runs(&self, canvas: &mut Canvas<'_>) {
        let mut runs = self.placed.runs.iter().peekable();
        while let Some(run) = runs.next() {
            let hint = if run.style == Style::Label {
                runs.next_if(|next| next.style == Style::Hint && next.row == run.row)
            } else {
                None
            };
            self.run(canvas, run, hint);
        }
    }

    /// One run, and the hint that ends its row if it has one.
    fn run(&self, canvas: &mut Canvas<'_>, run: &Run, hint: Option<&Run>) {
        let ui = canvas.ui;
        let (fg, size, weight) = self.ink(ui, run.style);
        let left = self.grid.left(run.col);
        let on_cursor_row = self.placed.cursor.is_some_and(|(_, row)| row == run.row);
        // What stands on the selected row's bar is in the color
        // made to be read there.
        let on_bar = self.on_bar(run.row);
        let fg = match run.style {
            Style::Label | Style::Hint | Style::Dim if on_bar => ui.popup_selected_text,
            _ => fg,
        };
        let mut room = self.right_edge - left;
        // A heading or a row keeps to its own column, so one that
        // is wider than its cells cannot run into the next.
        if matches!(run.style, Style::Heading | Style::Label) && !on_cursor_row {
            room = room.min(self.column_right(run.col) - left);
        }
        if let Some(hint) = hint {
            let hint_left = self.hint_and_left_edge(canvas, hint, left);
            room = hint_left - canvas.pt(measure::HINT_GAP) - left;
        }
        if run.style == Style::Prompt {
            let icon = canvas.px(measure::SEARCH_ICON);
            let top = self.grid.band(run.row).center(icon);
            canvas.icon(Icon::Search, left, top, icon, ui.input_dim);
            return;
        }
        // What is typed keeps its end in view: that is where the
        // typing happens.
        let line = if on_cursor_row && run.style == Style::Label {
            canvas.text_tail(&run.text, size, weight, room.max(0.0))
        } else {
            canvas.text(&run.text, size, weight, room.max(0.0))
        };
        // A hint with no label before it still ends on its edge.
        let start = if run.style == Style::Hint {
            left + num::f32_from_usize(width(&run.text)) * self.grid.cell_w - line.width
        } else {
            left
        };
        canvas.draw(&line, start, self.grid.band(run.row).text_top(size), fg);
    }

    /// Whether `row` is the selected row, with its bar behind it.
    fn on_bar(&self, row: usize) -> bool {
        self.placed.selection.is_some_and(|(_, at, _)| at == row)
    }

    /// The right edge of the column of rows that cell `col` is in.
    fn column_right(&self, col: usize) -> f32 {
        let stride = self.placed.column_cells + COLUMN_GAP;
        let column = col.saturating_sub(PAD_COLS) / stride.max(1);
        self.grid
            .left(PAD_COLS + column * stride + self.placed.column_cells)
    }

    /// Draw a row's hint, ending where its cells end and kept whole
    /// back to `left` (its label's left edge). Says where it starts.
    fn hint_and_left_edge(&self, canvas: &mut Canvas<'_>, hint: &Run, left: f32) -> f32 {
        let hint_right = self.grid.left(hint.col + width(&hint.text));
        let line = canvas.text(
            &hint.text,
            self.text_size,
            UiWeight::Regular,
            hint_right - left,
        );
        let hint_left = hint_right - line.width;
        let fg = if self.on_bar(hint.row) {
            canvas.ui.popup_selected_text
        } else {
            canvas.ui.input_dim
        };
        let top = self.grid.band(hint.row).text_top(self.text_size);
        canvas.draw(&line, hint_left, top, fg);
        hint_left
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
        let unit = (self.pt(measure::LABEL_PT) * measure::PANEL_UNIT_PER_TEXT)
            .round()
            .max(1.0);
        (unit, self.px(measure::PANEL_ROW).max(1.0))
    }

    /// The largest panel, in cells, that leaves a margin inside the window.
    fn overlay_max_cells(&self) -> (usize, usize) {
        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let window_h = num::f32_from_u32(self.gpu.surface_config.height) - self.content_top;
        let (unit, row_h) = self.overlay_grid();
        let cols = num::usize_from_f32(window_w / unit);
        let rows = num::usize_from_f32(window_h / row_h);
        (cols.saturating_sub(4).max(1), rows.saturating_sub(2).max(1))
    }

    /// What of the overlay the point (`x`, `y`), in pixels, is over.
    pub fn overlay_hit(&self, x: f32, y: f32) -> OverlayHit {
        let inside = |r: &Rect| kit::contains(r, x, y);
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
    pub const fn overlay_hover(&self) -> Option<usize> {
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

        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let (max_cols, max_rows) = self.overlay_max_cells();
        let placed = layout(panel, max_cols, max_rows);
        let rect = self.overlay_place(&placed, panel.query.is_some());
        let (cell_w, cell_h) = self.overlay_grid();
        let grid = Grid {
            x: rect.x,
            y: rect.y,
            cell_w,
            cell_h,
        };

        let ui = self.ui.clone();
        let hover = self.overlay_hover;
        let mut canvas = self.canvas(&ui, &mut instances);
        // Dim everything behind (unless the panel asks not to).
        if !panel.clear_backdrop {
            canvas.fill(
                Rect::new(0.0, 0.0, window_w, window_h),
                Color::new(0.0, 0.0, 0.0, measure::SCRIM_ALPHA),
            );
        }
        canvas.panel(rect);
        let painter = Painter::new(&canvas, &placed, grid);
        painter.marks(&mut canvas, panel, hover);
        painter.search_field(&mut canvas);
        painter.runs(&mut canvas);

        self.overlay_rect = Some(rect);
        self.overlay_rows = placed
            .bars
            .iter()
            .map(|&(index, col, row, cells)| (grid.bar(col, row, cells), index))
            .collect();
        self.overlay_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Where a panel laid out as `placed` goes in the window: in the
    /// middle, or `pinned` near the top so that results growing or
    /// shrinking do not move it. On whole pixels: a box whose edge
    /// falls between two loses half of its border there.
    fn overlay_place(&self, placed: &Layout, pinned: bool) -> Rect {
        let (cell_w, cell_h) = self.overlay_grid();
        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let panel_w = num::f32_from_usize(placed.cols) * cell_w;
        let panel_h = num::f32_from_usize(placed.rows) * cell_h;
        let x = ((window_w - panel_w) * 0.5).max(0.0).floor();
        let free_h = (window_h - self.content_top - panel_h).max(0.0);
        let y = if pinned {
            self.content_top + cell_h.min(free_h)
        } else {
            self.content_top + (free_h * 0.5).floor()
        };
        Rect::new(x, y.round(), panel_w.round(), panel_h.round())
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
    #[expect(
        clippy::similar_names,
        reason = "`panes` is the run of the \"Panes\" heading and `panel` the sheet laid out; each name is the plain one"
    )]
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
