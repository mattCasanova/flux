use flux_drawlist::{DrawList, Icon, Text};
use flux_font::{Font, Weight};
use flux_keys::Action;
use flux_math::{Padding, Point, Rect};

use super::Sidebar;
use super::form::Form;
use crate::constants::{
    FIELD_GAP, ICON_PADDING, ICON_SIZE, LINE, RAIL_WIDTH, ROW_GAP, ROW_HEIGHT, ROW_ICON_GAP,
    ROW_INSET, ROW_PADDING, SIDEBAR_EDGE_REACH, SIDEBAR_HEAD, SIDEBAR_HEAD_INSET,
    SIDEBAR_TOP_PADDING, TEXT_SIZE, WORDS_SHOW_FROM,
};
use crate::hit::{Hit, SidebarHit};
use crate::icon_button::IconButton;
use crate::tooltip::Tooltip;
use crate::view::{Context, View};

// How the sidebar is drawn: a head, then a row a tab. The head is a
// band of the window's own color with the plus that opens another tab
// and, after it, the search field. The rows are the context's
// tabs, in the mux's order, each an icon and its title: the tab in
// front is marked, and so, fainter, is the row under the pointer.
// As a rail it is the same, uncovered as it opens: the plus and the
// icons alone while it is closed, then the titles, fading in, and the
// field. Each is where the full sidebar has it, so nothing slides
// under the pointer. None of it shows past the width drawn at that moment:
// beside an open rail are the panes.

const FONT: Font = Font::ui(TEXT_SIZE, Weight::Regular);

const PLUS: IconButton = IconButton {
    icon: Icon::Plus,
    action: Action::NewTab,
    on: false,
};

pub(crate) fn tooltip(bounds: Rect, context: Context<'_>) -> Option<Tooltip> {
    plus_rect(bounds).and_then(|plus| PLUS.tooltip(plus, context))
}

impl View for Sidebar {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.clip(bounds, |list| {
            draw_ground(bounds, context, list);
            if let Some(plus) = plus_rect(bounds) {
                PLUS.draw(plus, context, list);
            }
            if let Some(search) = uncovered_search(self, bounds) {
                self.search.draw(search, context, list);
            }
            draw_rows(self.form.words(context.now), bounds, context, list);
        });
    }

    // The edge reaches a little past the bounds, into what is beside
    // the sidebar, so it is asked before anything there.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        if self.form == Form::Full && on_edge(bounds, at) {
            return Some(Hit::Sidebar(SidebarHit::Edge));
        }
        if !bounds.contains(at) {
            return None;
        }
        plus_rect(bounds)
            .and_then(|plus| PLUS.hit(plus, context, at))
            .or_else(|| {
                uncovered_search(self, bounds)
                    .and_then(|search| self.search.hit(search, context, at))
            })
            .or_else(|| {
                rows(bounds)
                    .take(context.tabs.tabs().len())
                    .position(|row| row.contains(at))
                    .map(|row| Hit::Sidebar(SidebarHit::Row(row)))
            })
            .or(Some(Hit::Sidebar(SidebarHit::Ground)))
    }
}

// The head's band is the window's color, as the main area is, so the
// line down the sidebar's edge is drawn after it and runs the
// sidebar's whole height: the band stays the sidebar's.
fn draw_ground(bounds: Rect, context: Context<'_>, list: &mut DrawList) {
    let ui = &context.theme.ui;
    list.rect(bounds, ui.tab_bg);
    list.rect(head(bounds), context.theme.background);
    list.rect(head_line(bounds), ui.divider);
    list.rect(edge(bounds), ui.divider);
}

