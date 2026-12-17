//! Where the sidebar's rows are: the sizes the panel is laid out by,
//! each row's band, its close button, and, once the rows are drawn,
//! what of them a point is over. The draw and the hit both go by
//! this, so they cannot disagree.

use super::{SidebarHit, SidebarLook};
use crate::ui::kit::{Band, contains, measure};
use flux_types::{Rect, num};

/// The panel's sizes this frame, in pixels: how it looks, on a screen
/// of this scale and a window this tall.
#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub(super) look: SidebarLook,
    pub(super) window_h: f32,
    /// The height of one row, and the top of the first.
    pub(super) entry_h: f32,
    pub(super) first_top: f32,
    /// Space between the panel's edge and a row's highlight, and
    /// inside the highlight left and right of its content.
    pub(super) inset: f32,
    pub(super) pad: f32,
    pub(super) icon: f32,
    /// Where a row's words start and where they must end.
    pub(super) text_left: f32,
    pub(super) text_right: f32,
    /// A close button's side.
    button: f32,
}

/// One row's place in the panel, and how it stands.
#[derive(Clone, Copy)]
pub(super) struct Slot {
    pub(super) index: usize,
    /// Top and height of the row.
    pub(super) band: Band,
    pub(super) focused: bool,
    pub(super) hovered: bool,
}

impl Layout {
    /// `scale` is pixels per point.
    pub(super) fn new(look: SidebarLook, scale: f32, window_h: f32) -> Self {
        let px = |points| measure::px(points, scale);
        let (inset, pad) = (
            px(measure::SIDEBAR_ENTRY_INSET),
            px(measure::SIDEBAR_ENTRY_PAD),
        );
        let icon = px(measure::SIDEBAR_ICON);
        Self {
            look,
            window_h,
            entry_h: px(measure::SIDEBAR_ENTRY),
            first_top: look.top + px(measure::SIDEBAR_TOP_PAD),
            inset,
            pad,
            icon,
            text_left: inset + pad + icon + px(measure::SIDEBAR_ICON_GAP),
            text_right: look.width - inset - pad,
            button: px(measure::CLOSE_BUTTON),
        }
    }

    /// Where row `index` lies down the panel; `None` when it would end
    /// past the window's foot, where no row is drawn.
    pub(super) fn band(&self, index: usize) -> Option<Band> {
        let top = self.first_top + num::f32_from_usize(index) * self.entry_h;
        (top + self.entry_h <= self.window_h).then_some(Band::new(top, self.entry_h))
    }

    /// The close button of the row in `band`: a square in the middle
    /// of the row's height, just inside the right end of its
    /// highlight. A panel too narrow to hold it beside the status dot
    /// has none: the rect is empty.
    fn close_rect(&self, band: Band) -> Rect {
        let x = self.look.width - self.inset - self.pad * 0.5 - self.button;
        let size = if x < self.text_left { 0.0 } else { self.button };
        Rect::new(
            x.max(0.0),
            band.top + ((self.entry_h - size) * 0.5).round(),
            size,
            size,
        )
    }

    /// The close button `slot` shows, if it shows one: only the
    /// hovered row has it, only once the panel is fully open, and only
    /// when there is room for it.
    pub(super) fn close_button(&self, slot: Slot) -> Option<Rect> {
        let button = self.close_rect(slot.band);
        let shown = self.look.labels > 0.99 && slot.hovered && button.width > 0.0;
        shown.then_some(button)
    }
}

/// What was last drawn of the panel's rows: each row's band, top to
/// bottom, how wide the panel was, and the close button where one is
/// drawn.
#[derive(Debug)]
pub(crate) struct SidebarPlaces {
    width: f32,
    rows: Vec<Band>,
    close: Option<(usize, Rect)>,
}

impl SidebarPlaces {
    /// No panel drawn.
    pub(crate) const fn none() -> Self {
        Self {
            width: 0.0,
            rows: Vec::new(),
            close: None,
        }
    }

    /// The places of a panel `width` pixels wide, its rows to come.
    pub(super) const fn of(width: f32) -> Self {
        Self {
            width,
            rows: Vec::new(),
            close: None,
        }
    }

    /// Note a row as it is drawn, in `slot`, with its close button
    /// if it shows one.
    pub(super) fn add(&mut self, slot: Slot, close: Option<Rect>) {
        self.rows.push(slot.band);
        if let Some(button) = close {
            self.close = Some((slot.index, button));
        }
    }

    /// What of the rows (`x`, `y`) is over. Rows are told apart by `y`
    /// alone: whether the point is on the panel at all is the
    /// caller's to say.
    pub(super) fn hit(&self, x: f32, y: f32) -> SidebarHit {
        let Some(row) = self
            .rows
            .iter()
            .position(|band| y >= band.top && y < band.top + band.height)
        else {
            return SidebarHit::Nothing;
        };
        if let Some((with_button, button)) = self.close
            && with_button == row
            && contains(&button, x, y)
        {
            return SidebarHit::Close(row);
        }
        SidebarHit::Row(row)
    }

