//! A page: a full screen of Flux's own, shown in place of the panes.
//! The settings screen is one. A column of sections on the left; on
//! the right the chosen section's rows, each a label, a line of
//! explanation and a control.
//!
//! The app says what is on the page ([`PageView`]); this module
//! decides where everything goes, draws it, and answers what a point
//! is over ([`Renderer::page_hit`]). Sizes are in points.

use crate::atlas::{UiWeight, ui_line_height};
use crate::renderer::Renderer;
use crate::ui::kit::controls::{Control, ControlPart};
use crate::ui::kit::{self, Band, Canvas, Label, between, measure};
use flux_types::{Color, Rect, num};

/// What to show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageView {
    /// Names of the sections, top to bottom.
    pub sections: Vec<String>,
    /// The section whose rows are shown.
    pub section: usize,
    /// Heading over the rows.
    pub heading: String,
    /// The chosen section's rows, all of them: `first_row` says
    /// where the ones on screen start.
    pub rows: Vec<PageRow>,
    /// The row the keyboard is on, if any.
    pub focus: Option<usize>,
    /// Dim line under the section list: where settings are kept.
    pub footer: String,
    /// Rows scrolled off the top.
    pub first_row: usize,
}

/// One row of a page: a setting's name, what it does, and its control.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageRow {
    /// The setting's name.
    pub label: String,
    /// One line saying what the setting does.
    pub detail: String,
    /// What the row offers to change its value.
    pub control: Control,
}

/// The part of a row a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowPart {
    /// The row, but none of its control.
    Body,
    /// The control itself (a toggle, a choice, a field, a button).
    Control,
    /// A stepper's lower button.
    Less,
    /// A stepper's raise button.
    More,
}

/// What of the page a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageHit {
    /// No page there (or no page at all).
    Outside,
    /// The page, but nothing on it that can be pressed.
    Page,
    /// A section's name in the list on the left: its index in
    /// `PageView::sections`.
    Section(usize),
    /// A row, and which part of it: its index in `PageView::rows`.
    Row(usize, RowPart),
}

/// What the pointer is over, for the page to mark it.
pub(crate) type PageHover = Option<PageHit>;

/// Paints a page: what to show, where, what the pointer is over,
/// and the list of what can be pressed, filled in as it is drawn.
struct Painter<'a, 'c> {
    canvas: &'a mut Canvas<'c>,
    hits: &'a mut Vec<(Rect, PageHit)>,
    page: &'a PageView,
    area: Rect,
    hover: PageHover,
}

/// The column the chosen section's rows are in: its left edge and
/// width, and the heading over it, in pixels.
struct Column {
    x: f32,
    width: f32,
    heading_top: f32,
    heading_size: f32,
    /// The top of the first row, and the height of each.
    rows_top: f32,
    row_h: f32,
}

impl Painter<'_, '_> {
    /// The list of sections down the left, with the line of small
    /// print at its foot. Says where the list is.
    fn nav(&mut self) -> Rect {
        let ui = self.canvas.ui;
        let area = self.area;
        let nav_w = self
            .canvas
            .pt(measure::PAGE_NAV_WIDTH)
            .round()
            .min(area.width * 0.4);
        let nav = Rect::new(area.x, area.y, nav_w, area.height);
        self.canvas.fill(nav, ui.tab_bg);
        let line = self.canvas.hairline();
        self.canvas.fill(
            Rect::new(nav.x + nav.width - line, nav.y, line, nav.height),
            ui.divider,
        );
        for index in 0..self.page.sections.len() {
            if !self.section(nav, index) {
                break;
            }
        }
        self.footer(nav);
        nav
    }

    /// One section's name in the list. False, and nothing drawn,
    /// where it would run off the foot of the page.
    fn section(&mut self, nav: Rect, index: usize) -> bool {
        let Some(name) = self.page.sections.get(index) else {
            return false;
        };
        let canvas = &mut *self.canvas;
        let ui = canvas.ui;
        let nav_pad = canvas.pt(measure::PAGE_NAV_PAD).round();
        let nav_row = canvas.pt(measure::PAGE_NAV_ROW).round();
        let label_size = canvas.pt(measure::LABEL_PT);
        let row = Rect::new(
            nav.x + nav_pad,
            nav.y + canvas.pt(measure::PAGE_NAV_TOP).round() + num::f32_from_usize(index) * nav_row,
            (nav.width - nav_pad * 2.0).max(0.0),
            nav_row - canvas.pt(measure::PAGE_NAV_GAP).round(),
        );
        if row.y + row.height > self.area.y + self.area.height {
            return false;
        }
        let chosen = index == self.page.section;
        let hovered = self.hover == Some(PageHit::Section(index));
        canvas.tab_mark(row, chosen, hovered);
        let (color, weight) = if chosen {
            (ui.tab_focused_text, UiWeight::Semibold)
        } else {
            (ui.tab_text, UiWeight::Regular)
        };
        let text = canvas.text(name, label_size, weight, row.width - nav_pad * 2.0);
        canvas.draw(
            &text,
            row.x + nav_pad,
            Band::of(row).text_top(label_size),
            color,
        );
        self.hits.push((row, PageHit::Section(index)));
        true
    }

