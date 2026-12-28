use flux_drawlist::DrawList;
use flux_font::{Font, Measure};
use flux_math::num::floor_u16;
use flux_math::{Point, Rect};

use super::columns::Columns;
use super::detail::{Beside, DetailCard};
use super::kind::SAYS;
use super::parted::parted;
use super::search::search_line;
use super::{MenuKind, MenuRow, MenuSearch, OpenMenu};
use crate::card::{self, Ink, line, middle};
use crate::constants::{
    CARD_MARGIN, MENU_BAR_INSET, MENU_BAR_LEAST, MENU_BAR_WIDTH, MENU_ICON, MENU_ICON_GAP,
    MENU_LABEL_GAP, MENU_MOST_ROWS, MENU_PADDING, MENU_PART_GAP, MENU_RADIUS, MENU_ROW_HEIGHT,
    MENU_ROW_PADDING, MENU_ROW_RADIUS, MENU_ROWS_ENOUGH, OF_A_THING_MOST, SEARCHED_WIDTH,
    TITLED_LINES, TITLED_MOST_ROWS,
};
use crate::fit;
use crate::hit::{Hit, MenuHit};
use crate::one_line::in_a_line;
use crate::view::{Context, View};

// A menu over whatever is there, clear of what it is for: `anchor`, whose left
// edge it starts at, or, with a title, the pane's. It keeps to its pane from side to side, and above or below
// the anchor there too where the pane has room for a list; else it goes on over
// the panes beside, whose room is its bounds. The old Flux's look and its
// rules, less its shadow, as the renderer draws none, and the card beside it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MenuView<'a> {
    pub(crate) open: OpenMenu<'a>,
    pub(crate) anchor: Rect,
    pub(crate) pane: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Above,
    Below,
}

// Every place in it, for a draw and a hit alike.
struct Layout<'a> {
    card: Rect,
    side: Side,
    // By its number, in order.
    rows: Vec<(usize, Rect, MenuRow)>,
    // The lines between two parts of them.
    parts: Vec<Rect>,
    columns: Columns,
    // Its title, over the rows, and what is said under them.
    title: Option<(String, Rect)>,
    // What the rows are searched for, on the title's line.
    search: Option<MenuSearch<'a>>,
    foot: Option<(String, Rect)>,
}

impl<'a> MenuView<'a> {
    // The most rows, and the lines that are there whatever rows there are.
    const fn most_and_lines(self) -> (usize, usize) {
        match self.open.kind {
            MenuKind::Names | MenuKind::Hung | MenuKind::OfAThing => (MENU_MOST_ROWS, 0),
            MenuKind::Titled { .. } | MenuKind::Choices { .. } | MenuKind::Searched { .. } => {
                (TITLED_MOST_ROWS, TITLED_LINES)
            }
        }
    }

    // How many rows there is room for, on the side with a list's worth. None
    // where there is none for one. It turns on no row, so the menu stays on its
    // side as the list grows shorter.
    fn room(self, bounds: Rect) -> Option<(Side, usize)> {
        let (_, lines) = self.most_and_lines();
        let between = number(self.parts_after(0..self.open.rows.count())) * MENU_PART_GAP;
        let of = |within: Rect| {
            let rows = |room: f32| rows_in(room - between).saturating_sub(lines);
            let above = rows(self.anchor.origin.y - within.origin.y);
            let below = rows(within.bottom() - self.anchor.bottom());
            let first = match self.open.kind {
                MenuKind::Names | MenuKind::Titled { .. } => (Side::Above, above),
                MenuKind::Hung
                | MenuKind::OfAThing
                | MenuKind::Searched { .. }
                | MenuKind::Choices { .. } => (Side::Below, below),
            };
            let other = match first.0 {
                Side::Above => (Side::Below, below),
                Side::Below => (Side::Above, above),
            };
            if first.1 >= MENU_ROWS_ENOUGH || first.1 >= other.1 {
                first
            } else {
                other
            }
        };
        let (in_pane, over_others) = (of(self.pane), of(bounds));
        let found = if in_pane.1 < 2 && over_others.1 > in_pane.1 {
            over_others
        } else {
            in_pane
        };
        (found.1 > 0).then_some(found)
    }

