use std::path::Path;

use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Text};
use flux_math::{Padding, Point, Rect};
use flux_mux::Tab;
use flux_theme::Theme;

use super::buttons::Floating;
use super::words::{BRANCH_MARK, FIRST_FONT, SECOND_FONT, Words};
use super::{Sidebar, bar, found};
use crate::constants::{
    BRANCH_ICON, DOT, DOT_LINE, DOT_REACH, DOT_RING, ICON_SIZE, NO_TAB_FOUND, PAGE_NAME, ROW_GAP,
    ROW_HEIGHT, ROW_ICON_GAP, ROW_INSET, ROW_PADDING, ROW_RADIUS, SIDEBAR_HEAD,
    SIDEBAR_TOP_PADDING, WORDS_SHOW_FROM,
};
use crate::fit;
use crate::frames::Frames;
use crate::row_says::Dot;
use crate::view::Context;

// A row a tab, in the mux's order, under the sidebar's head: an icon
// with a dot for what the tab's shells do, and its words (`words.rs`).
// The tab in front is marked, and so, fainter, is the row under the
// pointer. A closed rail has the icons and their dots alone; the words
// fade in as it opens.

// A tab that holds the settings page says so, and no folder.
pub(super) fn name(tab: &Tab, frames: &dyn Frames, home: Option<&Path>) -> String {
    if frames.page(tab.focus()).is_some() {
        PAGE_NAME.to_owned()
    } else {
        tab.title(home)
    }
}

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
    let shown = sidebar.form.words(context.now);
    let tabs = context.tabs;
    let listed = found::listed(sidebar, tabs, context.frames, context.home);
    if listed.is_empty() && shown > WORDS_SHOW_FROM {
        none_found(sidebar, open, shown, context, list);
    }
    let places = places(bounds).zip(places(open));
    let mut over = None;
    for ((index, tab), (row, open_row)) in listed.into_iter().zip(places) {
        let pointed_at = context.pointer.is_some_and(|at| row.contains(at));
        let look = Look::of(context.theme, index == tabs.current(), pointed_at);
        if let Some(mark) = look.mark {
            list.rounded(ground(row), ROW_RADIUS, mark);
        }
        let says = context.frames.row(tab);
        let icon = icon_place(row);
        let is_the_page = context.frames.page(tab.focus()).is_some();
        let drawn = if is_the_page {
            Icon::Settings
        } else {
            Icon::SquareTerminal
        };
        let name = name(tab, context.frames, context.home);
        list.icon(drawn, icon, look.ink);
        if let Some(dot) = says.dot {
            draw_dot(dot, icon, look.ground, context.theme, list);
        }
        if let Some(says) = says.bar {
            let at = (context.theme, context.now);
            bar::draw(says, row, sidebar.animate, at, list);
        }
        if shown <= WORDS_SHOW_FROM {
            continue;
        }
        let left = icon.right() + ROW_ICON_GAP;
        let room = words_room(open_row).right() - left;
        let words = Words::of(&says, &name, room, context.text);
        let inks = Inks {
            first: faded(look.ink, shown),
            second: faded(look.quiet, shown),
        };
        // As a rail opens, its words stop where the row's room does.
        list.clip(words_room(row), |list| {
            draw_words(words, (row, left), inks, context, list);
        });
        if pointed_at {
            over = Floating::over(open_row, bounds);
        }
    }
    // After every row, as it lies over the one it is on.
    if let Some(buttons) = over {
        buttons.draw(context, list);
    }
}

// What marks a row is no taller than it is wide: square on a closed rail
// (Matt, 2026-12-27), and the whole row once a rail is open that far.
fn ground(row: Rect) -> Rect {
    let tall = row.size.height.min(row.size.width);
    let down = (row.size.height - tall) / 2.0;
    Rect::new(row.origin.x, row.origin.y + down, row.size.width, tall)
}

#[derive(Clone, Copy)]
struct Inks {
    first: Color,
    second: Color,
}