    /// The dim line at the foot of the section list.
    fn footer(&mut self, nav: Rect) {
        if self.page.footer.is_empty() {
            return;
        }
        let canvas = &mut *self.canvas;
        let nav_pad = canvas.pt(measure::PAGE_NAV_PAD).round();
        let size = canvas.pt(measure::DETAIL_PT);
        let text = canvas.text(
            &self.page.footer,
            size,
            UiWeight::Regular,
            nav.width - nav_pad * 4.0,
        );
        canvas.draw(
            &text,
            nav.x + nav_pad * 2.0,
            nav.y + nav.height
                - ui_line_height(size)
                - canvas.pt(measure::PAGE_FOOTER_BOTTOM).round(),
            canvas.ui.input_dim,
        );
    }

    /// The heading over the rows, right of the section list `nav`.
    /// Says where the column of rows under it is.
    fn heading(&mut self, nav: Rect) -> Column {
        let canvas = &mut *self.canvas;
        let area = self.area;
        let pad = canvas.pt(measure::PAGE_PAD).round();
        let x = nav.x + nav.width + pad;
        let width = (area.x + area.width - pad - x)
            .min(canvas.pt(measure::PAGE_MAX_WIDTH))
            .max(0.0);
        let heading_size = canvas.pt(measure::HEADING_PT);
        let heading_top = area.y + canvas.pt(measure::PAGE_HEADING_TOP).round();
        let heading = canvas.text(&self.page.heading, heading_size, UiWeight::Semibold, width);
        canvas.draw(&heading, x, heading_top, canvas.ui.input_text);
        Column {
            x,
            width,
            heading_top,
            heading_size,
            rows_top: heading_top
                + ui_line_height(heading_size)
                + canvas.pt(measure::PAGE_HEADING_GAP).round(),
            row_h: canvas.pt(measure::PAGE_ROW).round(),
        }
    }

    /// Row `index` of the page, the `shown`th on screen: its mark,
    /// its control against its right edge, and its label over its
    /// detail in what is left. `faint` is the mark's color.
    fn row(&mut self, column: &Column, shown: usize, index: usize, faint: Color) {
        let Some(row) = self.page.rows.get(index) else {
            return;
        };
        let canvas = &mut *self.canvas;
        let ui = canvas.ui;
        let row_pad = canvas.pt(measure::PAGE_ROW_PAD).round();
        let rect = Rect::new(
            column.x - row_pad,
            column.rows_top + num::f32_from_usize(shown) * column.row_h,
            column.width + row_pad * 2.0,
            column.row_h - canvas.pt(measure::PAGE_ROW_GAP).round(),
        );
        let focused = self.page.focus == Some(index);
        let hovered = matches!(self.hover, Some(PageHit::Row(at, _)) if at == index);
        if focused {
            canvas.outlined(
                rect,
                canvas.pt(measure::RADIUS),
                canvas.pt(measure::FOCUS_RING),
                faint,
                ui.accent,
            );
        } else if hovered {
            canvas.row_mark(rect, faint);
        }
        self.hits.push((rect, PageHit::Row(index, RowPart::Body)));

        // The control, against the row's right edge.
        let right = rect.x + rect.width - row_pad;
        let placed = canvas.control(&row.control, right, rect, hovered_part(self.hover, index));
        for (part_rect, part) in placed.parts {
            let part = match part {
                ControlPart::Whole => RowPart::Control,
                ControlPart::Less => RowPart::Less,
                ControlPart::More => RowPart::More,
            };
            self.hits.push((part_rect, PageHit::Row(index, part)));
        }

        // Label over detail, in what is left.
        let room = (placed.left - canvas.pt(measure::PAGE_CONTROL_GAP) - column.x).max(0.0);
        canvas.label(
            Label {
                text: &row.label,
                detail: &row.detail,
                weight: UiWeight::Regular,
                color: ui.input_text,
                detail_color: ui.input_dim,
            },
            column.x,
            rect,
            room,
        );
    }