    // And whether a line under them says how many there are. That takes the
    // place of a row where there is no room for both, but of the only one.
    pub(crate) fn rows_in_view(self, bounds: Rect) -> Option<(usize, bool)> {
        let (_, fit) = self.room(bounds)?;
        let count = self.open.rows.count();
        let (most, _) = self.most_and_lines();
        let rows = count.min(most).min(fit);
        Some(match rows {
            _ if self.open.kind.lines().is_some() => (rows, false),
            0 => return None,
            all if all == count => (all, false),
            one @ 1 => (one, false),
            some if fit > some => (some, true),
            some => (some - 1, true),
        })
    }

    fn layout(self, bounds: Rect, text: &dyn Measure) -> Option<Layout<'a>> {
        let (side, _) = self.room(bounds)?;
        let (in_view, is_counted) = self.rows_in_view(bounds)?;
        let count = self.open.rows.count();
        let top = self.open.menu.top.min(count - in_view);
        let rows: Vec<(usize, MenuRow)> = (top..top + in_view)
            .filter_map(|index| Some((index, self.open.rows.row(index)?)))
            .collect();
        let most = self.pane.size.width - 2.0 * CARD_MARGIN;
        let columns = self.columns(&rows, most, text)?;
        let (_, around) = self.most_and_lines();
        let lines = in_view + usize::from(is_counted) + around;
        let over = self.parts_over(top, in_view);
        let between = over.last().copied().unwrap_or_default();
        let tall =
            number(lines) * MENU_ROW_HEIGHT + 2.0 * MENU_PADDING + number(between) * MENU_PART_GAP;
        let up = match side {
            Side::Above => self.anchor.origin.y - CARD_MARGIN - tall,
            Side::Below => self.anchor.bottom() + CARD_MARGIN,
        };
        let left = self.left(columns.width);
        // On whole points, so that its parts land on the same pixels.
        let card = Rect::new(left.round(), up.round(), columns.width, tall);
        let line_under = |nth: usize, parts: usize| {
            let down = MENU_PADDING + number(nth) * MENU_ROW_HEIGHT + number(parts) * MENU_PART_GAP;
            Rect::new(
                card.origin.x + MENU_PADDING,
                card.origin.y + down,
                card.size.width - 2.0 * MENU_PADDING,
                MENU_ROW_HEIGHT,
            )
        };
        let (title, search, foot) = match self.open.kind.lines() {
            Some((title, keys, search)) => {
                let title = self.counted(title, in_view);
                let keys = (keys.to_owned(), line_under(in_view + 1, between));
                (Some((title, line_under(0, 0))), search, Some(keys))
            }
            None if is_counted => {
                let its = format!("{} of {count}", self.open.menu.chosen + 1);
                (None, None, Some((its, line_under(in_view, between))))
            }
            None => (None, None, None),
        };
        let first = usize::from(title.is_some());
        let rows: Vec<(usize, Rect, MenuRow)> = rows
            .into_iter()
            .zip(&over)
            .enumerate()
            .map(|(nth, ((index, row), parts))| (index, line_under(first + nth, *parts), row))
            .collect();
        Some(Layout {
            card,
            side,
            parts: self.lines_between(&rows),
            rows,
            columns,
            title,
            search,
            foot,
        })
    }

    fn columns(self, rows: &[(usize, MenuRow)], most: f32, text: &dyn Measure) -> Option<Columns> {
        let (widest_face, _) = self.open.kind.faces();
        match self.open.kind {
            MenuKind::Names => Columns::of(rows, most, widest_face, text),
            MenuKind::OfAThing => Columns::of(rows, most.min(OF_A_THING_MOST), widest_face, text),
            // No narrower than what it hangs from.
            MenuKind::Hung => {
                let columns = Columns::of(rows, most, widest_face, text)?;
                Some(Columns {
                    width: columns.width.max(self.anchor.size.width.min(most)),
                    ..columns
                })
            }
            // As wide with any rows, or what is typed would move it.
            MenuKind::Searched { .. } => {
                let wide = self.anchor.size.width.max(SEARCHED_WIDTH).min(most);
                Columns::across(rows, wide, text)
            }
            MenuKind::Titled { .. } | MenuKind::Choices { .. } => Columns::across(rows, most, text),
        }
    }

    // Where a card so wide starts, kept to its pane.
    fn left(self, width: f32) -> f32 {
        let starts = match self.open.kind {
            MenuKind::Names
            | MenuKind::Titled { .. }
            | MenuKind::Choices { .. }
            | MenuKind::OfAThing => self.anchor.origin.x,
            // Its right edge is its control's, which is at its row's end.
            MenuKind::Hung | MenuKind::Searched { .. } => self.anchor.right() - width,
        };
        card::kept_in(starts, width, self.pane)
    }

    // What is said of the row chosen, beside the menu as it is laid out.
    fn beside(
        self,
        layout: &Layout<'_>,
        bounds: Rect,
        text: &dyn Measure,
    ) -> Option<DetailCard<'a>> {
        let chosen = self.open.menu.chosen;
        let row = layout.rows.iter().find(|(index, _, _)| *index == chosen);
        let beside = Beside {
            menu: layout.card,
            row: row.map(|(_, place, _)| *place),
            side: layout.side,
        };
        DetailCard::place(self.open.detail?, beside, bounds, text)
    }

    // Where the rows in view are among them all, down the card's right edge.
    // None where all are in view.
    fn bar(self, layout: &Layout<'_>) -> Option<Rect> {
        let ((first, top, _), (_, bottom, _)) = (layout.rows.first()?, layout.rows.last()?);
        let (count, in_view) = (self.open.rows.count(), layout.rows.len());
        let hidden = count.checked_sub(in_view).filter(|hidden| *hidden > 0)?;
        let track = bottom.bottom() - top.origin.y;
        let tall = (track * number(in_view) / number(count)).max(MENU_BAR_LEAST);
        let down = (track - tall).max(0.0) * number(*first) / number(hidden);
        let left = layout.card.right() - MENU_BAR_INSET - MENU_BAR_WIDTH;
        Some(Rect::new(
            left,
            (top.origin.y + down).round(),
            MENU_BAR_WIDTH,
            tall.round(),
        ))
    }

    // Where not all are in view, which of them the chosen one is. Of the
    // commands run before that is how far up from the last: the newest is the
    // first.
    fn counted(self, title: &str, in_view: usize) -> String {
        let count = self.open.rows.count();
        if count <= in_view {
            return title.to_owned();
        }
        let nth = match self.open.kind {
            MenuKind::Choices { .. } | MenuKind::Searched { .. } => self.open.menu.chosen + 1,
            MenuKind::Names | MenuKind::Titled { .. } | MenuKind::Hung | MenuKind::OfAThing => {
                count.saturating_sub(self.open.menu.chosen)
            }
        };
        if title.is_empty() {
            return format!("{nth} of {count}");
        }
        format!("{title} \u{b7} {nth} of {count}")
    }
}

