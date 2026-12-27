use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Outline, Text};
use flux_font::{Face, Font, Measure, Slant, Weight};
use flux_math::num::floor_u16;
use flux_math::{Point, Rect};
use flux_theme::UiColors;

use super::columns::Columns;
use super::parted::parted;
use super::{MenuKind, MenuRow, MenuSearch, MenuTone, OpenMenu};
use crate::constants::{
    CARET_GAP, CARET_PER_TEXT, CARET_ROOM, CARET_WIDTH, LINE, MENU_ICON, MENU_ICON_GAP,
    MENU_LABEL_GAP, MENU_MARGIN, MENU_MOST_ROWS, MENU_PADDING, MENU_RADIUS, MENU_ROW_HEIGHT,
    MENU_ROW_PADDING, MENU_ROW_RADIUS, MENU_ROWS_ENOUGH, TEXT_SIZE, TITLED_LINES, TITLED_MOST_ROWS,
};
use crate::fit;
use crate::hit::{Hit, MenuHit};
use crate::one_line::in_a_line;
use crate::view::{Context, View};

// A name is what will be typed, so it is in the terminal's face.
const NAME: Font = Font {
    face: Face::Mono,
    size: TEXT_SIZE,
    weight: Weight::Regular,
    slant: Slant::Upright,
};
const TYPED: Font = Font {
    weight: Weight::Bold,
    ..NAME
};
pub(super) const SAYS: Font = Font::ui(TEXT_SIZE, Weight::Regular);
// A thing to pick that is never typed is in the face of Flux's own words.
const CHOICE: Font = Font::ui(TEXT_SIZE, Weight::Regular);

impl MenuKind<'_> {
    // The faces of a row's name: of what of it was typed, and of the rest.
    const fn faces(self) -> (Font, Font) {
        match self {
            Self::Names | Self::Titled { .. } => (TYPED, NAME),
            Self::Hung => (CHOICE, CHOICE),
        }
    }
}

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
enum Side {
    Above,
    Below,
}

