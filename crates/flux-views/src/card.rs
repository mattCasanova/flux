use flux_color::Color;
use flux_drawlist::{DrawList, Outline, Text};
use flux_font::{Font, Measure};
use flux_math::{Point, Rect};
use flux_theme::UiColors;

use crate::constants::{CARD_MARGIN, CARD_SHADOW, LINE};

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

// What a card casts on what it floats over. Before its ground, and before
// the ground of a card beside it, so neither is darkened by the other's.
pub(crate) fn shadow(frame: Rect, radius: f32, list: &mut DrawList) {
    list.shadow(frame, radius, CARD_SHADOW);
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

    use super::{ground, kept_in, shadow};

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

    // The old Flux's: 28 points of spread, 10 down, half black.
    #[test]
    fn it_casts_a_soft_shadow_that_falls_under_it() {
        let frame = Rect::new(120.0, 40.0, 200.0, 80.0);
        let mut list = DrawList::new();
        shadow(frame, 10.0, &mut list);
        let cast: Vec<_> = list.shadows().collect();
        let [(rect, radius, shade)] = cast[..] else {
            panic!("one shadow: {cast:?}");
        };
        assert_eq!((rect, radius.to_bits()), (frame, 10.0_f32.to_bits()));
        assert_eq!(
            [shade.blur, shade.right, shade.down, shade.color.a].map(f32::to_bits),
            [28.0_f32, 0.0, 10.0, 0.5].map(f32::to_bits)
        );
        assert_eq!(list.rects().count(), 0);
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