// Of so tall a room, less the card's own.
fn rows_in(room: f32) -> usize {
    let rows = (room - 2.0 * (MENU_PADDING + CARD_MARGIN)) / MENU_ROW_HEIGHT;
    floor_u16(rows).into()
}

// Never more than a menu's rows, or a name's cells.
pub(crate) fn number(count: usize) -> f32 {
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

impl View for MenuView<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let Some(layout) = self.layout(bounds, context.text) else {
            return;
        };
        let ui = &context.theme.ui;
        let detail = self.beside(&layout, bounds, context.text);
        card::shadow(layout.card, MENU_RADIUS, list);
        if let Some(detail) = &detail {
            card::shadow(detail.frame, MENU_RADIUS, list);
        }
        card::ground(layout.card, MENU_RADIUS, ui, list);
        if let Some(bar) = self.bar(&layout) {
            list.rounded(bar, MENU_BAR_WIDTH / 2.0, ui.divider);
        }
        match (layout.title, layout.search) {
            (Some(title), Some(search)) => search_line(search, title, context, list),
            (Some(title), None) => say(title, context, list),
            (None, _) => {}
        }
        for part in &layout.parts {
            list.rect(*part, ui.divider);
        }
        // One row is marked: the pointer chooses the row it moves onto.
        for (index, place, row) in &layout.rows {
            let is_chosen = *index == self.open.menu.chosen;
            if is_chosen {
                list.rounded(*place, MENU_ROW_RADIUS, ui.popup_selected_bg);
            }
            let faces = self.open.kind.faces();
            draw_row(
                (row, &layout.columns, faces),
                *place,
                is_chosen,
                context,
                list,
            );
        }
        if let Some(foot) = layout.foot {
            say(foot, context, list);
        }
        if let Some(detail) = detail {
            detail.draw(context, list);
        }
    }

    // All of it is its own, and the card beside it, so a press on its edge is
    // no press on a pane.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        let layout = self.layout(bounds, context.text)?;
        let row = layout.rows.iter().find(|(_, place, _)| place.contains(at));
        if let Some((index, _, _)) = row {
            return Some(Hit::Menu(MenuHit::Row(*index)));
        }
        let detail = self.beside(&layout, bounds, context.text);
        let is_its_own =
            layout.card.contains(at) || detail.is_some_and(|detail| detail.frame.contains(at));
        is_its_own.then_some(Hit::Menu(MenuHit::Ground))
    }
}