    /// Where row `row` was drawn, across the panel's width.
    pub(super) fn row_rect(&self, row: usize) -> Option<Rect> {
        let band = self.rows.get(row)?;
        Some(Rect::new(0.0, band.top, self.width, band.height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The full panel, `width` pixels wide, under a titlebar `top`
    /// pixels tall, in a 1000 px window.
    fn layout(width: f32, top: f32, scale: f32) -> Layout {
        let look = SidebarLook {
            width,
            top,
            labels: 1.0,
            floating: false,
        };
        Layout::new(look, scale, 1000.0)
    }

    fn hovered(layout: &Layout, index: usize) -> Slot {
        Slot {
            index,
            band: layout.band(index).unwrap(),
            focused: false,
            hovered: true,
        }
    }

    #[test]
    fn close_button_sits_inside_the_right_end_of_its_entry() {
        // A 480px panel below a 68px titlebar, on a 2x screen.
        let panel = layout(480.0, 68.0, 2.0);
        let first = panel.close_button(hovered(&panel, 0)).unwrap();
        // Inside the highlight, which ends 12px from the panel's edge.
        assert!(first.x + first.width < 480.0 - 12.0);
        assert!(first.x + first.width > 480.0 - 40.0);
        // In the middle of the entry's height: 68 + 12 + 46 = 126.
        assert_eq!(first, Rect::new(422.0, 126.0 - 18.0, 36.0, 36.0));
        let third = panel.close_button(hovered(&panel, 2)).unwrap();
        assert_eq!(third, Rect::new(422.0, first.y + 2.0 * 92.0, 36.0, 36.0));
    }

    #[test]
    fn close_button_is_half_the_size_on_a_plain_screen() {
        let panel = layout(240.0, 34.0, 1.0);
        let button = panel.close_button(hovered(&panel, 0)).unwrap();
        assert_eq!((button.width, button.height), (18.0, 18.0));
    }

    #[test]
    fn a_very_narrow_panel_has_no_close_button() {
        let panel = layout(20.0, 0.0, 2.0);
        assert_eq!(panel.close_button(hovered(&panel, 0)), None);
        let button = panel.close_rect(panel.band(0).unwrap());
        assert!(button.x >= 0.0);
        // Just wide enough for the dot's slot and the button.
        let wide = layout(160.0, 0.0, 2.0);
        assert!(wide.close_button(hovered(&wide, 0)).is_some());
    }

    #[test]
    fn only_the_hovered_row_of_a_fully_open_panel_shows_its_button() {
        let panel = layout(480.0, 0.0, 2.0);
        let mut slot = hovered(&panel, 1);
        slot.hovered = false;
        assert_eq!(panel.close_button(slot), None);
        let mut opening = panel;
        opening.look.labels = 0.99;
        assert_eq!(opening.close_button(hovered(&opening, 1)), None);
    }

    #[test]
    fn a_row_that_would_end_past_the_windows_foot_has_no_band() {
        // 12px under the top, 92px rows, a 1000px window: ten fit.
        let panel = layout(480.0, 0.0, 2.0);
        assert_eq!(panel.band(9), Some(Band::new(840.0, 92.0)));
        assert_eq!(panel.band(10), None);
    }

    /// The places of `rows` rows of `panel`, with `hovered` hovered.
    fn drawn(panel: &Layout, rows: usize, hovered: Option<usize>) -> SidebarPlaces {
        let mut places = SidebarPlaces::of(panel.look.width);
        for index in 0..rows {
            let Some(band) = panel.band(index) else { break };
            let slot = Slot {
                index,
                band,
                focused: false,
                hovered: hovered == Some(index),
            };
            places.add(slot, panel.close_button(slot));
        }
        places
    }

    #[test]
    fn a_point_is_over_the_row_whose_band_holds_it() {
        let panel = layout(480.0, 0.0, 2.0);
        let places = drawn(&panel, 3, None);
        assert_eq!(
            places.hit(5.0, 11.5),
            SidebarHit::Nothing,
            "above the first"
        );
        assert_eq!(places.hit(5.0, 12.0), SidebarHit::Row(0));
        assert_eq!(places.hit(5.0, 103.5), SidebarHit::Row(0));
        assert_eq!(places.hit(5.0, 104.0), SidebarHit::Row(1));
        assert_eq!(places.hit(5.0, 287.5), SidebarHit::Row(2));
        assert_eq!(
            places.hit(5.0, 288.0),
            SidebarHit::Nothing,
            "below the last"
        );
        // Across, any point: the caller says whether it is on the panel.
        assert_eq!(places.hit(900.0, 104.0), SidebarHit::Row(1));
        let rect = places.row_rect(1).unwrap();
        assert_eq!(rect, Rect::new(0.0, 104.0, 480.0, 92.0));
        assert_eq!(places.row_rect(3), None);
    }

    #[test]
    fn the_close_button_is_hit_only_on_the_row_that_shows_it() {
        let panel = layout(480.0, 0.0, 2.0);
        let places = drawn(&panel, 3, Some(1));
        let button = panel.close_button(hovered(&panel, 1)).unwrap();
        let (x, y) = (button.x, button.y);
        assert_eq!(places.hit(x, y), SidebarHit::Close(1));
        assert_eq!(places.hit(x - 0.5, y), SidebarHit::Row(1));
        assert_eq!(places.hit(x + button.width, y), SidebarHit::Row(1));
        assert_eq!(
            places.hit(x, y + 92.0),
            SidebarHit::Row(2),
            "row 2 shows none"
        );
        assert_eq!(drawn(&panel, 3, None).hit(x, y), SidebarHit::Row(1));
    }

    #[test]
    fn rows_past_the_windows_foot_are_not_hit() {
        let panel = layout(480.0, 0.0, 2.0);
        // Row 9 ends at 932; row 10 would end at 1024.
        let places = drawn(&panel, 40, Some(12));
        assert_eq!(places.hit(5.0, 931.5), SidebarHit::Row(9));
        assert_eq!(places.hit(5.0, 932.0), SidebarHit::Nothing);
        assert_eq!(places.close, None, "the hovered row is not drawn");
        assert_eq!(places.row_rect(10), None);
        assert_eq!(SidebarPlaces::none().hit(5.0, 50.0), SidebarHit::Nothing);
    }
}
