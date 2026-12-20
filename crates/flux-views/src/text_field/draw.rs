use flux_color::Color;
use flux_drawlist::{DrawList, Text};
use flux_font::{Face, Font, Measure, Weight};
use flux_math::{Point, Rect};

use super::TextField;
use crate::constants::{
    CARET_GAP, CARET_PER_TEXT, CARET_ROOM, CARET_WIDTH, FIELD_GAP, ICON_SIZE, TEXT_SIZE,
};
use crate::hit::Hit;
use crate::view::{Context, View};

// How a text field is drawn: its icon, then its words, or its
// placeholder while there are none, and its caret only while it has
// the keys. It has no box of its own: what it is drawn on is its
// background.
const FONT: Font = Font {
    face: Face::Ui,
    size: TEXT_SIZE,
    weight: Weight::Regular,
};

// The old Flux's field: while typing, the words before the caret
// keep their end in view, and those after it are cut where the
// field ends. (The two are shaped apart, so a pair of letters that
// kern may move a pixel as the caret passes between them.)
fn draw_typing(field: &TextField, words: Rect, context: Context<'_>, list: &mut DrawList) {
    let ui = &context.theme.ui;
    let room = (words.size.width - CARET_ROOM).max(0.0);
    let before = tail(field.before_caret(), room, context.text);
    write(list, before, words.origin, ui.input_text);
    let caret = words.origin.x + context.text.width(before, FONT);
    let (after, color) = if field.text().is_empty() {
        (field.placeholder, ui.input_dim)
    } else {
        (field.after_caret(), ui.input_text)
    };
    let after = head(after, words.right() - caret, context.text);
    write(list, after, Point::new(caret, words.origin.y), color);
    let height = (TEXT_SIZE * CARET_PER_TEXT).round();
    list.rect(
        Rect::new(
            caret + CARET_GAP,
            words.origin.y + (words.size.height - height) / 2.0,
            CARET_WIDTH,
            height,
        ),
        context.theme.cursor,
    );
}

fn draw_at_rest(field: &TextField, words: Rect, context: Context<'_>, list: &mut DrawList) {
    let ui = &context.theme.ui;
    let (said, color) = if field.text().is_empty() {
        (field.placeholder, ui.input_dim)
    } else {
        (field.text(), ui.input_text)
    };
    let said = head(said, words.size.width, context.text);
    write(list, said, words.origin, color);
}

impl View for TextField {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.icon(self.icon, icon_rect(bounds), context.theme.ui.input_dim);
        let words = words_rect(bounds);
        if self.focused {
            draw_typing(self, words, context, list);
        } else {
            draw_at_rest(self, words, context, list);
        }
    }

    fn hit(&self, bounds: Rect, _context: Context<'_>, at: Point) -> Option<Hit> {
        bounds.contains(at).then_some(self.hit)
    }
}

fn icon_rect(bounds: Rect) -> Rect {
    Rect::new(
        bounds.origin.x,
        bounds.origin.y + (bounds.size.height - ICON_SIZE) / 2.0,
        ICON_SIZE,
        ICON_SIZE,
    )
}

// One line's height, in the middle of the field, from after the icon
// to the field's end.
fn words_rect(bounds: Rect) -> Rect {
    let left = (bounds.origin.x + ICON_SIZE + FIELD_GAP).min(bounds.right());
    let height = FONT.line_height();
    Rect::new(
        left,
        bounds.origin.y + (bounds.size.height - height) / 2.0,
        bounds.right() - left,
        height,
    )
}

fn write(list: &mut DrawList, content: &str, origin: Point, color: Color) {
    if !content.is_empty() {
        list.text(Text {
            content: content.to_owned(),
            origin,
            font: FONT,
            color,
        });
    }
}

// The longest end of `text` that fits `room`.
fn tail<'a>(text: &'a str, room: f32, measure: &dyn Measure) -> &'a str {
    text.char_indices()
        .filter_map(|(start, _)| text.get(start..))
        .find(|end| measure.width(end, FONT) <= room)
        .unwrap_or_default()
}

