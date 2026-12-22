use flux_color::Color;
use flux_drawlist::{DrawList, Text};
use flux_font::{Face, Font, Weight};
use flux_math::{Point, Rect};

use super::TextField;
use crate::constants::{
    CARET_GAP, CARET_PER_TEXT, CARET_ROOM, CARET_WIDTH, FIELD_GAP, ICON_SIZE, TEXT_SIZE,
};
use crate::fit;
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
    let before = fit::tail(field.before_caret(), FONT, room, context.text);
    write(list, before, words.origin, ui.input_text);
    let caret = words.origin.x + context.text.width(before, FONT);
    let (after, color) = if field.text().is_empty() {
        (field.placeholder, ui.input_dim)
    } else {
        (field.after_caret(), ui.input_text)
    };
    let after = fit::head(after, FONT, words.right() - caret, context.text);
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
    let said = fit::head(said, FONT, words.size.width, context.text);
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
