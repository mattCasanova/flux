use flux_drawlist::DrawList;
use flux_font::{Font, Measure, Weight};
use flux_keys::{Action, Chord, Keymap};
use flux_math::{Point, Rect};

use super::flow::{Line, Section, flow};
use crate::card::{self, Ink, line};
use crate::constants::{
    CARD_MARGIN, MENU_RADIUS, SHEET_BOX_HEADING, SHEET_BOX_KEYS, SHEET_COLUMN_GAP, SHEET_ENDS,
    SHEET_KEYS_GAP, SHEET_LEAST_COLUMN, SHEET_MOST_COLUMNS, SHEET_NO_KEY, SHEET_PADDING, SHEET_ROW,
    SHEET_RUNS_BY_NAME, SHEET_TITLE, SHEET_TITLE_ROW, SHEET_TITLE_SIZE, TEXT_SIZE,
};
use crate::fit;
use crate::hit::{Hit, MenuHit};
use crate::menu::number;
use crate::view::{Context, View};

const TITLE: Font = Font::ui(SHEET_TITLE_SIZE, Weight::Semibold);
const HEADING: Font = Font::ui(TEXT_SIZE, Weight::Semibold);
const SAYS: Font = Font::ui(TEXT_SIZE, Weight::Regular);

// Every action with the keys that run it now, group by group, and then the
// keys of a pane's box, which are no chord's: the old Flux's sheet. It holds
// nothing: the keymap says it all.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sheet;

struct Layout<'a> {
    card: Rect,
    columns: Vec<Vec<Line<'a>>>,
    column: f32,
}

fn sections(keymap: &Keymap) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for action in Action::ALL {
        let heading = action.info().category.label();
        let keys = keymap
            .chord_for(*action)
            .map_or_else(|| SHEET_NO_KEY.to_owned(), Chord::to_label);
        let row = (action.label(), keys);
        match sections.last_mut() {
            Some(last) if last.heading == heading => last.rows.push(row),
            Some(_) | None => sections.push(Section {
                heading,
                rows: vec![row],
            }),
        }
    }
    sections.push(Section {
        heading: SHEET_BOX_HEADING,
        rows: SHEET_BOX_KEYS
            .iter()
            .map(|(does, keys)| (*does, (*keys).to_owned()))
            .collect(),
    });
    sections
}

fn foot(keymap: &Keymap) -> String {
    let by_name = keymap
        .chord_for(Action::CommandPalette)
        .map(|chord| format!("{}{SHEET_RUNS_BY_NAME}", chord.to_label()));
    by_name.map_or_else(
        || SHEET_ENDS.to_owned(),
        |by_name| format!("{SHEET_ENDS} \u{b7} {by_name}"),
    )
}

impl Sheet {
    // As wide as its widest row asks, in the fewest columns that fit the room
    // from top to bottom; else in the most that fit it from side to side, and
    // what is past its foot is not shown.
    fn layout<'a>(
        sections: &'a [Section],
        foot: &str,
        room: Rect,
        text: &dyn Measure,
    ) -> Layout<'a> {
        let rows = sections.iter().flat_map(|section| &section.rows);
        let widest = rows
            .map(|(does, keys)| text.width(does, SAYS) + SHEET_KEYS_GAP + text.width(keys, SAYS))
            .fold(SHEET_LEAST_COLUMN, f32::max)
            .ceil();
        let around = 2.0 * (SHEET_PADDING + CARD_MARGIN);
        let wide = |columns: usize| {
            let gaps = number(columns.saturating_sub(1)) * SHEET_COLUMN_GAP;
            (number(columns) * widest + gaps).max(text.width(foot, SAYS).ceil())
        };
        let tall = |flowed: &[Vec<Line<'_>>]| {
            let longest = flowed.iter().map(Vec::len).max().unwrap_or(0);
            SHEET_TITLE_ROW + number(longest + 2) * SHEET_ROW
        };
        let fits_across = |columns: &usize| wide(*columns) + around <= room.size.width;
        let fits = |columns: &usize| {
            fits_across(columns) && tall(&flow(sections, *columns)) + around <= room.size.height
        };
        let columns = (2..=SHEET_MOST_COLUMNS)
            .find(fits)
            .or_else(|| (1..=SHEET_MOST_COLUMNS).rev().find(fits_across))
            .unwrap_or(1);
        let flowed = flow(sections, columns);
        let most = (room.size.width - 2.0 * CARD_MARGIN).max(0.0);
        let width = (wide(flowed.len()) + 2.0 * SHEET_PADDING).min(most);
        let height = (tall(&flowed) + 2.0 * SHEET_PADDING)
            .min((room.size.height - 2.0 * CARD_MARGIN).max(0.0));
        let card = Rect::new(
            (room.origin.x + (room.size.width - width) / 2.0).floor(),
            (room.origin.y + (room.size.height - height) / 2.0).floor(),
            width,
            height,
        );
        Layout {
            card,
            columns: flowed,
            column: widest,
        }
    }
}

