use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Text};
use flux_font::{Font, Weight};
use flux_math::{Padding, Point, Rect};
use flux_theme::Theme;

use super::Sidebar;
use super::second_line::{self, second_line};
use crate::constants::{
    DOT, DOT_REACH, DOT_RING, ICON_SIZE, ROW_GAP, ROW_HEIGHT, ROW_ICON_GAP, ROW_INSET, ROW_PADDING,
    SIDEBAR_HEAD, SIDEBAR_TOP_PADDING, TEXT_SIZE, WORDS_SHOW_FROM,
};
use crate::fit;
use crate::one_line::in_a_line;
use crate::row_says::Dot;
use crate::view::Context;

// A row a tab, in the mux's order, under the sidebar's head: an icon
// with a dot for what the tab's shells do, and the tab's name over a dim
// line of what runs there and the branch. The tab in front is marked, and
// so, fainter, is the row under the pointer. A closed rail has the icons
// and their dots alone; the words fade in as it opens.

const FONT: Font = Font::ui(TEXT_SIZE, Weight::Regular);

// `bounds` are what is drawn of the sidebar and `open` what it is laid out
// in: a line is cut for that, so a rail that opens uncovers its words and
// cuts them nowhere else at each frame.
pub(super) fn draw(
    sidebar: &Sidebar,
    bounds: Rect,
    open: Rect,
    context: Context<'_>,
    list: &mut DrawList,
) {
    let words = sidebar.form.words(context.now);
    let tabs = context.tabs;
    let places = places(bounds).zip(places(open));
    for (index, (tab, (row, open_row))) in tabs.tabs().iter().zip(places).enumerate() {
        let look = Look::of(
            context.theme,
            index == tabs.current(),
            context.pointer.is_some_and(|at| row.contains(at)),
        );
        if let Some(mark) = look.mark {
            list.rect(row, mark);
        }
        let says = context.frames.row(tab);
        let icon = icon_place(row);
        list.icon(Icon::SquareTerminal, icon, look.ink);
        if let Some(dot) = says.dot {
            draw_dot(dot, icon, look.ground, context.theme, list);
        }
        if words <= WORDS_SHOW_FROM {
            continue;
        }
        let left = icon.right() + ROW_ICON_GAP;
        let room = words_room(open_row).right() - left;
        let name = in_a_line(&tab.title(context.home));
        let name = fit::cut_between(&name, ["", ""], FONT, room, context.text);
        let second = second_line(&says, room, context.text);
        let [above, under] = lines(row, left, second.is_some(), context);
        // As a rail opens, its words stop where the row's room does.
        list.clip(words_room(row), |list| {
            let mut line = |content, origin, font, color: Color| {
                list.text(Text {
                    content,
                    origin,
                    font,
                    color: color.with_alpha(color.a * words),
                });
            };
            if let Some(name) = name {
                line(name, above, FONT, look.ink);
            }
            if let Some(second) = second {
                let dim = context.theme.ui.input_dim;
                line(second, under, second_line::FONT, dim);
            }
        });
    }
}

// The old Flux's: the focused color behind the tab in front, halfway to
// it behind a row a press would pick.
struct Look {
    mark: Option<Color>,
    // What the row's icon stands on.
    ground: Color,
    ink: Color,
}

impl Look {
    fn of(theme: &Theme, in_front: bool, pointed_at: bool) -> Self {
        let ui = &theme.ui;
        let mark = if in_front {
            Some(ui.tab_focused_bg)
        } else {
            pointed_at.then(|| ui.tab_bg.between(ui.tab_focused_bg))
        };
        Self {
            mark,
            ground: mark.unwrap_or(ui.tab_bg),
            ink: if in_front {
                ui.tab_focused_text
            } else {
                ui.tab_text
            },
        }
    }
}

// On the icon's lower right corner and a little past it, in a ring of
// what the row stands on, so it reads as on the icon and no part of it.
fn draw_dot(dot: Dot, icon: Rect, ground: Color, theme: &Theme, list: &mut DrawList) {
    let ui = &theme.ui;
    let color = match dot {
        Dot::Running => ui.sidebar_running,
        Dot::Finished => ui.sidebar_finished,
        Dot::Failed => ui.sidebar_failed,
    };
    let ring = 2.0_f32.mul_add(DOT_RING, DOT);
    for (side, past, filled) in [
        (ring, DOT_REACH + DOT_RING, ground),
        (DOT, DOT_REACH, color),
    ] {
        let [x, y] = [icon.right() + past - side, icon.bottom() + past - side];
        list.rounded(Rect::new(x, y, side, side), side / 2.0, filled);
    }
}

// Where each row goes, down to the last that fits whole: as in the
// old Flux, a row that would end past the sidebar's foot is left
// out, so none is drawn, or hit, cut in half.
pub(super) fn places(bounds: Rect) -> impl Iterator<Item = Rect> {
    std::iter::successors(Some(first_place(bounds)), |row| {
        Some(Rect::new(
            row.origin.x,
            row.origin.y + ROW_HEIGHT + ROW_GAP,
            row.size.width,
            row.size.height,
        ))
    })
    .take_while(move |row| row.bottom() <= bounds.bottom())
}

fn first_place(bounds: Rect) -> Rect {
    let Rect { origin, size } = bounds;
    Rect::new(
        origin.x + ROW_INSET,
        origin.y + SIDEBAR_HEAD + SIDEBAR_TOP_PADDING,
        (size.width - 2.0 * ROW_INSET).max(0.0),
        ROW_HEIGHT,
    )
}

// From the row's left alone, so it is at one place in both forms.
fn icon_place(row: Rect) -> Rect {
    Rect::new(
        row.origin.x + ROW_PADDING,
        middle(row, ICON_SIZE),
        ICON_SIZE,
        ICON_SIZE,
    )
}

fn middle(row: Rect, tall: f32) -> f32 {
    row.origin.y + (row.size.height - tall) / 2.0
}

// Where the title starts and the line under it, the two in the middle of
// the row's height; with no line under it the title is.
fn lines(row: Rect, left: f32, has_second: bool, context: Context<'_>) -> [Point; 2] {
    let title = context.text.line_height(FONT);
    let under = if has_second {
        context.text.line_height(second_line::FONT)
    } else {
        0.0
    };
    let top = middle(row, title + under);
    [Point::new(left, top), Point::new(left, top + title)]
}

const fn words_room(row: Rect) -> Rect {
    row.inset(Padding::new(ROW_PADDING, 0.0))
}

#[cfg(test)]
mod tests {
    use flux_math::Rect;

    use super::first_place;

    #[test]
    fn the_first_row_sits_a_gap_below_the_head_inset_from_both_sides() {
        let bounds = Rect::new(0.0, 34.0, 230.0, 566.0);
        assert_eq!(first_place(bounds), Rect::new(6.0, 74.0, 218.0, 44.0));
    }

    #[test]
    fn a_sidebar_too_narrow_for_the_inset_has_empty_rows() {
        let narrow = Rect::new(0.0, 0.0, 8.0, 600.0);
        assert_eq!(first_place(narrow).size.width, 0.0);
    }
}