// `words` is how much of the titles shows.
fn draw_rows(words: f32, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
    let ui = &context.theme.ui;
    let tabs = context.tabs;
    let line_height = context.text.line_height(FONT);
    for (index, (tab, row)) in tabs.tabs().iter().zip(rows(bounds)).enumerate() {
        let in_front = index == tabs.current();
        // The old Flux's marks: the focused color for the tab in
        // front, halfway to it for a row a press would pick.
        let mark = if in_front {
            Some(ui.tab_focused_bg)
        } else if context.pointer.is_some_and(|at| row.contains(at)) {
            Some(ui.tab_bg.between(ui.tab_focused_bg))
        } else {
            None
        };
        if let Some(mark) = mark {
            list.rect(row, mark);
        }
        let color = if in_front {
            ui.tab_focused_text
        } else {
            ui.tab_text
        };
        let RowLayout { icon, title } = RowLayout::new(row, line_height);
        list.icon(Icon::SquareTerminal, icon, color);
        if words <= WORDS_SHOW_FROM {
            continue;
        }
        // A title too long for its row stops where the row's room
        // does, and not at the sidebar's edge.
        list.clip(title_room(row), |list| {
            list.text(Text {
                content: tab.title(context.home),
                origin: title,
                font: FONT,
                color: color.with_alpha(color.a * words),
            });
        });
    }
}

// Either side of the right edge, from the sidebar's top to its foot.
// Nothing of the sidebar's is as near its edge, so it hides none.
fn on_edge(bounds: Rect, at: Point) -> bool {
    (at.x - bounds.right()).abs() <= SIDEBAR_EDGE_REACH
        && at.y >= bounds.origin.y
        && at.y < bounds.bottom()
}

const fn head(bounds: Rect) -> Rect {
    Rect::new(
        bounds.origin.x,
        bounds.origin.y,
        bounds.size.width,
        SIDEBAR_HEAD.min(bounds.size.height),
    )
}

// Inside the head's foot, between it and the rows.
fn head_line(bounds: Rect) -> Rect {
    let head = head(bounds);
    let height = LINE.min(head.size.height);
    Rect::new(
        head.origin.x,
        head.bottom() - height,
        head.size.width,
        height,
    )
}

// The field where the open sidebar has it. None in a closed rail,
// whose strip would have the start of its icon. `bounds` are what is
// drawn, or hit.
pub(super) fn uncovered_search(sidebar: &Sidebar, bounds: Rect) -> Option<Rect> {
    let width = match sidebar.form {
        Form::Rail(_) if bounds.size.width <= RAIL_WIDTH => return None,
        Form::Rail(_) => sidebar.width.max(bounds.size.width),
        Form::Full | Form::Hidden { .. } => bounds.size.width,
    };
    let Rect { origin, size } = bounds;
    search_rect(Rect::new(origin.x, origin.y, width, size.height))
}

// In the middle of the head, its icon over the rows' icons: from the
// sidebar's left alone, so it has one place whatever the sidebar is.
// None where the sidebar has no room for it.
fn plus_rect(bounds: Rect) -> Option<Rect> {
    let side = ICON_SIZE + 2.0 * ICON_PADDING;
    let plus = Rect::new(
        bounds.origin.x + ROW_INSET + ROW_PADDING - ICON_PADDING,
        bounds.origin.y + (SIDEBAR_HEAD - side) / 2.0,
        side,
        side,
    );
    (plus.right() <= bounds.right() && plus.bottom() <= bounds.bottom()).then_some(plus)
}

// The head's whole height, so the field is easy to press: from just
// after the plus to inside the sidebar's right. None where that
// leaves no room for words after its icon.
fn search_rect(bounds: Rect) -> Option<Rect> {
    let left = plus_rect(bounds)?.right() + FIELD_GAP;
    let width = bounds.right() - SIDEBAR_HEAD_INSET - left;
    (width > ICON_SIZE + FIELD_GAP).then(|| Rect::new(left, bounds.origin.y, width, SIDEBAR_HEAD))
}

// Where each row goes, down to the last that fits whole: as in the
// old Flux, a row that would end past the sidebar's foot is left
// out, so none is drawn, or hit, cut in half.
fn rows(bounds: Rect) -> impl Iterator<Item = Rect> {
    std::iter::successors(Some(first_row(bounds)), |row| {
        Some(Rect::new(
            row.origin.x,
            row.origin.y + ROW_HEIGHT + ROW_GAP,
            row.size.width,
            row.size.height,
        ))
    })
    .take_while(move |row| row.bottom() <= bounds.bottom())
}

fn first_row(bounds: Rect) -> Rect {
    let Rect { origin, size } = bounds;
    Rect::new(
        origin.x + ROW_INSET,
        origin.y + SIDEBAR_HEAD + SIDEBAR_TOP_PADDING,
        (size.width - 2.0 * ROW_INSET).max(0.0),
        ROW_HEIGHT,
    )
}

