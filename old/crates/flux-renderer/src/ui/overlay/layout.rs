//! Where every string of an overlay panel goes, in cells: the title,
//! the search line, the sections flowed into columns, the footer.
//! Pure: no pixels and no drawing.

use super::{OverlayPanel, OverlayRow, OverlaySection};
use crate::ui::kit::cut_to_cells;

/// How a run of text is colored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    Title,
    Heading,
    Label,
    Hint,
    Dim,
    Prompt,
}

/// A string placed at a cell position inside the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Run {
    pub(super) col: usize,
    pub(super) row: usize,
    pub(super) text: String,
    pub(super) style: Style,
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
pub(super) struct Layout {
    pub(super) cols: usize,
    pub(super) rows: usize,
    pub(super) runs: Vec<Run>,
    /// Highlight bar behind the selected row: (col, row, width).
    pub(super) selection: Option<(usize, usize, usize)>,
    /// Cursor block after the query text: (col, row).
    pub(super) cursor: Option<(usize, usize)>,
    /// Width of one column of rows, in cells.
    pub(super) column_cells: usize,
    /// The bar of every row shown, selected or not, with the row's
    /// index: (index, col, row, width). What a pointer can land on.
    pub(super) bars: Vec<(usize, usize, usize, usize)>,
}

/// Grid columns between the panel edge and its text.
pub(super) const PAD_COLS: usize = 2;
pub(super) const PAD_ROWS: usize = 1;
/// Cells between two columns of rows.
pub(super) const COLUMN_GAP: usize = 4;
/// Least space between a label and its hint.
const HINT_GAP: usize = 3;
/// A column is never narrower than this, so a short list still reads
/// as a panel and a palette does not jitter as results change.
const MIN_COLUMN: usize = 40;
/// The room kept before the search text, in cells: a search icon is
/// drawn there. (The text itself is only a stand-in for the layout.)
const PROMPT: &str = "❯  ";

pub(super) fn width(text: &str) -> usize {
    flux_types::cells::str_cells(text)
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
pub(super) fn layout(panel: &OverlayPanel, max_cols: usize, max_rows: usize) -> Layout {
    let first = panel.columns.max(1);
    let mut best = layout_with(panel, first, max_cols, max_rows);
    // A list to pick from keeps its one column, so Up and Down go
    // up and down it: the palette scrolls instead, and a menu is cut.
    if panel.picks() {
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
        // A menu is as wide as its rows: it hangs from a point and
        // does not have to read as a panel of its own.
        let least = if panel.menu_at.is_none() {
            MIN_COLUMN
        } else {
            0
        };
        let wanted_w = (label_w + HINT_GAP + hint_w)
            .max(heading_w)
            .max(span_share)
            .max(panel.min_column_cells)
            .max(least);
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

    // A menu has no title line. (An empty title alone is not a menu:
    // a sheet keeps its lines.)
    if panel.menu_at.is_none() {
        let title = cut_to_cells(&panel.title, grid.inner);
        placing
            .runs
            .push(Run::new(PAD_COLS, row, title, Style::Title));
        row += 2;
    }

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

#[cfg(test)]
mod tests;
