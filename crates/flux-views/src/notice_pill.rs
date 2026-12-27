use flux_drawlist::{DrawList, Text};
use flux_font::{Font, Measure, Weight};
use flux_math::{Point, Rect};
use flux_notices::{Notice, Tone};

use crate::constants::{
    NOTICE_HEIGHT, NOTICE_MARGIN, NOTICE_PADDING, NOTICE_RADIUS, NOTICE_SHADOW, TEXT_SIZE,
};
use crate::fit;
use crate::hit::Hit;
use crate::view::{Context, View};

const FONT: Font = Font::ui(TEXT_SIZE, Weight::Regular);

// The old Flux's notice: one line in a pill, in the middle of the
// main area near its top, over whatever is there. Its bounds are the
// main area's. It has no shadow yet: the renderer draws none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NoticePill<'a> {
    pub(crate) notice: &'a Notice,
}

#[derive(Clone, Debug, PartialEq)]
struct Layout {
    frame: Rect,
    words: String,
    origin: Point,
}

impl NoticePill<'_> {
    pub(crate) fn covers(self, area: Rect, text: &dyn Measure, at: Point) -> bool {
        let layout = self.layout(area, text);
        layout.is_some_and(|layout| layout.frame.contains(at))
    }

    // None where the main area has no room for a word of it.
    fn layout(self, area: Rect, text: &dyn Measure) -> Option<Layout> {
        // A notice too long for the main area is cut with a mark, not
        // run off its edge.
        let room = area.size.width - 2.0 * (NOTICE_PADDING + NOTICE_MARGIN);
        let words = fit::cut(&self.notice.text, FONT, room, text)?;
        // On whole points, so the pill and its words land on the same
        // pixels.
        let width = (text.width(&words, FONT) + 2.0 * NOTICE_PADDING).round();
        let left = (area.origin.x + ((area.size.width - width) / 2.0).max(0.0)).round();
        let top = (area.origin.y + NOTICE_MARGIN).round();
        Some(Layout {
            frame: Rect::new(left, top, width, NOTICE_HEIGHT),
            words,
            origin: Point::new(
                left + NOTICE_PADDING,
                top + ((NOTICE_HEIGHT - text.line_height(FONT)) / 2.0).round(),
            ),
        })
    }
}

impl View for NoticePill<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let Some(layout) = self.layout(bounds, context.text) else {
            return;
        };
        let ui = &context.theme.ui;
        let (back, ink) = match self.notice.tone {
            Tone::Warning => (ui.notice_bg, ui.notice_text),
            Tone::Info => (ui.popup_selected_bg, ui.popup_selected_text),
        };
        list.shadow(layout.frame, NOTICE_RADIUS, NOTICE_SHADOW);
        list.rounded(layout.frame, NOTICE_RADIUS, back);
        list.text(Text {
            content: layout.words,
            origin: layout.origin,
            font: FONT,
            color: ink,
        });
    }

    // A press on it goes to what is under it, but for a menu (`Root`).
    fn hit(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Hit> {
        None
    }
}

#[cfg(test)]
mod tests {
    use flux_drawlist::DrawList;
    use flux_math::{Point, Rect};
    use flux_notices::Notice;
    use flux_testscene::given;

    use super::NoticePill;
    use crate::view::View;
    use crate::view::tests::AsContext as _;

    // The main area of a window 1000 by 600 beside a sidebar of 230.
    const AREA: Rect = Rect::new(230.0, 34.0, 770.0, 566.0);

    fn drawn(notice: &Notice, area: Rect) -> DrawList {
        let given = given();
        let mut list = DrawList::new();
        NoticePill { notice }.draw(area, given.context(None), &mut list);
        list
    }

    // Each character is 6.5 wide: seven are 45.5, and the pill 73.5
    // with its ends, drawn 74.
    #[test]
    fn the_pill_is_in_the_middle_of_the_main_area_near_its_top() {
        let list = drawn(&Notice::warning("no room".to_owned()), AREA);
        let frames: Vec<Rect> = list.rects().map(|(rect, _)| rect).collect();
        assert_eq!(frames, [Rect::new(578.0, 42.0, 74.0, 28.0)]);
        // The old Flux's shadow under it, smaller than a card's.
        let cast: Vec<_> = list
            .shadows()
            .map(|(rect, _, shade)| (rect, shade.blur.to_bits(), shade.down.to_bits()))
            .collect();
        assert_eq!(cast, [(frames[0], 12.0_f32.to_bits(), 4.0_f32.to_bits())]);
        let words: Vec<(&str, Point)> = list
            .texts()
            .map(|text| (text.content.as_str(), text.origin))
            .collect();
        assert_eq!(words, [("no room", Point::new(592.0, 48.0))]);
    }

    #[test]
    fn a_warning_and_information_are_in_their_own_colors_of_the_theme() {
        let given = given();
        let ui = &given.theme.ui;
        let colors = |notice: &Notice| {
            let list = drawn(notice, AREA);
            let back = list.rects().map(|(_, color)| color).next();
            let ink = list.texts().map(|text| text.color).next();
            (back, ink)
        };
        assert_eq!(
            colors(&Notice::warning("no".to_owned())),
            (Some(ui.notice_bg), Some(ui.notice_text))
        );
        assert_eq!(
            colors(&Notice::info("yes".to_owned())),
            (Some(ui.popup_selected_bg), Some(ui.popup_selected_text))
        );
    }

    // An area 100 wide leaves the words 56: eight characters.
    #[test]
    fn words_too_long_for_the_main_area_are_cut_with_a_mark_and_stay_inside_it() {
        let area = Rect::new(230.0, 34.0, 100.0, 566.0);
        let list = drawn(&Notice::warning("the pane is too small".to_owned()), area);
        let words: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
        assert_eq!(words, ["the pan…"]);
        let frames: Vec<Rect> = list.rects().map(|(rect, _)| rect).collect();
        assert_eq!(frames, [Rect::new(240.0, 42.0, 80.0, 28.0)]);
    }

    #[test]
    fn a_main_area_with_no_room_for_a_word_shows_no_pill() {
        let narrow = Rect::new(230.0, 34.0, 40.0, 566.0);
        let list = drawn(&Notice::warning("no room".to_owned()), narrow);
        assert_eq!(list.rects().count(), 0);
        assert_eq!(list.texts().count(), 0);
    }

    #[test]
    fn a_press_on_the_pill_is_not_the_pills() {
        let given = given();
        let notice = Notice::warning("no room".to_owned());
        let on_it = Point::new(600.0, 50.0);
        assert_eq!(
            NoticePill { notice: &notice }.hit(AREA, given.context(None), on_it),
            None
        );
    }
}