// Where a row's parts are, each in the middle of its height. All
// from the row's left, so each is at one place in both forms.
struct RowLayout {
    icon: Rect,
    title: Point,
}

impl RowLayout {
    fn new(row: Rect, line_height: f32) -> Self {
        let centered = |height: f32| row.origin.y + (row.size.height - height) / 2.0;
        let icon = Rect::new(
            row.origin.x + ROW_PADDING,
            centered(ICON_SIZE),
            ICON_SIZE,
            ICON_SIZE,
        );
        Self {
            icon,
            title: Point::new(icon.right() + ROW_ICON_GAP, centered(line_height)),
        }
    }
}

const fn title_room(row: Rect) -> Rect {
    row.inset(Padding::new(ROW_PADDING, 0.0))
}

// Inside the sidebar's right side, between it and what is beside it.
fn edge(bounds: Rect) -> Rect {
    let width = LINE.min(bounds.size.width);
    Rect::new(
        bounds.right() - width,
        bounds.origin.y,
        width,
        bounds.size.height,
    )
}

#[cfg(test)]
mod tests {
    use flux_drawlist::{DrawList, Icon};
    use flux_keys::Action;
    use flux_math::{Point, Rect};
    use flux_mux::Mux;
    use flux_testscene::{Given, given, given_tabs};

    use super::{edge, first_row, plus_rect, search_rect, tooltip};
    use crate::constants::SEARCH_PLACEHOLDER;
    use crate::hit::{Hit, SidebarHit};
    use crate::sidebar::{Sidebar, SidebarForm};
    use crate::view::View;
    use crate::view::tests::AsContext as _;

    const BOUNDS: Rect = Rect::new(0.0, 34.0, 230.0, 566.0);
    const SIDEBAR: Sidebar = Sidebar::new(SidebarForm::Full, 230.0);
    const ON_THE_PLUS: Point = Point::new(24.0, 51.0);
    const GROUND: Option<Hit> = Some(Hit::Sidebar(SidebarHit::Ground));

    // Three tabs with the second in front.
    fn three() -> Given {
        given_tabs(3, 1)
    }

    fn drawn(given: &Given) -> DrawList {
        drawn_under(given, None)
    }

    fn drawn_under(given: &Given, pointer: Option<Point>) -> DrawList {
        let mut list = DrawList::new();
        SIDEBAR.draw(BOUNDS, given.context(pointer), &mut list);
        list
    }

    fn hit(given: &Given, bounds: Rect, at: Point) -> Option<Hit> {
        SIDEBAR.hit(bounds, given.context(None), at)
    }

    // The head is the main area's color: without the line between
    // them the two would run together.
    #[test]
    fn the_edge_line_is_drawn_over_the_head_so_it_runs_the_sidebars_whole_height() {
        let list = drawn(&given());
        let rects: Vec<Rect> = list.rects().map(|(rect, _)| rect).collect();
        let band = Rect::new(0.0, 34.0, 230.0, 34.0);
        let head = rects.iter().position(|rect| *rect == band);
        let line = rects.iter().position(|rect| *rect == edge(BOUNDS));
        assert!(head.is_some() && head < line, "{head:?} then {line:?}");
        assert_eq!(edge(BOUNDS), Rect::new(229.0, 34.0, 1.0, 566.0));
    }

    #[test]
    fn the_plus_is_at_the_left_of_the_head_over_the_rows_icons() {
        assert_eq!(plus_rect(BOUNDS), Some(Rect::new(10.0, 37.0, 28.0, 28.0)));
        let given = given();
        let list = drawn(&given);
        let plus = list.icons().find(|(icon, ..)| *icon == Icon::Plus);
        assert_eq!(
            plus,
            Some((
                Icon::Plus,
                Rect::new(16.0, 43.0, 16.0, 16.0),
                given.theme.ui.tab_text
            ))
        );
    }