fn faded(color: Color, shown: f32) -> Color {
    color.with_alpha(color.a * shown)
}

// The branch has its icon before it, on whole points: an icon drawn across
// two rows of pixels is a smear.
fn draw_words(
    Words { first, second }: Words,
    (row, starts): (Rect, f32),
    inks: Inks,
    context: Context<'_>,
    list: &mut DrawList,
) {
    let [above, under] = lines(row, starts, !second.is_none(), context);
    if let Some(content) = first {
        list.text(Text {
            content,
            origin: above,
            font: FIRST_FONT,
            color: inks.first,
        });
    }
    let mut left = under.x;
    if let Some(content) = second.doing {
        left += context.text.width(&content, SECOND_FONT);
        list.text(Text {
            content,
            origin: under,
            font: SECOND_FONT,
            color: inks.second,
        });
    }
    if let Some(content) = second.branch {
        let tall = context.text.line_height(SECOND_FONT);
        let top = under.y + (tall - BRANCH_ICON) / 2.0;
        let icon = Rect::new(left.round(), top.round(), BRANCH_ICON, BRANCH_ICON);
        list.icon(Icon::GitBranch, icon, inks.second);
        list.text(Text {
            content,
            origin: Point::new(left + BRANCH_MARK, under.y),
            font: SECOND_FONT,
            color: inks.second,
        });
    }
}

// Where the first row would be, while a search finds no tab: the mux
// always has one, so no row means that.
fn none_found(
    sidebar: &Sidebar,
    open: Rect,
    shown: f32,
    context: Context<'_>,
    list: &mut DrawList,
) {
    if found::looked_for(sidebar).is_empty() {
        return;
    }
    let Some(row) = places(open).next() else {
        return;
    };
    let room = words_room(row);
    let [origin, _] = lines(row, room.origin.x, false, context);
    let dim = context.theme.ui.input_dim;
    if let Some(content) = fit::cut(NO_TAB_FOUND, FIRST_FONT, room.size.width, context.text) {
        list.text(Text {
            content,
            origin,
            font: FIRST_FONT,
            color: dim.with_alpha(dim.a * shown),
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
    quiet: Color,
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
            quiet: if in_front {
                ui.tab_focused_dim
            } else {
                ui.input_dim
            },
        }
    }
}

// On the icon's lower right corner and a little past it, in a ring of
// what the row stands on, so it reads as on the icon and no part of it.
fn draw_dot(dot: Dot, icon: Rect, ground: Color, theme: &Theme, list: &mut DrawList) {
    let ui = &theme.ui;
    let color = match dot {
        Dot::Running | Dot::Waiting => ui.sidebar_running,
        Dot::Finished => ui.sidebar_finished,
        Dot::Failed => ui.sidebar_failed,
        Dot::Bell => ui.sidebar_bell,
        Dot::NeedsYou => ui.sidebar_blocked,
    };
    let ring = 2.0_f32.mul_add(DOT_RING, DOT);
    // The old Flux's: one that waits is a ring of the color and no disc.
    let hollow = 2.0_f32.mul_add(-DOT_LINE, DOT);
    let discs = [
        (ring, DOT_REACH + DOT_RING, ground),
        (DOT, DOT_REACH, color),
        (hollow, DOT_REACH - DOT_LINE, ground),
    ];
    let drawn = if dot == Dot::Waiting { 3 } else { 2 };
    for (side, past, filled) in discs.into_iter().take(drawn) {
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

// Where the first line starts and the one under it, the two in the middle
// of the row's height; with none under it the first is.
fn lines(row: Rect, left: f32, has_second: bool, context: Context<'_>) -> [Point; 2] {
    let first = context.text.line_height(FIRST_FONT);
    let under = if has_second {
        context.text.line_height(SECOND_FONT)
    } else {
        0.0
    };
    let top = middle(row, first + under);
    [Point::new(left, top), Point::new(left, top + first)]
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
