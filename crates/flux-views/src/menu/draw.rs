use flux_color::Color;
use flux_drawlist::{DrawList, Outline, Text};
use flux_font::{Face, Font, Measure, Slant, Weight};
use flux_math::num::floor_u16;
use flux_math::{Point, Rect};
use flux_theme::UiColors;

use super::parted::parted;
use super::{MenuKind, MenuRow, MenuTone, OpenMenu};
use crate::constants::{
    LINE, MENU_ICON, MENU_ICON_GAP, MENU_LABEL_GAP, MENU_LEAST_NAME, MENU_LEAST_WIDTH, MENU_MARGIN,
    MENU_MOST_NAME, MENU_MOST_ROWS, MENU_PADDING, MENU_RADIUS, MENU_ROW_HEIGHT, MENU_ROW_PADDING,
    MENU_ROW_RADIUS, MENU_ROWS_ENOUGH, TEXT_SIZE, TITLED_LEAST_NAME, TITLED_LINES,
    TITLED_MOST_ROWS,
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
const SAYS: Font = Font::ui(TEXT_SIZE, Weight::Regular);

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
struct Layout {
    card: Rect,
    // By its number, in order.
    rows: Vec<(usize, Rect, MenuRow)>,
    columns: Columns,
    // Its title, over the rows, and what is said under them.
    title: Option<(String, Rect)>,
    foot: Option<(String, Rect)>,
}

// How a row's width is shared out.
struct Columns {
    name: f32,
    has_labels: bool,
    // And not each after its name.
    labels_are_at_the_right: bool,
    width: f32,
}

impl MenuView<'_> {
    // The most rows, and the lines that are there whatever rows there are.
    const fn most_and_lines(self) -> (usize, usize) {
        match self.open.kind {
            MenuKind::Names => (MENU_MOST_ROWS, 0),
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
            if above >= MENU_ROWS_ENOUGH || above >= below {
                (Side::Above, above)
            } else {
                (Side::Below, below)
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

    fn layout(self, bounds: Rect, text: &dyn Measure) -> Option<Layout> {
        let (side, _) = self.room(bounds)?;
        let (in_view, is_counted) = self.rows_in_view(bounds)?;
        let count = self.open.rows.count();
        let top = self.open.menu.top.min(count - in_view);
        let rows: Vec<(usize, MenuRow)> = (top..top + in_view)
            .filter_map(|index| Some((index, self.open.rows.row(index)?)))
            .collect();
        let most = self.pane.size.width - 2.0 * MENU_MARGIN;
        let columns = match self.open.kind {
            MenuKind::Names => Columns::of(&rows, most, text)?,
            MenuKind::Titled { .. } => Columns::across(&rows, most, text)?,
        };
        let (_, around) = self.most_and_lines();
        let lines = in_view + usize::from(is_counted) + around;
        let tall = number(lines) * MENU_ROW_HEIGHT + 2.0 * MENU_PADDING;
        let up = match side {
            Side::Above => self.anchor.origin.y - MENU_MARGIN - tall,
            Side::Below => self.anchor.bottom() + MENU_MARGIN,
        };
        let last_left = self.pane.right() - MENU_MARGIN - columns.width;
        let left = self.anchor.origin.x.min(last_left);
        let left = left.max(self.pane.origin.x + MENU_MARGIN);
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
        let (title, foot) = match self.open.kind {
            MenuKind::Names if is_counted => {
                let its = format!("{} of {count}", self.open.menu.chosen + 1);
                (None, Some((its, line(in_view))))
            }
            MenuKind::Names => (None, None),
            MenuKind::Titled { title, keys } => {
                let title = self.counted(title, in_view);
                let keys = (keys.to_owned(), line(in_view + 1));
                (Some((title, line(0))), Some(keys))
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
            foot,
        })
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
fn number(count: usize) -> f32 {
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

impl Columns {
    // The name gives way first, down to a few cells of it; then what the row
    // says goes; and then the name gives way again. None where not a cell of it
    // fits.
    fn of(rows: &[(usize, MenuRow)], most: f32, text: &dyn Measure) -> Option<Self> {
        let widest = |widths: &mut dyn Iterator<Item = f32>| widths.fold(0.0, f32::max);
        let cell = text.cell(TEXT_SIZE).width;
        let cells = |count: usize| number(count) * cell;
        let names = rows.iter().map(|(_, row)| in_a_line(&row.name));
        let longest = widest(&mut names.map(|name| text.width(&name, TYPED)));
        let longest = longest.clamp(cell, cells(MENU_MOST_NAME));
        let labels = rows.iter().map(|(_, row)| text.width(&row.says, SAYS));
        let label = MENU_LABEL_GAP + widest(&mut { labels });
        let fixed = 2.0 * (MENU_PADDING + MENU_ROW_PADDING) + MENU_ICON + MENU_ICON_GAP;
        let beside = most - fixed - label;
        let has_labels = beside >= longest.min(cells(MENU_LEAST_NAME));
        let room = if has_labels { beside } else { most - fixed };
        let name = longest.min(room);
        let all = fixed + name + if has_labels { label } else { 0.0 };
        (name >= cell).then(|| Self {
            name,
            has_labels,
            labels_are_at_the_right: false,
            width: all.max(MENU_LEAST_WIDTH).min(most).ceil(),
        })
    }

    // All the width there is. What the rows say goes first, where a name would
    // have too few cells beside it.
    fn across(rows: &[(usize, MenuRow)], most: f32, text: &dyn Measure) -> Option<Self> {
        let cell = text.cell(TEXT_SIZE).width;
        let labels = rows.iter().map(|(_, row)| text.width(&row.says, SAYS));
        let label = MENU_LABEL_GAP + labels.fold(0.0, f32::max);
        let fixed = 2.0 * (MENU_PADDING + MENU_ROW_PADDING) + MENU_ICON + MENU_ICON_GAP;
        let beside = most - fixed - label;
        let has_labels = beside >= number(TITLED_LEAST_NAME) * cell;
        let name = if has_labels { beside } else { most - fixed };
        (name >= cell).then(|| Self {
            name,
            has_labels,
            labels_are_at_the_right: true,
            width: most.floor(),
        })
    }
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
        if let Some(title) = layout.title {
            say(title, context, list);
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
            draw_row((row, &layout.columns), *place, is_chosen, context, list);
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

// On the row chosen all is in the one color made to be read there. A name is
// cut here and not as it is laid out, as a hit needs none.
fn draw_row(
    (row, columns): (&MenuRow, &Columns),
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
    let name = fit::cut(&in_a_line(&row.name), NAME, columns.name, text).unwrap_or_default();
    let (typed, rest) = parted(&name, row.typed);
    let mut left = icon.right() + MENU_ICON_GAP;
    for (part, font) in [(typed, TYPED), (rest, NAME)] {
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