    #[test]
    fn the_search_field_runs_from_just_after_the_plus_to_the_head_s_right() {
        assert_eq!(
            search_rect(BOUNDS),
            Some(Rect::new(42.0, 34.0, 180.0, 34.0))
        );
        let given = given();
        let list = drawn(&given);
        let search = list.icons().find(|(icon, ..)| *icon == Icon::Search);
        assert_eq!(
            search,
            Some((
                Icon::Search,
                Rect::new(42.0, 43.0, 16.0, 16.0),
                given.theme.ui.input_dim
            ))
        );
        let words = list.texts().next();
        assert_eq!(
            words.map(|text| (text.content.as_str(), text.origin.x, text.color)),
            Some((SEARCH_PLACEHOLDER, 62.0, given.theme.ui.input_dim))
        );
    }

    #[test]
    fn what_is_typed_in_the_search_field_is_drawn_with_its_caret_while_searching() {
        let given = given();
        let mut sidebar = SIDEBAR;
        let mut mux = Mux::new(None);
        assert!(sidebar.press(SidebarHit::Search, &mut mux));
        sidebar.search.insert("fl");
        let mut list = DrawList::new();
        sidebar.draw(BOUNDS, given.context(None), &mut list);
        let words = list.texts().next().map(|text| text.content.as_str());
        assert_eq!(words, Some("fl"));
        let caret = list.rects().find(|(_, color)| *color == given.theme.cursor);
        assert_eq!(
            caret.map(|(rect, _)| rect),
            Some(Rect::new(76.0, 43.0, 1.5, 16.0))
        );
    }

    #[test]
    fn a_sidebar_with_no_room_for_the_plus_has_neither_it_nor_the_search_field() {
        let narrow = Rect::new(0.0, 34.0, 30.0, 566.0);
        assert_eq!(plus_rect(narrow), None);
        assert_eq!(search_rect(narrow), None);
        let short = Rect::new(0.0, 34.0, 230.0, 30.0);
        assert_eq!(plus_rect(short), None);
        let given = three();
        let mut list = DrawList::new();
        SIDEBAR.draw(narrow, given.context(None), &mut list);
        assert!(
            list.icons().all(|(icon, ..)| icon == Icon::SquareTerminal),
            "the rows' icons alone"
        );
        assert_eq!(hit(&given, narrow, Point::new(15.0, 51.0)), GROUND);
    }

    #[test]
    fn a_sidebar_with_room_for_the_plus_alone_has_no_search_field() {
        // 28 for the plus and its 10 from the left, 8 from the right,
        // and 4 between: 10 points are left, fewer than an icon needs.
        let narrow = Rect::new(0.0, 34.0, 60.0, 566.0);
        assert!(plus_rect(narrow).is_some());
        assert_eq!(search_rect(narrow), None);
        assert_eq!(hit(&three(), narrow, Point::new(45.0, 51.0)), GROUND);
    }

    #[test]
    fn the_pointer_on_the_plus_marks_it_and_gives_its_tooltip() {
        let given = given();
        let list = drawn_under(&given, Some(ON_THE_PLUS));
        let washes: Vec<Rect> = list.shaped().map(|(rect, ..)| rect).collect();
        assert_eq!(washes, [Rect::new(10.0, 37.0, 28.0, 28.0)]);
        let tip = tooltip(BOUNDS, given.context(Some(ON_THE_PLUS)));
        assert_eq!(tip.map(|tip| tip.action), Some(Action::NewTab));
        assert_eq!(tooltip(BOUNDS, given.context(None)), None);
    }

    #[test]
    fn the_first_row_sits_a_gap_below_the_head_inset_from_both_sides() {
        assert_eq!(first_row(BOUNDS), Rect::new(6.0, 74.0, 218.0, 32.0));
    }

    #[test]
    fn a_sidebar_too_narrow_for_the_inset_has_empty_rows() {
        let narrow = Rect::new(0.0, 0.0, 8.0, 600.0);
        assert_eq!(first_row(narrow).size.width, 0.0);
    }

    #[test]
    fn the_line_runs_down_the_inside_of_the_right_edge() {
        assert_eq!(edge(BOUNDS), Rect::new(229.0, 34.0, 1.0, 566.0));
        let none = Rect::new(0.0, 34.0, 0.0, 566.0);
        assert_eq!(edge(none).size.width, 0.0);
    }
}
