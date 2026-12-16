//! Painting a placed overlay panel: its grid on screen, the bars
//! behind its rows, the search field, and every run of text.

use super::OverlayPanel;
use super::layout::{COLUMN_GAP, Layout, PAD_COLS, Run, Style, width};
use crate::atlas::{Icon, UiWeight};
use crate::ui::kit::{Band, Canvas, between, measure};
use flux_types::{Color, Point, Rect, UiColors, num};

/// The panel's grid on screen: where its top left corner is and how
/// big one cell of it is, in pixels.
#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) cell_w: f32,
    pub(super) cell_h: f32,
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
    pub(super) fn bar(&self, col: usize, row: usize, cells: usize) -> Rect {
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
pub(super) struct Painter<'l> {
    placed: &'l Layout,
    grid: Grid,
    /// The right edge of the text: the panel's, less its padding.
    right_edge: f32,
    text_size: f32,
    title_size: f32,
}

impl<'l> Painter<'l> {
    pub(super) fn new(canvas: &Canvas<'_>, placed: &'l Layout, grid: Grid) -> Self {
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
    pub(super) fn marks(
        &self,
        canvas: &mut Canvas<'_>,
        panel: &OverlayPanel,
        hover: Option<usize>,
    ) {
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
    pub(super) fn search_field(&self, canvas: &mut Canvas<'_>) {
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
            // A well to type in: sunk, not lit like a chosen row.
            ui.tab_bg,
            canvas.thin_outline(ui.divider),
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
    pub(super) fn runs(&self, canvas: &mut Canvas<'_>) {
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
            Style::Label
            | Style::Hint
            | Style::Dim
            | Style::Title
            | Style::Heading
            | Style::Prompt => fg,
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
            canvas.icon(Icon::Search, Point::new(left, top), icon, ui.input_dim);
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
