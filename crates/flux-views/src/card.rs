use flux_color::Color;
use flux_drawlist::{DrawList, Outline, Text};
use flux_font::{Font, Measure};
use flux_math::{Point, Rect};
use flux_theme::UiColors;

use crate::constants::{CARD_MARGIN, LINE};

// What floats over the rest lies on one ground and keeps inside what it floats
// over by one rule, so a menu, a tooltip and what is said beside a row look
// and sit alike. Its corners are its own: a box of one line is rounder at ten
// points than a list is.
pub(crate) fn ground(frame: Rect, radius: f32, ui: &UiColors, list: &mut DrawList) {
    let edge = Outline {
        width: LINE,
        color: ui.divider,
    };
    list.outlined(frame, radius, ui.popup_bg, Some(edge));
}

// Where a card so wide is, that would start at `starts`: no nearer either side
// of what it floats over than its margin. Where that is too narrow for it, its
// start is what shows.
pub(crate) fn kept_in(starts: f32, width: f32, within: Rect) -> f32 {
    let last = within.right() - CARD_MARGIN - width;
    starts.min(last).max(within.origin.x + CARD_MARGIN)
}

pub(crate) fn middle(row: Rect, tall: f32) -> f32 {
    row.origin.y + (row.size.height - tall) / 2.0
}

#[derive(Clone, Copy)]
pub(crate) struct Ink(pub(crate) Font, pub(crate) Color);

// Words in the middle of their row, on a whole point down so no line of them
// is drawn across two rows of pixels.
pub(crate) fn line(
    content: String,
    left: f32,
    row: Rect,
    Ink(font, color): Ink,
    text: &dyn Measure,
) -> Text {
    Text {
        content,
        origin: Point::new(left, middle(row, text.line_height(font)).round()),
        font,
        color,
    }
}

#[cfg(test)]
mod tests {
    use flux_drawlist::{DrawList, Outline};
    use flux_math::Rect;
    use flux_testscene::given;

    use super::{ground, kept_in};

    const WITHIN: Rect = Rect::new(100.0, 0.0, 400.0, 300.0);

    #[test]
    fn it_lies_on_the_menu_color_with_a_thin_line_round_it() {
        let given = given();
        let ui = &given.theme.ui;
        let frame = Rect::new(120.0, 40.0, 200.0, 80.0);
        let mut list = DrawList::new();
        ground(frame, 10.0, ui, &mut list);
        assert_eq!(list.rects().collect::<Vec<_>>(), [(frame, ui.popup_bg)]);
        let edge = Outline {
            width: 1.0,
            color: ui.divider,
        };
        assert_eq!(
            list.shaped().collect::<Vec<_>>(),
            [(frame, 10.0, Some(edge))]
        );
    }

    #[test]
    fn it_starts_where_it_would_but_no_nearer_a_side_than_its_margin() {
        assert_eq!(kept_in(200.0, 100.0, WITHIN), 200.0);
        assert_eq!(kept_in(90.0, 100.0, WITHIN), 104.0);
        assert_eq!(kept_in(450.0, 100.0, WITHIN), 396.0);
    }

    #[test]
    fn one_too_wide_for_its_room_shows_its_start() {
        assert_eq!(kept_in(200.0, 500.0, WITHIN), 104.0);
    }
}