// A line of its own words.
fn say((said, place): (String, Rect), context: Context<'_>, list: &mut DrawList) {
    let left = place.origin.x + MENU_ROW_PADDING;
    let room = place.size.width - 2.0 * MENU_ROW_PADDING;
    let ink = Ink(SAYS, context.theme.ui.input_dim);
    if let Some(said) = fit::cut(&said, SAYS, room, context.text) {
        list.text(line(said, left, place, ink, context.text));
    }
}

// On the row chosen all is in the one color made to be read there. A name is
// cut here and not as it is laid out, as a hit needs none.
fn draw_row(
    (row, columns, (typed_face, face)): (&MenuRow, &Columns, (Font, Font)),
    place: Rect,
    is_chosen: bool,
    context: Context<'_>,
    list: &mut DrawList,
) {
    let (ui, text) = (&context.theme.ui, context.text);
    let (ink, dim) = if is_chosen {
        (ui.popup_selected_text, ui.popup_selected_text)
    } else {
        (row.tone.color(ui), ui.input_dim)
    };
    let mut left = place.origin.x + MENU_ROW_PADDING;
    if columns.has_icons {
        let icon = Rect::new(left, middle(place, MENU_ICON), MENU_ICON, MENU_ICON);
        if let Some(drawn) = row.icon {
            list.icon(drawn, icon, ink);
        }
        left = icon.right() + MENU_ICON_GAP;
    }
    let name = fit::cut(&in_a_line(&row.name), face, columns.name, text).unwrap_or_default();
    let (typed, rest) = parted(&name, row.typed);
    for (part, font) in [(typed, typed_face), (rest, face)] {
        if !part.is_empty() {
            list.text(line(part.to_owned(), left, place, Ink(font, ink), text));
            left += text.width(part, font);
        }
    }
    if columns.has_labels && !row.says.is_empty() {
        let left = if columns.labels_are_at_the_right {
            place.right() - MENU_ROW_PADDING - text.width(&row.says, SAYS)
        } else {
            left + MENU_LABEL_GAP
        };
        let says = row.says.clone().into_owned();
        list.text(line(says, left, place, Ink(SAYS, dim), text));
    }
}