    /// Where more rows are above or below than the `fits` on show:
    /// say so, dimly, level with the heading.
    fn more_rows_note(&mut self, column: &Column, fits: usize) {
        let page = self.page;
        let hidden_below = page.rows.len().saturating_sub(page.first_row + fits);
        let note = match (page.first_row, hidden_below) {
            (0, 0) => return,
            (0, below) => format!("{below} more below"),
            (above, 0) => format!("{above} more above"),
            (above, below) => format!("{above} more above · {below} more below"),
        };
        let canvas = &mut *self.canvas;
        let detail_size = canvas.pt(measure::DETAIL_PT);
        let text = canvas.text(&note, detail_size, UiWeight::Regular, column.width);
        canvas.draw(
            &text,
            column.x + column.width - text.width,
            column.heading_top
                + ((ui_line_height(column.heading_size) - ui_line_height(detail_size)) * 0.5),
            canvas.ui.input_dim,
        );
    }
}

/// The part of row `index`'s control the pointer is over, if any.
const fn hovered_part(hover: PageHover, index: usize) -> Option<ControlPart> {
    match hover {
        Some(PageHit::Row(at, RowPart::Control)) if at == index => Some(ControlPart::Whole),
        Some(PageHit::Row(at, RowPart::Less)) if at == index => Some(ControlPart::Less),
        Some(PageHit::Row(at, RowPart::More)) if at == index => Some(ControlPart::More),
        _ => None,
    }
}

impl Renderer {
    /// How many rows a page shows at once in `area`: what the app
    /// scrolls by.
    pub fn page_rows_that_fit(&self, area: Rect) -> usize {
        let top = self.pt(measure::PAGE_HEADING_TOP)
            + ui_line_height(self.pt(measure::HEADING_PT))
            + self.pt(measure::PAGE_HEADING_GAP);
        num::usize_from_f32(((area.height - top) / self.pt(measure::PAGE_ROW).round()).floor())
            .max(1)
    }

    /// What of the page the point (`x`, `y`), in pixels, is over.
    pub fn page_hit(&self, x: f32, y: f32) -> PageHit {
        if !self
            .page_area
            .as_ref()
            .is_some_and(|area| kit::contains(area, x, y))
        {
            return PageHit::Outside;
        }
        self.page_hits
            .iter()
            .rev()
            .find(|(rect, _)| kit::contains(rect, x, y))
            .map_or(PageHit::Page, |(_, hit)| *hit)
    }

    /// The middle of what answers `hit`, in pixels: where a test
    /// clicks.
    #[doc(hidden)]
    pub fn page_center_of(&self, hit: PageHit) -> Option<(f32, f32)> {
        self.page_hits
            .iter()
            .find(|(_, at)| *at == hit)
            .map(|(rect, _)| (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5))
    }

    /// Show `page` over the panes in `area` (the window less titlebar
    /// and sidebar), or take it down with `None`. `hover` is what the
    /// pointer is over, to be marked.
    pub fn set_page(&mut self, page: Option<&PageView>, area: Rect, hover: PageHover) {
        let mut instances = std::mem::take(&mut self.page_instances);
        instances.clear();
        self.page_hits.clear();
        self.page_area = None;
        let Some(page) = page else {
            self.page_instances = instances;
            self.rebuild_combined_buffer();
            return;
        };
        self.page_area = Some(area);
        let ui = self.ui.clone();
        let clear = self.clear_color;
        let fits = self.page_rows_that_fit(area);
        let mut hits = std::mem::take(&mut self.page_hits);
        let mut canvas = self.canvas(&ui, &mut instances);
        // The page itself, over whatever the panes drew.
        canvas.fill(area, clear);
        let mut painter = Painter {
            canvas: &mut canvas,
            hits: &mut hits,
            page,
            area,
            hover,
        };
        let nav = painter.nav();
        let column = painter.heading(nav);
        let faint = between(clear, ui.popup_selected_bg);
        let on_show = (0..page.rows.len()).skip(page.first_row).take(fits);
        for (shown, index) in on_show.enumerate() {
            painter.row(&column, shown, index, faint);
        }
        painter.more_rows_note(&column, fits);

        self.page_hits = hits;
        self.page_instances = instances;
        self.rebuild_combined_buffer();
    }
}
