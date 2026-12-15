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
use crate::ui::kit::{self, Canvas, Label, between, measure};
use flux_types::{Rect, num};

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
        let mut canvas = Canvas::new(
            &mut self.atlas,
            &self.gpu.queue,
            self.ui_scale,
            &ui,
            &mut instances,
        );
        let ink = ui.input_text;
        let dim = ui.input_dim;
        let faint = between(clear, ui.popup_selected_bg);

        // The page itself, over whatever the panes drew.
        canvas.fill(area, clear);

        // ---- sections, down the left ----
        let nav_w = canvas
            .pt(measure::PAGE_NAV_WIDTH)
            .round()
            .min(area.width * 0.4);
        let nav = Rect::new(area.x, area.y, nav_w, area.height);
        canvas.fill(nav, ui.tab_bg);
        let line = canvas.pt(measure::HAIRLINE).round().max(1.0);
        canvas.fill(
            Rect::new(nav.x + nav.width - line, nav.y, line, nav.height),
            ui.divider,
        );
        let nav_pad = canvas.pt(measure::PAGE_NAV_PAD).round();
        let nav_row = canvas.pt(measure::PAGE_NAV_ROW).round();
        let label_size = canvas.pt(measure::LABEL_PT);
        for (index, name) in page.sections.iter().enumerate() {
            let row = Rect::new(
                nav.x + nav_pad,
                nav.y
                    + canvas.pt(measure::PAGE_NAV_TOP).round()
                    + num::f32_from_usize(index) * nav_row,
                (nav.width - nav_pad * 2.0).max(0.0),
                nav_row - canvas.pt(measure::PAGE_NAV_GAP).round(),
            );
            if row.y + row.height > area.y + area.height {
                break;
            }
            let chosen = index == page.section;
            let hovered = hover == Some(PageHit::Section(index));
            if chosen {
                canvas.row_mark(row, ui.tab_focused_bg);
            } else if hovered {
                canvas.row_mark(row, between(ui.tab_bg, ui.tab_focused_bg));
            }
            let (color, weight) = if chosen {
                (ui.tab_focused_text, UiWeight::Semibold)
            } else {
                (ui.tab_text, UiWeight::Regular)
            };
            let text = canvas.text(name, label_size, weight, row.width - nav_pad * 2.0);
            canvas.draw(
                &text,
                row.x + nav_pad,
                row.y + ((row.height - ui_line_height(label_size)) * 0.5).round(),
                color,
            );
            self.page_hits.push((row, PageHit::Section(index)));
        }
        if !page.footer.is_empty() {
            let size = canvas.pt(measure::DETAIL_PT);
            let text = canvas.text(
                &page.footer,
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
                dim,
            );
        }

        // ---- the chosen section's rows ----
        let pad = canvas.pt(measure::PAGE_PAD).round();
        let content_x = nav.x + nav.width + pad;
        let content_w = (area.x + area.width - pad - content_x)
            .min(canvas.pt(measure::PAGE_MAX_WIDTH))
            .max(0.0);
        let heading_size = canvas.pt(measure::HEADING_PT);
        let heading_top = area.y + canvas.pt(measure::PAGE_HEADING_TOP).round();
        let heading = canvas.text(&page.heading, heading_size, UiWeight::Semibold, content_w);
        canvas.draw(&heading, content_x, heading_top, ink);

        let row_h = canvas.pt(measure::PAGE_ROW).round();
        let rows_top = heading_top
            + ui_line_height(heading_size)
            + canvas.pt(measure::PAGE_HEADING_GAP).round();
        let row_pad = canvas.pt(measure::PAGE_ROW_PAD).round();
        let detail_size = canvas.pt(measure::DETAIL_PT);
        for (shown, (index, row)) in page
            .rows
            .iter()
            .enumerate()
            .skip(page.first_row)
            .take(fits)
            .enumerate()
        {
            let rect = Rect::new(
                content_x - row_pad,
                rows_top + num::f32_from_usize(shown) * row_h,
                content_w + row_pad * 2.0,
                row_h - canvas.pt(measure::PAGE_ROW_GAP).round(),
            );
            let focused = page.focus == Some(index);
            let hovered = matches!(hover, Some(PageHit::Row(at, _)) if at == index);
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
            self.page_hits
                .push((rect, PageHit::Row(index, RowPart::Body)));

            // The control, against the row's right edge.
            let right = rect.x + rect.width - row_pad;
            let hovered_part = match hover {
                Some(PageHit::Row(at, RowPart::Control)) if at == index => Some(ControlPart::Whole),
                Some(PageHit::Row(at, RowPart::Less)) if at == index => Some(ControlPart::Less),
                Some(PageHit::Row(at, RowPart::More)) if at == index => Some(ControlPart::More),
                _ => None,
            };
            let placed = canvas.control(&row.control, right, rect, hovered_part);
            for (part_rect, part) in placed.parts {
                let part = match part {
                    ControlPart::Whole => RowPart::Control,
                    ControlPart::Less => RowPart::Less,
                    ControlPart::More => RowPart::More,
                };
                self.page_hits.push((part_rect, PageHit::Row(index, part)));
            }
            let control_left = placed.left;

            // Label over detail, in what is left.
            let room = (control_left - canvas.pt(measure::PAGE_CONTROL_GAP) - content_x).max(0.0);
            canvas.label(
                Label {
                    text: &row.label,
                    detail: &row.detail,
                    weight: UiWeight::Regular,
                    color: ink,
                    detail_color: dim,
                },
                content_x,
                rect,
                room,
            );
        }
        // More rows above or below than fit: say so, dimly.
        let hidden_below = page.rows.len().saturating_sub(page.first_row + fits);
        if page.first_row > 0 || hidden_below > 0 {
            let note = match (page.first_row, hidden_below) {
                (0, below) => format!("{below} more below"),
                (above, 0) => format!("{above} more above"),
                (above, below) => format!("{above} more above · {below} more below"),
            };
            let text = canvas.text(&note, detail_size, UiWeight::Regular, content_w);
            canvas.draw(
                &text,
                content_x + content_w - text.width,
                heading_top + ((ui_line_height(heading_size) - ui_line_height(detail_size)) * 0.5),
                dim,
            );
        }

        self.page_instances = instances;
        self.rebuild_combined_buffer();
    }
}
