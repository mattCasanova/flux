use flux_color::Color;
use flux_drawlist::{DrawList, Text};
use flux_font::{Font, Measure, Weight};
use flux_math::{Point, Rect};

use super::TextField;
use crate::constants::{
    CARET_GAP, CARET_PER_TEXT, CARET_ROOM, CARET_WIDTH, COMPOSING_LINE, COMPOSING_MARKED_LINE,
    FIELD_GAP, ICON_SIZE, TEXT_SIZE,
};
use crate::fit;
use crate::hit::Hit;
use crate::view::{Context, View};

// How a text field is drawn: its icon, then its words, or its
// placeholder while there are none, and its caret only while it has
// the keys. It has no box of its own: what it is drawn on is its
// background.
const FONT: Font = Font::ui(TEXT_SIZE, Weight::Regular);

// The line as it is laid out while the field has the keys, for the
// draw and for whoever asks where the caret is.
struct Line {
    lead: String,
    // Where the caret is, or would be: the end of `lead`.
    caret: f32,
    rest: String,
    rest_color: Color,
    composing: Option<Span>,
}

// Where the text being composed lies along the line, as far as it
// is in view: from `start` to `end`, its marked part from `marked`
// to the caret's place.
#[derive(Clone, Copy)]
struct Span {
    start: f32,
    marked: f32,
    end: f32,
    caret: bool,
}

// The old Flux's field: while typing, the words before the caret
// keep their end in view, and those after it are cut where the
// field ends. (The two are shaped apart, so a pair of letters that
// kern may move a pixel as the caret passes between them.) Text
// being composed lies at the caret, and the place kept in view is
// the end of its marked part: the input method's own caret.
fn line(field: &TextField, words: Rect, context: Context<'_>) -> Line {
    let ui = &context.theme.ui;
    let width = |text: &str| context.text.width(text, FONT);
    let parts = field.line.composing();
    let (lead, rest, rest_color) = match parts {
        Some(parts) => (
            [
                field.line.typed().before_caret(),
                &parts.before,
                &parts.marked,
            ]
            .concat(),
            [&parts.after, field.line.typed().after_caret()].concat(),
            ui.input_text,
        ),
        None if field.text().is_empty() => {
            (String::new(), field.placeholder.to_owned(), ui.input_dim)
        }
        None => (
            field.line.typed().before_caret().to_owned(),
            field.line.typed().after_caret().to_owned(),
            ui.input_text,
        ),
    };
    let room = (words.size.width - CARET_ROOM).max(0.0);
    let lead = fit::tail(&lead, FONT, room, context.text).to_owned();
    let caret = words.origin.x + width(&lead);
    let rest = fit::head(&rest, FONT, words.right() - caret, context.text).to_owned();
    let composing = parts.map(|parts| {
        let marked = (caret - width(&parts.marked)).max(words.origin.x);
        Span {
            start: (marked - width(&parts.before)).max(words.origin.x),
            marked,
            end: caret + width(&parts.after).min(width(&rest)),
            caret: parts.caret,
        }
    });
    Line {
        lead,
        caret,
        rest,
        rest_color,
        composing,
    }
}

fn draw_typing(field: &TextField, words: Rect, context: Context<'_>, list: &mut DrawList) {
    let line = line(field, words, context);
    if let Some(selected) = selected(field, words, line.caret, context) {
        list.rect(selected, context.theme.ui.selection);
    }
    write(list, &line.lead, words.origin, context.theme.ui.input_text);
    let after = Point::new(line.caret, words.origin.y);
    write(list, &line.rest, after, line.rest_color);
    if let Some(span) = line.composing {
        let color = context.theme.ui.input_text;
        list.rect(under(words, span.start, span.end, COMPOSING_LINE), color);
        if span.marked < line.caret {
            let marked = under(words, span.marked, line.caret, COMPOSING_MARKED_LINE);
            list.rect(marked, color);
        }
    }
    if line.composing.is_none_or(|span| span.caret) {
        list.rect(caret_rect(words, line.caret), context.theme.cursor);
    }
}

// Behind the words selected, as far as they are in view. The caret is at one
// end of them.
fn selected(field: &TextField, words: Rect, caret: f32, context: Context<'_>) -> Option<Rect> {
    let range = field.line.typed().selection()?;
    let text = field.line.typed().selected_text()?;
    let wide = context.text.width(text, FONT);
    let is_before = range.end == field.line.typed().before_caret().len();
    let (left, right) = if is_before {
        (caret - wide, caret)
    } else {
        (caret, caret + wide)
    };
    let left = left.max(words.origin.x);
    let right = right.min(words.right());
    let height = words.size.height;
    Some(Rect::new(left, words.origin.y, right - left, height))
}

fn caret_rect(words: Rect, at: f32) -> Rect {
    let height = (TEXT_SIZE * CARET_PER_TEXT).round();
    Rect::new(
        at + CARET_GAP,
        words.origin.y + (words.size.height - height) / 2.0,
        CARET_WIDTH,
        height,
    )
}

// A line this thick at the foot of the words' box, from `start` to
// `end`.
fn under(words: Rect, start: f32, end: f32, thick: f32) -> Rect {
    Rect::new(start, words.bottom() - thick, end - start, thick)
}

// The text being composed, as tall as the caret; else the caret.
pub(super) fn caret_area(field: &TextField, bounds: Rect, context: Context<'_>) -> Rect {
    let words = words_rect(field, bounds, context.text);
    let line = line(field, words, context);
    let caret = caret_rect(words, line.caret);
    line.composing.map_or(caret, |span| {
        Rect::new(
            span.start,
            caret.origin.y,
            span.end - span.start,
            caret.size.height,
        )
    })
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
        if let Some(icon) = self.icon {
            list.icon(icon, icon_rect(bounds), context.theme.ui.input_dim);
        }
        let words = words_rect(self, bounds, context.text);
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
fn words_rect(field: &TextField, bounds: Rect, text: &dyn Measure) -> Rect {
    let icon = field.icon.map_or(0.0, |_| ICON_SIZE + FIELD_GAP);
    let left = (bounds.origin.x + icon).min(bounds.right());
    let height = text.line_height(FONT);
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