// The longest start of `text` that fits `room`.
fn head<'a>(text: &'a str, room: f32, measure: &dyn Measure) -> &'a str {
    text.char_indices()
        .rev()
        .filter_map(|(last, character)| text.get(..last + character.len_utf8()))
        .find(|start| measure.width(start, FONT) <= room)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use flux_drawlist::{DrawList, Icon};
    use flux_math::{Point, Rect};

    use super::{head, tail};
    use crate::hit::{Hit, SidebarHit};
    use crate::text_field::TextField;
    use crate::view::View;
    use crate::view::tests::{Given, HalfItsSize, given};

    // Its words start at 28 and have 163 points; a character of the
    // made-up measure is 6.5 wide.
    const BOUNDS: Rect = Rect::new(8.0, 34.0, 183.0, 34.0);
    const HIT: Hit = Hit::Sidebar(SidebarHit::Search);
    const PLACEHOLDER: &str = "Search tabs...";

    const EMPTY: TextField = TextField::new(Icon::Search, PLACEHOLDER, HIT);

    // `text` typed, then the caret moved `back` characters.
    fn holding(text: &str, back: usize) -> TextField {
        let mut field = EMPTY;
        field.insert(text);
        for _ in 0..back {
            field.move_left();
        }
        field
    }

    fn drawn(field: &TextField, focused: bool, given: &Given) -> DrawList {
        let mut field = field.clone();
        field.focused = focused;
        let mut list = DrawList::new();
        field.draw(BOUNDS, given.context(None), &mut list);
        list
    }

    fn said(list: &DrawList) -> Vec<(&str, f32)> {
        list.texts()
            .map(|text| (text.content.as_str(), text.origin.x))
            .collect()
    }

    #[test]
    fn its_icon_is_at_its_left_in_the_middle_in_the_dim_color() {
        let given = given();
        let list = drawn(&EMPTY, false, &given);
        assert_eq!(
            list.icons().collect::<Vec<_>>(),
            [(
                Icon::Search,
                Rect::new(8.0, 43.0, 16.0, 16.0),
                given.theme.ui.input_dim
            )]
        );
    }

    #[test]
    fn empty_and_at_rest_it_shows_its_placeholder_dim_and_no_caret() {
        let given = given();
        let list = drawn(&EMPTY, false, &given);
        assert_eq!(said(&list), [(PLACEHOLDER, 28.0)]);
        let colors: Vec<_> = list.texts().map(|text| text.color).collect();
        assert_eq!(colors, [given.theme.ui.input_dim]);
        assert_eq!(list.rects().count(), 0);
    }

    #[test]
    fn its_words_are_in_the_middle_of_its_height() {
        let given = given();
        let list = drawn(&EMPTY, false, &given);
        let text = list.texts().next().unwrap_or_else(|| panic!("no words"));
        let middle = text.origin.y + text.font.line_height() / 2.0;
        assert!((middle - 51.0).abs() < 1e-4, "{middle}");
    }

    #[test]
    fn at_rest_what_was_typed_takes_the_placeholder_s_place() {
        let given = given();
        let list = drawn(&holding("flux", 0), false, &given);
        assert_eq!(said(&list), [("flux", 28.0)]);
        let colors: Vec<_> = list.texts().map(|text| text.color).collect();
        assert_eq!(colors, [given.theme.ui.input_text]);
        assert_eq!(list.rects().count(), 0);
    }

    #[test]
    fn focused_and_empty_the_caret_stands_before_the_placeholder() {
        let given = given();
        let list = drawn(&EMPTY, true, &given);
        assert_eq!(said(&list), [(PLACEHOLDER, 28.0)]);
        assert_eq!(
            list.rects().collect::<Vec<_>>(),
            [(Rect::new(29.0, 43.0, 1.5, 16.0), given.theme.cursor)]
        );
    }

    #[test]
    fn the_caret_stands_between_the_words_before_it_and_those_after() {
        let given = given();
        let list = drawn(&holding("flux", 2), true, &given);
        assert_eq!(said(&list), [("fl", 28.0), ("ux", 41.0)]);
        let carets: Vec<f32> = list.rects().map(|(rect, _)| rect.origin.x).collect();
        assert_eq!(carets, [42.0]);
    }

    #[test]
    fn the_caret_is_drawn_last_over_the_words() {
        let list = drawn(&holding("flux", 2), true, &given());
        let on_top = list.items().last();
        assert!(
            matches!(on_top, Some(flux_drawlist::Item::Rect { .. })),
            "{on_top:?}"
        );
    }

    #[test]
    fn words_too_long_keep_their_end_and_the_caret_in_view_while_typing() {
        let given = given();
        let long = "abcdefghijklmnopqrstuvwxyz0123";
        let list = drawn(&holding(long, 0), true, &given);
        // 24 characters are 156 points, of the 160 beside the caret's room.
        assert_eq!(said(&list), [("ghijklmnopqrstuvwxyz0123", 28.0)]);
        let caret = list.rects().next().map(|(rect, _)| rect.right());
        assert_eq!(caret, Some(186.5));
        assert!(caret <= Some(BOUNDS.right()));
    }

    #[test]
    fn words_after_the_caret_are_cut_where_the_field_ends() {
        let long = "abcdefghijklmnopqrstuvwxyz0123";
        let list = drawn(&holding(long, 28), true, &given());
        // From 41, 23 characters are 149.5 points of the 150 left.
        assert_eq!(
            said(&list),
            [("ab", 28.0), ("cdefghijklmnopqrstuvwxy", 41.0)]
        );
    }

    #[test]
    fn at_rest_words_too_long_are_cut_where_the_field_ends() {
        let long = "abcdefghijklmnopqrstuvwxyz0123";
        let list = drawn(&holding(long, 0), false, &given());
        assert_eq!(said(&list), [("abcdefghijklmnopqrstuvwxy", 28.0)]);
    }

    #[test]
    fn a_cut_never_splits_a_character_of_several_bytes() {
        assert_eq!(tail("日本語", 13.0, &HalfItsSize), "本語");
        assert_eq!(head("日本語", 13.0, &HalfItsSize), "日本");
        assert_eq!(tail("日本語", 0.0, &HalfItsSize), "");
        assert_eq!(head("日本語", 0.0, &HalfItsSize), "");
        assert_eq!(tail("日本語", 100.0, &HalfItsSize), "日本語");
        assert_eq!(head("日本語", 100.0, &HalfItsSize), "日本語");
    }

    #[test]
    fn a_field_with_no_room_for_words_draws_none_and_does_not_fail() {
        let mut field = holding("flux", 0);
        assert!(field.focus());
        let mut list = DrawList::new();
        field.draw(
            Rect::new(8.0, 34.0, 10.0, 34.0),
            given().context(None),
            &mut list,
        );
        assert_eq!(list.texts().count(), 0);
    }

    #[test]
    fn a_point_on_it_is_its_hit_icon_and_all_and_a_point_off_it_is_none() {
        let field = EMPTY;
        let hit = |x, y| field.hit(BOUNDS, given().context(None), Point::new(x, y));
        assert_eq!(hit(12.0, 51.0), Some(HIT), "on its icon");
        assert_eq!(hit(100.0, 36.0), Some(HIT), "over its words");
        assert_eq!(hit(4.0, 51.0), None);
        assert_eq!(hit(192.0, 51.0), None);
    }
}
