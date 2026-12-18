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
use crate::ui::kit::controls::ControlPart;
use crate::ui::kit::{Band, Canvas, Label, Outline, Screen, between, measure};
use flux_types::{Color, Node, PageStrip, Rect, Scene, num};

pub use flux_types::{PageHit, PageRow, PageView, RowPart};

/// What the pointer is over, for the page to mark it.
pub(crate) type PageHover = Option<PageHit>;

/// Where the page last sat, and what on it can be pressed.
///
/// The same page, on the same screen, is not sent again.
#[derive(Default)]
pub(crate) struct Book {
    area: Option<Rect>,
    hits: Vec<(Rect, PageHit)>,
    kept: Option<Kept>,
}

/// What the page was last drawn from. The same page, on the same
/// screen, is not sent again.
struct Kept {
    strip: PageStrip,
    screen: Screen,
}

impl Book {
    /// The lists drawn from this page are stale. The next draw
    /// sends them again.
    pub(crate) fn stale(&mut self) {
        self.kept = None;
    }

    fn same(&self, strip: &PageStrip, screen: &Screen) -> bool {
        self.kept
            .as_ref()
            .is_some_and(|kept| kept.strip == *strip && kept.screen == *screen)
    }
}

/// Paints a page: what to show, where, what the pointer is over,
/// and the list of what can be pressed, filled in as it is drawn.
struct Painter<'a, 'c> {
    canvas: &'a mut Canvas<'c>,
    hits: &'a mut Vec<(Rect, PageHit)>,
    page: &'a PageView,
    area: Rect,
    hover: PageHover,
    /// The color of the mark behind a row.
    faint: Color,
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

/// Where the list of sections is: down the left of `area`.
fn nav_rect(canvas: &Canvas<'_>, area: Rect) -> Rect {
    let nav_w = canvas.px(measure::PAGE_NAV_WIDTH).min(area.width * 0.4);
    Rect::new(area.x, area.y, nav_w, area.height)
}

impl Column {
    /// The column right of the section list `nav`, in `area`.
    fn beside(canvas: &Canvas<'_>, nav: Rect, area: Rect) -> Self {
        let pad = canvas.px(measure::PAGE_PAD);
        let x = nav.x + nav.width + pad;
        let width = (area.x + area.width - pad - x)
            .min(canvas.pt(measure::PAGE_MAX_WIDTH))
            .max(0.0);
        let heading_size = canvas.pt(measure::HEADING_PT);
        let heading_top = area.y + canvas.px(measure::PAGE_HEADING_TOP);
        Self {
            x,
            width,
            heading_top,
            heading_size,
            rows_top: heading_top
                + ui_line_height(heading_size)
                + canvas.px(measure::PAGE_HEADING_GAP),
            row_h: canvas.px(measure::PAGE_ROW),
        }
    }
}

impl Painter<'_, '_> {
    /// The list of sections in `nav`, with the line of small print
    /// at its foot.
    fn nav(&mut self, nav: Rect) {
        let ui = self.canvas.ui;
        self.canvas.fill(nav, ui.tab_bg);
        let line = self.canvas.hairline();
        self.canvas.fill(
            Rect::new(nav.x + nav.width - line, nav.y, line, nav.height),
            ui.divider,
        );
        let page = self.page;
        for (index, name) in page.sections.iter().enumerate() {
            let Some(row) = self.section_rect(nav, index) else {
                break;
            };
            self.section(row, index, name);
        }
        self.footer(nav);
    }

    /// Where section `index`'s name goes in the list `nav`. `None`
    /// where it would run off the foot of the page.
    fn section_rect(&self, nav: Rect, index: usize) -> Option<Rect> {
        let canvas = &*self.canvas;
        let nav_pad = canvas.px(measure::PAGE_NAV_PAD);
        let nav_row = canvas.px(measure::PAGE_NAV_ROW);
        let row = Rect::new(
            nav.x + nav_pad,
            nav.y + canvas.px(measure::PAGE_NAV_TOP) + num::f32_from_usize(index) * nav_row,
            (nav.width - nav_pad * 2.0).max(0.0),
            nav_row - canvas.px(measure::PAGE_NAV_GAP),
        );
        let off_the_foot = row.y + row.height > self.area.y + self.area.height;
        (!off_the_foot).then_some(row)
    }

