use flux_drawlist::DrawList;
use flux_font::{Font, Measure, Weight};
use flux_math::Rect;

use super::MenuDetail;
use super::draw::{Side, number};
use super::kind::NAME;
use crate::card::{self, Ink, line};
use crate::constants::{
    CARD_MARGIN, DETAIL_AWAY, DETAIL_FACT_ROW, DETAIL_GAP, DETAIL_LEAST_WIDTH, DETAIL_NAME_LINES,
    DETAIL_PADDING, DETAIL_TEXT_SIZE, DETAIL_WIDTH, MENU_PADDING, MENU_RADIUS, PATH_SLASH,
};
use crate::fit;
use crate::view::Context;

// A line of the name is as tall as one of Flux's own words that size, and
// not as a line of the terminal: how far apart those are is a setting, and
// would spread the card's lines with it.
const NAME_LINE: Font = Font::ui(NAME.size, Weight::Regular);
const FACT: Font = Font::ui(DETAIL_TEXT_SIZE, Weight::Regular);
const MODE: Font = Font {
    size: DETAIL_TEXT_SIZE,
    ..NAME
};

// Where a menu is, the row of it that is chosen where that is in view, and the
// side of what it is for that it is on.
#[derive(Clone, Copy)]
pub(super) struct Beside {
    pub(super) menu: Rect,
    pub(super) row: Option<Rect>,
    pub(super) side: Side,
}

// The old Flux's card beside the menu: the name of the row chosen, and under
// it what that is. Right of the menu, or left of it where that side has more
// room, and level with its row.
pub(super) struct DetailCard<'a> {
    pub(super) frame: Rect,
    name: Vec<String>,
    gap: f32,
    detail: MenuDetail<'a>,
}

impl<'a> DetailCard<'a> {
    // None where there is nothing to say, or no room to say it in `bounds`.
    pub(super) fn place(
        detail: MenuDetail<'a>,
        beside: Beside,
        bounds: Rect,
        text: &dyn Measure,
    ) -> Option<Self> {
        let under = detail.facts.len() + usize::from(detail.mode.is_some());
        if detail.name.is_empty() && under == 0 {
            return None;
        }
        let (left, width) = across(beside.menu, bounds)?;
        let name = wrapped(detail.name, 2.0_f32.mul_add(-DETAIL_PADDING, width), text);
        let gap = if name.is_empty() || under == 0 {
            0.0
        } else {
            DETAIL_GAP
        };
        let names = number(name.len()) * text.line_height(NAME_LINE);
        let tall = 2.0 * DETAIL_PADDING + names + gap + number(under) * DETAIL_FACT_ROW;
        let top = down(beside, tall.round(), bounds)?;
        Some(Self {
            frame: Rect::new(left, top, width, tall.round()),
            name,
            gap,
            detail,
        })
    }

    pub(super) fn draw(&self, context: Context<'_>, list: &mut DrawList) {
        let (ui, text) = (&context.theme.ui, context.text);
        card::ground(self.frame, MENU_RADIUS, ui, list);
        let left = self.frame.origin.x + DETAIL_PADDING;
        let wide = 2.0_f32.mul_add(-DETAIL_PADDING, self.frame.size.width);
        let mut top = self.frame.origin.y + DETAIL_PADDING;
        let tall = text.line_height(NAME_LINE);
        for name in &self.name {
            let row = Rect::new(left, top, wide, tall);
            let ink = Ink(NAME, ui.input_text);
            list.text(line(name.clone(), left, row, ink, text));
            top += tall;
        }
        top += self.gap;
        let facts = self.detail.facts.iter().map(|fact| (fact.as_str(), FACT));
        let mode = self.detail.mode.map(|mode| (mode, MODE));
        for (said, font) in facts.chain(mode) {
            let row = Rect::new(left, top, wide, DETAIL_FACT_ROW);
            if let Some(said) = fit::cut(said, font, wide, text) {
                list.text(line(said, left, row, Ink(font, ui.input_dim), text));
            }
            top += DETAIL_FACT_ROW;
        }
    }
}

// Its left edge and how wide it is: as wide as it would be where a side has
// room for that, narrower where neither has, and none where neither has room
// for the least.
fn across(menu: Rect, bounds: Rect) -> Option<(f32, f32)> {
    let starts = menu.right() + DETAIL_AWAY;
    let right = bounds.right() - DETAIL_AWAY - starts;
    let left = menu.origin.x - DETAIL_AWAY - (bounds.origin.x + DETAIL_AWAY);
    let (left_edge, width) = if right >= DETAIL_WIDTH || right >= left {
        (starts, right.min(DETAIL_WIDTH))
    } else {
        let width = left.min(DETAIL_WIDTH);
        (menu.origin.x - DETAIL_AWAY - width, width)
    };
    (width >= DETAIL_LEAST_WIDTH).then(|| (left_edge.round(), width.round()))
}

// Its top. Beside a menu over what it is for, level with the row chosen and
// ending no lower than the menu does, as under that is the line being typed.
// Beside one under it, where the menu starts, whichever row is chosen. None
// where that leaves `bounds`.
fn down(beside: Beside, tall: f32, bounds: Rect) -> Option<f32> {
    let menu = beside.menu;
    match beside.side {
        Side::Above => {
            let level = beside
                .row
                .map_or(menu.origin.y, |row| row.origin.y - MENU_PADDING);
            let top = level.min(menu.bottom() - tall).round();
            (top >= bounds.origin.y + CARD_MARGIN).then_some(top)
        }
        Side::Below => {
            let ends = menu.origin.y + tall;
            (ends <= bounds.bottom() - CARD_MARGIN).then_some(menu.origin.y)
        }
    }
}

// A name on a few lines, each as long as fits `room`. A line ends after a
// slash where it can; the last is cut with a mark where there is more.
fn wrapped(name: &str, room: f32, text: &dyn Measure) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest = name;
    while !rest.is_empty() {
        let is_the_last = lines.len() + 1 == DETAIL_NAME_LINES;
        if is_the_last || text.width(rest, NAME) <= room {
            lines.extend(fit::cut(rest, NAME, room, text));
            break;
        }
        let fits = fit::head(rest, NAME, room, text);
        if fits.is_empty() {
            break;
        }
        let ends = fits
            .rfind(PATH_SLASH)
            .map_or(fits.len(), |slash| slash + PATH_SLASH.len_utf8());
        let (first, after) = rest.split_at(ends);
        lines.push(first.to_owned());
        rest = after;
    }
    lines
}
