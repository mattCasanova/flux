//! A page: a full screen of Flux's own, shown in place of the panes.
//! The settings screen is one. A column of sections on the left; on
//! the right the chosen section's rows, each a label, a line of
//! explanation and a control.
//!
//! The app says what is on the page ([`PageView`]); this module
//! decides where everything goes, draws it, and answers what a point
//! is over ([`Renderer::page_hit`]). Sizes are in points.

use crate::atlas::{Icon, UiWeight, ui_line_height};
use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::kit;
use flux_types::{Color, Rect};

/// What to show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageView {
    /// Names of the sections, top to bottom.
    pub sections: Vec<String>,
    /// The section whose rows are shown.
    pub section: usize,
    /// Heading over the rows.
    pub heading: String,
    pub rows: Vec<PageRow>,
    /// The row the keyboard is on, if any.
    pub focus: Option<usize>,
    /// Dim line under the section list: where settings are kept.
    pub footer: String,
    /// Rows scrolled off the top.
    pub first_row: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageRow {
    pub label: String,
    /// One line saying what the setting does.
    pub detail: String,
    pub control: Control,
}

/// What a row offers to change its value.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Control {
    /// Nothing to change: a row that only says something.
    #[default]
    None,
    /// On or off.
    Toggle(bool),
    /// A number with a button either side to lower and raise it.
    Stepper(String),
    /// One of a list; a press moves to the next.
    Choice(String),
    /// Free text. `editing` shows a text cursor after it.
    Text { value: String, editing: bool },
    /// Something to do, not a value.
    Button(String),
    /// A color: a swatch and its hex code, which can be typed over.
    Swatch {
        color: Color,
        hex: String,
        editing: bool,
    },
}

/// The part of a row a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowPart {
    /// The row, but none of its control.
    Body,
    /// The control itself (a toggle, a choice, a field, a button).
    Control,
    /// A stepper's lower and raise buttons.
    Less,
    More,
}

/// What of the page a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageHit {
    /// No page there (or no page at all).
    Outside,
    /// The page, but nothing on it that can be pressed.
    Page,
    Section(usize),
    Row(usize, RowPart),
}

/// What the pointer is over, for the page to mark it.
pub type PageHover = Option<PageHit>;

// Measures, in points.
const NAV_WIDTH: f32 = 208.0;
const NAV_PAD: f32 = 10.0;
const NAV_ROW: f32 = 30.0;
const NAV_TOP: f32 = 18.0;
const CONTENT_PAD: f32 = 36.0;
const CONTENT_MAX: f32 = 680.0;
const HEADING_PT: f32 = 20.0;
const HEADING_TOP: f32 = 26.0;
const HEADING_GAP: f32 = 18.0;
const ROW_H: f32 = 56.0;
const ROW_PAD: f32 = 12.0;
const LABEL_PT: f32 = 13.0;
const DETAIL_PT: f32 = 11.5;
const RADIUS: f32 = 7.0;
const CONTROL_H: f32 = 26.0;
const TOGGLE_W: f32 = 40.0;
const TOGGLE_H: f32 = 22.0;
const STEP_BUTTON: f32 = 26.0;
const STEP_VALUE: f32 = 52.0;
const FIELD_W: f32 = 200.0;
const SWATCH: f32 = 22.0;
const HEX_W: f32 = 96.0;

/// Halfway between two colors: a fainter mark than either.
fn between(a: Color, b: Color) -> Color {
    Color::new((a.r + b.r) * 0.5, (a.g + b.g) * 0.5, (a.b + b.b) * 0.5, 1.0)
}