    /// One section's `name` in the list, in `row`.
    fn section(&mut self, row: Rect, index: usize, name: &str) {
        let canvas = &mut *self.canvas;
        let ui = canvas.ui;
        let nav_pad = canvas.px(measure::PAGE_NAV_PAD);
        let label_size = canvas.pt(measure::LABEL_PT);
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
    }

    /// The dim line at the foot of the section list.
    fn footer(&mut self, nav: Rect) {
        if self.page.footer.is_empty() {
            return;
        }
        let canvas = &mut *self.canvas;
        let nav_pad = canvas.px(measure::PAGE_NAV_PAD);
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
            nav.y + nav.height - ui_line_height(size) - canvas.px(measure::PAGE_FOOTER_BOTTOM),
            canvas.ui.input_dim,
        );
    }

    /// The heading over the rows of `column`.
    fn heading(&mut self, column: &Column) {
        let canvas = &mut *self.canvas;
        let heading = canvas.text(
            &self.page.heading,
            column.heading_size,
            UiWeight::Semibold,
            column.width,
        );
        let ink = canvas.ui.input_text;
        canvas.draw(&heading, column.x, column.heading_top, ink);
    }

    /// `row`, the page's row `index` and the `shown`th on screen: its
    /// mark, its control against its right edge, and its label over
    /// its detail in what is left.
    fn row(&mut self, column: &Column, shown: usize, index: usize, row: &PageRow) {
        let faint = self.faint;
        let canvas = &mut *self.canvas;
        let ui = canvas.ui;
        let row_pad = canvas.px(measure::PAGE_ROW_PAD);
        let rect = Rect::new(
            column.x - row_pad,
            column.rows_top + num::f32_from_usize(shown) * column.row_h,
            column.width + row_pad * 2.0,
            column.row_h - canvas.px(measure::PAGE_ROW_GAP),
        );
        let focused = self.page.focus == Some(index);
        let hovered = matches!(self.hover, Some(PageHit::Row(at, _)) if at == index);
        if focused {
            let ring = Outline {
                width: canvas.pt(measure::FOCUS_RING),
                color: ui.accent,
            };
            canvas.outlined(rect, canvas.pt(measure::RADIUS), faint, ring);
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

/// The page as a parent, and each pressable part as a child.
///
/// `hits` are in window coordinates, in the order they were drawn.
/// A child sits inside the page: its origin is the page's top-left.
/// The last child is the one in front. The page answers
/// [`PageHit::Page`].
fn page_tree(area: Rect, hits: &[(Rect, PageHit)]) -> Node<PageHit> {
    let mut page = Node::new(area, Some(PageHit::Page));
    for (place, hit) in hits {
        page.push(Node::new(
            Rect::new(
                place.x - area.x,
                place.y - area.y,
                place.width,
                place.height,
            ),
            Some(*hit),
        ));
    }
    page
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
        num::usize_from_f32(((area.height - top) / self.px(measure::PAGE_ROW)).floor()).max(1)
    }

    /// What of the page the point (`x`, `y`), in pixels, is over.
    ///
    /// The page is the parent and answers [`PageHit::Page`] where
    /// nothing on it can be pressed. Each pressable part is a child,
    /// and the last one drawn is the one in front. A point outside
    /// the page is [`PageHit::Outside`].
    pub fn page_hit(&self, x: f32, y: f32) -> PageHit {
        let Some(area) = self.page_book.area else {
            return PageHit::Outside;
        };
        let tree = page_tree(area, &self.page_book.hits);
        let Some(hit) = tree.hit(x, y) else {
            return PageHit::Outside;
        };
        *hit
    }

    /// The middle of what answers `hit`, in pixels: where a test
    /// clicks.
    #[doc(hidden)]
    pub fn page_center_of(&self, hit: PageHit) -> Option<(f32, f32)> {
        self.page_book
            .hits
            .iter()
            .find(|(_, at)| *at == hit)
            .map(|(rect, _)| (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5))
    }

    /// Draw `page` as the scene's page. No footer or sidebar comes
    /// with it.
    ///
    /// The scene pictures and the pixel tests draw the page this way.
    #[doc(hidden)]
    pub fn show_page(&mut self, page: Option<&PageView>, area: Rect, hover: PageHover) {
        self.draw(&Scene {
            page: page.map(|view| PageStrip {
                view: view.clone(),
                area,
                hover,
            }),
            ..Scene::default()
        });
    }

    /// Draw the page `scene` holds. The same page, on the same
    /// screen, is left as it is.
    pub(crate) fn paint_page(&mut self, strip: &PageStrip) {
        let screen = self.screen();
        if self.page_book.same(strip, &screen) {
            return;
        }
        let area = strip.area;
        let mut instances = std::mem::take(&mut self.page_instances);
        instances.clear();
        self.page_book.hits.clear();
        self.page_book.area = Some(area);
        let ui = self.ui.clone();
        let clear = self.clear_color;
        let fits = self.page_rows_that_fit(area);
        let mut hits = std::mem::take(&mut self.page_book.hits);
        let mut canvas = self.canvas(&ui, &mut instances);
        // The page itself, over whatever the panes drew.
        canvas.fill(area, clear);
        let nav = nav_rect(&canvas, area);
        let column = Column::beside(&canvas, nav, area);
        let mut painter = Painter {
            canvas: &mut canvas,
            hits: &mut hits,
            page: &strip.view,
            area,
            hover: strip.hover,
            faint: between(clear, ui.popup_selected_bg),
        };
        painter.nav(nav);
        painter.heading(&column);
        let on_show = strip
            .view
            .rows
            .iter()
            .enumerate()
            .skip(strip.view.first_row)
            .take(fits);
        for (shown, (index, row)) in on_show.enumerate() {
            painter.row(&column, shown, index, row);
        }
        painter.more_rows_note(&column, fits);

        self.page_book.hits = hits;
        self.page_instances = instances;
        self.page_book.kept = Some(Kept {
            strip: strip.clone(),
            screen,
        });
        self.rebuild_combined_buffer();
    }

    /// Take the page off the screen. A scene with no page does this.
    /// One already down is left as it is.
    pub(crate) fn take_page_down(&mut self) {
        self.page_book.kept = None;
        if self.page_instances.is_empty() && self.page_book.area.is_none() {
            return;
        }
        self.page_instances.clear();
        self.page_book.hits.clear();
        self.page_book.area = None;
        self.rebuild_combined_buffer();
    }
}

#[cfg(test)]
mod tests {
    use super::{PageHit, RowPart, page_tree};
    use flux_types::Rect;

    /// A control drawn after its row is in front of that row.
    ///
    /// The page answers where neither is. Outside the page, nobody does.
    #[test]
    fn a_control_is_in_front_of_its_row_and_the_page_behind_both() {
        let area = Rect::new(100.0, 40.0, 700.0, 560.0);
        let body = Rect::new(400.0, 200.0, 280.0, 40.0);
        let control = Rect::new(640.0, 208.0, 40.0, 24.0);
        let tree = page_tree(
            area,
            &[
                (body, PageHit::Row(3, RowPart::Body)),
                (control, PageHit::Row(3, RowPart::Control)),
            ],
        );
        assert_eq!(
            tree.hit(660.0, 220.0).copied(),
            Some(PageHit::Row(3, RowPart::Control)),
            "the control"
        );
        assert_eq!(
            tree.hit(450.0, 202.0).copied(),
            Some(PageHit::Row(3, RowPart::Body)),
            "the row, above its control"
        );
        assert_eq!(
            tree.hit(150.0, 100.0).copied(),
            Some(PageHit::Page),
            "the page"
        );
        assert_eq!(tree.hit(50.0, 220.0).copied(), None, "outside the page");
        assert_eq!(
            tree.hit(control.x, control.y).copied(),
            Some(PageHit::Row(3, RowPart::Control)),
            "the control's left and top edges"
        );
        assert_eq!(
            tree.hit(control.x + control.width, control.y + control.height * 0.5)
                .copied(),
            Some(PageHit::Page),
            "the control's right edge is the page behind the row"
        );
    }
}