// Every place in it, for a draw and a hit alike.
struct Layout<'a> {
    card: Rect,
    // By its number, in order.
    rows: Vec<(usize, Rect, MenuRow)>,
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
            MenuKind::Names | MenuKind::Hung => (MENU_MOST_ROWS, 0),
            MenuKind::Titled { .. } => (TITLED_MOST_ROWS, TITLED_LINES),
        }
    }

    // How many rows there is room for, on the side with a list's worth. None
    // where there is none for one. It turns on no row, so the menu stays on its
    // side as the list grows shorter.
    fn room(self, bounds: Rect) -> Option<(Side, usize)> {
        let (_, lines) = self.most_and_lines();
        let of = |within: Rect| {
            let rows = |room: f32| rows_in(room).saturating_sub(lines);
            let above = rows(self.anchor.origin.y - within.origin.y);
            let below = rows(within.bottom() - self.anchor.bottom());
            let first = match self.open.kind {
                MenuKind::Names | MenuKind::Titled { .. } => (Side::Above, above),
                MenuKind::Hung => (Side::Below, below),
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
            _ if matches!(self.open.kind, MenuKind::Titled { .. }) => (rows, false),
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
        let most = self.pane.size.width - 2.0 * MENU_MARGIN;
        let columns = self.columns(&rows, most, text)?;
        let (_, around) = self.most_and_lines();
        let lines = in_view + usize::from(is_counted) + around;
        let tall = number(lines) * MENU_ROW_HEIGHT + 2.0 * MENU_PADDING;
        let up = match side {
            Side::Above => self.anchor.origin.y - MENU_MARGIN - tall,
            Side::Below => self.anchor.bottom() + MENU_MARGIN,
        };
        let left = self.left(columns.width);
        // On whole points, so that its parts land on the same pixels.
        let card = Rect::new(left.round(), up.round(), columns.width, tall);
        let line = |nth: usize| {
            let down = MENU_PADDING + number(nth) * MENU_ROW_HEIGHT;
            Rect::new(
                card.origin.x + MENU_PADDING,
                card.origin.y + down,
                card.size.width - 2.0 * MENU_PADDING,
                MENU_ROW_HEIGHT,
            )
        };
        let (title, search, foot) = match self.open.kind {
            MenuKind::Names | MenuKind::Hung if is_counted => {
                let its = format!("{} of {count}", self.open.menu.chosen + 1);
                (None, None, Some((its, line(in_view))))
            }
            MenuKind::Names | MenuKind::Hung => (None, None, None),
            MenuKind::Titled {
                title,
                keys,
                search,
            } => {
                let title = self.counted(title, in_view);
                let keys = (keys.to_owned(), line(in_view + 1));
                (Some((title, line(0))), search, Some(keys))
            }
        };
        let first = usize::from(title.is_some());
        let rows = rows.into_iter().enumerate();
        Some(Layout {
            card,
            rows: rows
                .map(|(nth, (index, row))| (index, line(first + nth), row))
                .collect(),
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
            // No narrower than what it hangs from.
            MenuKind::Hung => {
                let columns = Columns::of(rows, most, widest_face, text)?;
                Some(Columns {
                    width: columns.width.max(self.anchor.size.width.min(most)),
                    ..columns
                })
            }
            MenuKind::Titled { .. } => Columns::across(rows, most, text),
        }
    }

    // Where a card so wide starts, kept to its pane.
    fn left(self, width: f32) -> f32 {
        let starts = match self.open.kind {
            MenuKind::Names | MenuKind::Titled { .. } => self.anchor.origin.x,
            // Its right edge is its control's, which is at its row's end.
            MenuKind::Hung => self.anchor.right() - width,
        };
        let last = self.pane.right() - MENU_MARGIN - width;
        starts.min(last).max(self.pane.origin.x + MENU_MARGIN)
    }

    // Where not all are in view, how far up from the last the chosen one is: the
    // newest of the commands run before is the first.
    fn counted(self, title: &str, in_view: usize) -> String {
        let count = self.open.rows.count();
        if count <= in_view {
            return title.to_owned();
        }
        let nth = count.saturating_sub(self.open.menu.chosen);
        format!("{title} \u{b7} {nth} of {count}")
    }
}

// Of so tall a room, less the card's own.
fn rows_in(room: f32) -> usize {
    let rows = (room - 2.0 * (MENU_PADDING + MENU_MARGIN)) / MENU_ROW_HEIGHT;
    floor_u16(rows).into()
}

// Never more than a menu's rows, or a name's cells.
pub(super) fn number(count: usize) -> f32 {
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

impl MenuTone {
    const fn color(self, ui: &UiColors) -> Color {
        match self {
            Self::Plain => ui.popup_file,
            Self::Folder => ui.popup_directory,
            Self::Link => ui.popup_symlink,
            Self::Current => ui.accent,
        }
    }
}

fn middle(row: Rect, tall: f32) -> f32 {
    row.origin.y + (row.size.height - tall) / 2.0
}

#[derive(Clone, Copy)]
struct Ink(Font, Color);

fn line(content: String, left: f32, row: Rect, Ink(font, color): Ink, text: &dyn Measure) -> Text {
    Text {
        content,
        origin: Point::new(left, middle(row, text.line_height(font)).round()),
        font,
        color,
    }
}

impl View for MenuView<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let Some(layout) = self.layout(bounds, context.text) else {
            return;
        };
        let ui = &context.theme.ui;
        let edge = Outline {
            width: LINE,
            color: ui.divider,
        };
        list.outlined(layout.card, MENU_RADIUS, ui.popup_bg, Some(edge));
        match (layout.title, layout.search) {
            (Some(title), Some(search)) => search_line(search, title, context, list),
            (Some(title), None) => say(title, context, list),
            (None, _) => {}
        }
        for (index, place, row) in &layout.rows {
            let is_chosen = *index == self.open.menu.chosen;
            let is_pointed_at = context.pointer.is_some_and(|at| place.contains(at));
            if is_chosen {
                list.rounded(*place, MENU_ROW_RADIUS, ui.popup_selected_bg);
            } else if is_pointed_at {
                let faint = ui.popup_bg.between(ui.popup_selected_bg);
                list.rounded(*place, MENU_ROW_RADIUS, faint);
            } else {
                // It lies on the card.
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
    }

    // All of it is its own, so a press on its edge is no press on a pane.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        let layout = self.layout(bounds, context.text)?;
        let row = layout.rows.iter().find(|(_, place, _)| place.contains(at));
        match row {
            Some((index, _, _)) => Some(Hit::Menu(MenuHit::Row(*index))),
            None => layout
                .card
                .contains(at)
                .then_some(Hit::Menu(MenuHit::Ground)),
        }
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

// The title's line as a field: a magnifier, what is looked for with a caret
// after it, and the title at the right. The end of what is looked for stays in
// view, as in a field. Its ground is the pane's own, lighter than the card's,
// with the accent around it, so it reads as the place the keys go.
fn search_line(
    search: MenuSearch<'_>,
    (title, place): (String, Rect),
    context: Context<'_>,
    list: &mut DrawList,
) {
    let (ui, text) = (&context.theme.ui, context.text);
    let edge = Outline {
        width: LINE,
        color: ui.accent,
    };
    list.outlined(place, MENU_ROW_RADIUS, context.theme.background, Some(edge));
    let icon_left = place.origin.x + MENU_ROW_PADDING;
    let icon = Rect::new(icon_left, middle(place, MENU_ICON), MENU_ICON, MENU_ICON);
    list.icon(Icon::Search, icon, ui.accent);
    let left = icon.right() + MENU_ICON_GAP;
    let title_left = place.right() - MENU_ROW_PADDING - text.width(&title, SAYS);
    let room = (title_left - MENU_LABEL_GAP - left - CARET_ROOM).max(0.0);
    let lead = fit::tail(search.looked_for, SAYS, room, text);
    let caret = left + text.width(lead, SAYS);
    if !lead.is_empty() {
        let ink = Ink(SAYS, ui.input_text);
        list.text(line(lead.to_owned(), left, place, ink, text));
    }
    let tall = (TEXT_SIZE * CARET_PER_TEXT).round();
    let bar = Rect::new(caret + CARET_GAP, middle(place, tall), CARET_WIDTH, tall);
    list.rect(bar, context.theme.cursor);
    if search.looked_for.is_empty() {
        let after = caret + CARET_ROOM + CARET_GAP;
        let left_over = title_left - MENU_LABEL_GAP - after;
        if let Some(said) = fit::cut(search.placeholder, SAYS, left_over, text) {
            list.text(line(said, after, place, Ink(SAYS, ui.input_dim), text));
        }
    }
    if title_left > left {
        list.text(line(
            title,
            title_left,
            place,
            Ink(SAYS, ui.input_dim),
            text,
        ));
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
    let icon_left = place.origin.x + MENU_ROW_PADDING;
    let icon = Rect::new(icon_left, middle(place, MENU_ICON), MENU_ICON, MENU_ICON);
    list.icon(row.icon, icon, ink);
    let name = fit::cut(&in_a_line(&row.name), face, columns.name, text).unwrap_or_default();
    let (typed, rest) = parted(&name, row.typed);
    let mut left = icon.right() + MENU_ICON_GAP;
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