fn contains(rect: &Rect, x: f32, y: f32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

impl Renderer {
    /// How many rows a page shows at once in `area`: what the app
    /// scrolls by.
    pub fn page_rows_that_fit(&self, area: Rect) -> usize {
        let top = self.pt(HEADING_TOP) + ui_line_height(self.pt(HEADING_PT)) + self.pt(HEADING_GAP);
        (((area.height - top) / self.pt(ROW_H).round()).floor() as usize).max(1)
    }

    /// What of the page the point (`x`, `y`), in pixels, is over.
    pub fn page_hit(&self, x: f32, y: f32) -> PageHit {
        if !self
            .page_area
            .as_ref()
            .is_some_and(|area| contains(area, x, y))
        {
            return PageHit::Outside;
        }
        self.page_hits
            .iter()
            .rev()
            .find(|(rect, _)| contains(rect, x, y))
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
        let ink = ui.input_text;
        let dim = ui.input_dim;
        let faint = between(self.clear_color, ui.popup_selected_bg);

        // The page itself, over whatever the panes drew.
        instances.push(kit::fill(area, self.clear_color));

        // ---- sections, down the left ----
        let nav_w = self.pt(NAV_WIDTH).round().min(area.width * 0.4);
        let nav = Rect::new(area.x, area.y, nav_w, area.height);
        instances.push(kit::fill(nav, ui.tab_bg));
        let line = self.pt(1.0).round().max(1.0);
        instances.push(kit::fill(
            Rect::new(nav.x + nav.width - line, nav.y, line, nav.height),
            ui.divider,
        ));
        let nav_pad = self.pt(NAV_PAD).round();
        let nav_row = self.pt(NAV_ROW).round();
        let label_size = self.pt(LABEL_PT);
        for (index, name) in page.sections.iter().enumerate() {
            let row = Rect::new(
                nav.x + nav_pad,
                nav.y + self.pt(NAV_TOP).round() + index as f32 * nav_row,
                (nav.width - nav_pad * 2.0).max(0.0),
                nav_row - self.pt(2.0).round(),
            );
            if row.y + row.height > area.y + area.height {
                break;
            }
            let chosen = index == page.section;
            let hovered = hover == Some(PageHit::Section(index));
            if chosen {
                instances.push(kit::rounded(row, self.pt(RADIUS), ui.tab_focused_bg));
            } else if hovered {
                instances.push(kit::rounded(
                    row,
                    self.pt(RADIUS),
                    between(ui.tab_bg, ui.tab_focused_bg),
                ));
            }
            let (color, weight) = if chosen {
                (ui.tab_focused_text, UiWeight::Semibold)
            } else {
                (ui.tab_text, UiWeight::Regular)
            };
            let text = self.fit_ui(name, label_size, weight, row.width - nav_pad * 2.0);
            self.push_ui_line(
                &text,
                row.x + nav_pad,
                row.y + ((row.height - ui_line_height(label_size)) * 0.5).round(),
                color,
                &mut instances,
            );
            self.page_hits.push((row, PageHit::Section(index)));
        }
        if !page.footer.is_empty() {
            let size = self.pt(DETAIL_PT);
            let text = self.fit_ui(
                &page.footer,
                size,
                UiWeight::Regular,
                nav.width - nav_pad * 4.0,
            );
            self.push_ui_line(
                &text,
                nav.x + nav_pad * 2.0,
                nav.y + nav.height - ui_line_height(size) - self.pt(14.0).round(),
                dim,
                &mut instances,
            );
        }

        // ---- the chosen section's rows ----
        let pad = self.pt(CONTENT_PAD).round();
        let content_x = nav.x + nav.width + pad;
        let content_w = (area.x + area.width - pad - content_x)
            .min(self.pt(CONTENT_MAX))
            .max(0.0);
        let heading_size = self.pt(HEADING_PT);
        let heading_top = area.y + self.pt(HEADING_TOP).round();
        let heading = self.fit_ui(&page.heading, heading_size, UiWeight::Semibold, content_w);
        self.push_ui_line(&heading, content_x, heading_top, ink, &mut instances);

        let row_h = self.pt(ROW_H).round();
        let rows_top = heading_top + ui_line_height(heading_size) + self.pt(HEADING_GAP).round();
        let row_pad = self.pt(ROW_PAD).round();
        let detail_size = self.pt(DETAIL_PT);
        let fits = self.page_rows_that_fit(area);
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
                rows_top + shown as f32 * row_h,
                content_w + row_pad * 2.0,
                row_h - self.pt(4.0).round(),
            );
            let focused = page.focus == Some(index);
            let hovered = matches!(hover, Some(PageHit::Row(at, _)) if at == index);
            if focused {
                instances.push(kit::outlined(
                    rect,
                    self.pt(RADIUS),
                    self.pt(1.5),
                    faint,
                    ui.accent,
                ));
            } else if hovered {
                instances.push(kit::rounded(rect, self.pt(RADIUS), faint));
            }
            self.page_hits
                .push((rect, PageHit::Row(index, RowPart::Body)));

            // The control, against the row's right edge.
            let right = rect.x + rect.width - row_pad;
            let control_left =
                self.push_control(&row.control, index, right, rect, hover, &mut instances);

            // Label over detail, in what is left.
            let room = (control_left - self.pt(16.0) - content_x).max(0.0);
            let label_line = ui_line_height(label_size);
            let detail_line = ui_line_height(detail_size);
            let lines = if row.detail.is_empty() {
                label_line
            } else {
                label_line + detail_line
            };
            let top = rect.y + ((rect.height - lines) * 0.5).round();
            let label = self.fit_ui(&row.label, label_size, UiWeight::Regular, room);
            self.push_ui_line(&label, content_x, top, ink, &mut instances);
            let detail = self.fit_ui(&row.detail, detail_size, UiWeight::Regular, room);
            self.push_ui_line(&detail, content_x, top + label_line, dim, &mut instances);
        }
        // More rows above or below than fit: say so, dimly.
        let hidden_below = page.rows.len().saturating_sub(page.first_row + fits);
        if page.first_row > 0 || hidden_below > 0 {
            let note = match (page.first_row, hidden_below) {
                (0, below) => format!("{below} more below"),
                (above, 0) => format!("{above} more above"),
                (above, below) => format!("{above} more above · {below} more below"),
            };
            let text = self.fit_ui(&note, detail_size, UiWeight::Regular, content_w);
            self.push_ui_line(
                &text,
                content_x + content_w - text.width,
                heading_top + ((ui_line_height(heading_size) - ui_line_height(detail_size)) * 0.5),
                dim,
                &mut instances,
            );
        }

        self.page_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Draw `control` with its right edge at `right`, centered in
    /// `row`. Records what can be pressed. Returns its left edge.
    fn push_control(
        &mut self,
        control: &Control,
        index: usize,
        right: f32,
        row: Rect,
        hover: PageHover,
        instances: &mut Vec<CellInstance>,
    ) -> f32 {
        let ui = self.ui.clone();
        let ink = ui.input_text;
        let size = self.pt(LABEL_PT);
        let h = self.pt(CONTROL_H).round();
        let top = row.y + ((row.height - h) * 0.5).round();
        let radius = self.pt(RADIUS);
        let line = self.pt(1.0);
        let text_top = |h: f32, top: f32| top + ((h - ui_line_height(size)) * 0.5).round();
        let over = |part: RowPart| hover == Some(PageHit::Row(index, part));
        let field_bg = |hovered: bool| {
            if hovered {
                between(ui.popup_bg, ui.popup_selected_bg)
            } else {
                ui.popup_bg
            }
        };
        match control {
            Control::None => right,
            Control::Toggle(on) => {
                let (w, th) = (self.pt(TOGGLE_W).round(), self.pt(TOGGLE_H).round());
                let track = Rect::new(right - w, row.y + ((row.height - th) * 0.5).round(), w, th);
                let color = if *on { ui.accent } else { ui.divider };
                instances.push(kit::rounded(track, th, color));
                let inset = self.pt(3.0).round();
                let knob = th - inset * 2.0;
                let knob_x = if *on {
                    track.x + track.width - inset - knob
                } else {
                    track.x + inset
                };
                instances.push(kit::rounded(
                    Rect::new(knob_x, track.y + inset, knob, knob),
                    knob,
                    Color::new(1.0, 1.0, 1.0, 1.0),
                ));
                self.page_hits
                    .push((track, PageHit::Row(index, RowPart::Control)));
                track.x
            }
            Control::Stepper(value) => {
                let button = self.pt(STEP_BUTTON).round();
                let value_w = self.pt(STEP_VALUE).round();
                let more = Rect::new(right - button, top, button, h);
                let less = Rect::new(more.x - value_w - button, top, button, h);
                for (rect, mark, part) in [(less, "−", RowPart::Less), (more, "+", RowPart::More)]
                {
                    instances.push(kit::outlined(
                        rect,
                        radius,
                        line,
                        field_bg(over(part)),
                        ui.divider,
                    ));
                    let glyph = self.fit_ui(mark, self.pt(15.0), UiWeight::Regular, rect.width);
                    self.push_ui_line(
                        &glyph,
                        rect.x + ((rect.width - glyph.width) * 0.5).round(),
                        rect.y + ((rect.height - ui_line_height(self.pt(15.0))) * 0.5).round(),
                        ink,
                        instances,
                    );
                    self.page_hits.push((rect, PageHit::Row(index, part)));
                }
                let text = self.fit_ui(value, size, UiWeight::Regular, value_w);
                self.push_ui_line(
                    &text,
                    less.x + button + ((value_w - text.width) * 0.5).round(),
                    text_top(h, top),
                    ink,
                    instances,
                );
                less.x
            }
            Control::Choice(value) => {
                let pad = self.pt(10.0).round();
                let icon = self.pt(14.0).round();
                let text = self.fit_ui(value, size, UiWeight::Regular, self.pt(FIELD_W));
                let w = (text.width + pad * 3.0 + icon).round();
                let rect = Rect::new(right - w, top, w, h);
                instances.push(kit::outlined(
                    rect,
                    radius,
                    line,
                    field_bg(over(RowPart::Control)),
                    ui.divider,
                ));
                self.push_ui_line(&text, rect.x + pad, text_top(h, top), ink, instances);
                self.push_icon(
                    Icon::ChevronDown,
                    rect.x + rect.width - pad - icon,
                    rect.y + ((rect.height - icon) * 0.5).round(),
                    icon,
                    ui.input_dim,
                    instances,
                );
                self.page_hits
                    .push((rect, PageHit::Row(index, RowPart::Control)));
                rect.x
            }
            Control::Text { value, editing } => {
                let rect = Rect::new(
                    right - self.pt(FIELD_W).round(),
                    top,
                    self.pt(FIELD_W).round(),
                    h,
                );
                self.push_field(
                    rect,
                    value,
                    *editing,
                    over(RowPart::Control),
                    None,
                    instances,
                );
                self.page_hits
                    .push((rect, PageHit::Row(index, RowPart::Control)));
                rect.x
            }
            Control::Button(label) => {
                let pad = self.pt(14.0).round();
                let text = self.fit_ui(label, size, UiWeight::Regular, self.pt(FIELD_W));
                let w = (text.width + pad * 2.0).round();
                let rect = Rect::new(right - w, top, w, h);
                instances.push(kit::outlined(
                    rect,
                    radius,
                    line,
                    field_bg(over(RowPart::Control)),
                    ui.divider,
                ));
                self.push_ui_line(&text, rect.x + pad, text_top(h, top), ink, instances);
                self.page_hits
                    .push((rect, PageHit::Row(index, RowPart::Control)));
                rect.x
            }
            Control::Swatch {
                color,
                hex,
                editing,
            } => {
                let w = self.pt(HEX_W).round();
                let rect = Rect::new(right - w, top, w, h);
                self.push_field(rect, hex, *editing, over(RowPart::Control), None, instances);
                let side = self.pt(SWATCH).round();
                let swatch = Rect::new(
                    rect.x - self.pt(10.0).round() - side,
                    row.y + ((row.height - side) * 0.5).round(),
                    side,
                    side,
                );
                // The color itself, ringed so a swatch the color of
                // the page can still be seen.
                instances.push(kit::outlined(
                    swatch,
                    self.pt(5.0),
                    line,
                    Color::new(color.r, color.g, color.b, 1.0),
                    ui.divider,
                ));
                self.page_hits
                    .push((rect, PageHit::Row(index, RowPart::Control)));
                swatch.x
            }
        }
    }

    /// A text field: a box, its text, and a text cursor after the
    /// text while it is being edited. Text too long for the field
    /// keeps its end in view.
    fn push_field(
        &mut self,
        rect: Rect,
        value: &str,
        editing: bool,
        hovered: bool,
        weight: Option<UiWeight>,
        instances: &mut Vec<CellInstance>,
    ) {
        let ui = self.ui.clone();
        let size = self.pt(LABEL_PT);
        let pad = self.pt(9.0).round();
        let bg = if hovered && !editing {
            between(ui.popup_bg, ui.popup_selected_bg)
        } else {
            ui.popup_bg
        };
        let (border, line) = if editing {
            (ui.accent, self.pt(1.5))
        } else {
            (ui.divider, self.pt(1.0))
        };
        instances.push(kit::outlined(rect, self.pt(RADIUS), line, bg, border));
        let text = self.fit_ui_tail(
            value,
            size,
            weight.unwrap_or(UiWeight::Regular),
            (rect.width - pad * 2.0 - self.pt(3.0)).max(0.0),
        );
        let top = rect.y + ((rect.height - ui_line_height(size)) * 0.5).round();
        self.push_ui_line(&text, rect.x + pad, top, ui.input_text, instances);
        if editing {
            let caret_h = (size * 1.25).round();
            instances.push(kit::fill(
                Rect::new(
                    (rect.x + pad + text.width + self.pt(1.0)).round(),
                    rect.y + ((rect.height - caret_h) * 0.5).round(),
                    self.pt(1.5),
                    caret_h,
                ),
                ui.cursor,
            ));
        }
    }
}