// A line's place in the card, so far down inside it and no wider than `most`.
// None where it would be past the card's foot or its right edge.
fn row(card: Rect, (left, down): (f32, f32), tall: f32, most: f32) -> Option<Rect> {
    let top = card.origin.y + SHEET_PADDING + down;
    let room = (card.right() - SHEET_PADDING - left).min(most);
    let is_inside = top + tall <= card.bottom() - SHEET_PADDING;
    (is_inside && room > 0.0).then(|| Rect::new(left, top, room, tall))
}

fn draw_line(of: Line<'_>, place: Rect, context: Context<'_>, list: &mut DrawList) {
    let (ui, text) = (&context.theme.ui, context.text);
    match of {
        Line::Blank => {}
        Line::Heading(heading) => {
            if let Some(said) = fit::cut(heading, HEADING, place.size.width, text) {
                list.text(line(
                    said,
                    place.origin.x,
                    place,
                    Ink(HEADING, ui.accent),
                    text,
                ));
            }
        }
        Line::Row(does, keys) => {
            let keys_wide = text.width(keys, SAYS);
            let room = place.size.width - keys_wide - SHEET_KEYS_GAP;
            if let Some(said) = fit::cut(does, SAYS, room, text) {
                let ink = Ink(SAYS, ui.input_text);
                list.text(line(said, place.origin.x, place, ink, text));
            }
            if keys_wide <= place.size.width {
                let left = place.right() - keys_wide;
                let ink = Ink(SAYS, ui.input_dim);
                list.text(line(keys.to_owned(), left, place, ink, text));
            }
        }
    }
}

impl View for Sheet {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let (ui, text) = (&context.theme.ui, context.text);
        let (sections, foot) = (sections(context.keymap), foot(context.keymap));
        let layout = Self::layout(&sections, &foot, bounds, text);
        card::shadow(layout.card, MENU_RADIUS, list);
        card::ground(layout.card, MENU_RADIUS, ui, list);
        let left = layout.card.origin.x + SHEET_PADDING;
        let across = layout.card.size.width - 2.0 * SHEET_PADDING;
        if let Some(place) = row(layout.card, (left, 0.0), SHEET_TITLE_ROW, across) {
            let ink = Ink(TITLE, ui.input_text);
            list.text(line(SHEET_TITLE.to_owned(), left, place, ink, text));
        }
        // The foot is the card's last line whatever room there is, as it says
        // how to close it, and the rows keep clear of it.
        let inside = layout.card.size.height - 2.0 * SHEET_PADDING;
        let foot_down = inside - SHEET_ROW;
        let above = Rect::new(
            layout.card.origin.x,
            layout.card.origin.y,
            layout.card.size.width,
            (foot_down + 2.0 * SHEET_PADDING).max(0.0),
        );
        for (nth, column) in layout.columns.iter().enumerate() {
            let column_left = left + number(nth) * (layout.column + SHEET_COLUMN_GAP);
            for (down, of) in column.iter().enumerate() {
                let down = SHEET_TITLE_ROW + number(down) * SHEET_ROW;
                if let Some(place) = row(above, (column_left, down), SHEET_ROW, layout.column) {
                    draw_line(*of, place, context, list);
                }
            }
        }
        let said = fit::cut(&foot, SAYS, across, text);
        let place = row(layout.card, (left, foot_down), SHEET_ROW, across);
        if let Some((place, said)) = place.zip(said) {
            list.text(line(said, left, place, Ink(SAYS, ui.input_dim), text));
        }
    }

    // All of it is its own, and none of it is to pick.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        let (sections, foot) = (sections(context.keymap), foot(context.keymap));
        let layout = Self::layout(&sections, &foot, bounds, context.text);
        layout
            .card
            .contains(at)
            .then_some(Hit::Menu(MenuHit::Ground))
    }
}
