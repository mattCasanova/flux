use flux_drawlist::{DrawList, Icon, Text};
use flux_font::{Face, Font, Weight};
use flux_keys::Action;
use flux_math::{Point, Rect};

use crate::constants::{
    ICON_PADDING, ICON_SIZE, LINE, ROW_GAP, ROW_HEIGHT, ROW_INSET, ROW_PADDING, SIDEBAR_HEAD,
    SIDEBAR_TOP_PADDING, TEXT_SIZE,
};
use crate::hit::{Hit, SidebarHit};
use crate::icon_button::IconButton;
use crate::tooltip::Tooltip;
use crate::view::{Context, View};

// A row a tab, in the mux's order, each called by its title. The tab
// in front is marked, and so, fainter, is the row under the pointer.
// The plus over the rows opens another tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sidebar<'a> {
    pub(crate) titles: &'a [&'a str],
    pub(crate) current: usize,
}

const FONT: Font = Font {
    face: Face::Ui,
    size: TEXT_SIZE,
    weight: Weight::Regular,
};

const PLUS: IconButton = IconButton {
    icon: Icon::Plus,
    action: Action::NewTab,
    on: false,
};

impl Sidebar<'_> {
    pub(crate) fn tooltip(bounds: Rect, context: Context<'_>) -> Option<Tooltip> {
        plus_rect(bounds).and_then(|plus| PLUS.tooltip(plus, context))
    }
}

impl View for Sidebar<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let ui = &context.theme.ui;
        list.rect(bounds, ui.tab_bg);
        list.rect(edge(bounds), ui.divider);
        if let Some(plus) = plus_rect(bounds) {
            PLUS.draw(plus, context, list);
        }
        for (index, (&title, row)) in self.titles.iter().zip(rows(bounds)).enumerate() {
            let in_front = index == self.current;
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
            list.text(Text {
                content: title.to_owned(),
                origin: Point::new(
                    row.origin.x + ROW_PADDING,
                    row.origin.y + (row.size.height - FONT.line_height()) / 2.0,
                ),
                font: FONT,
                color: if in_front {
                    ui.tab_focused_text
                } else {
                    ui.tab_text
                },
            });
        }
    }

    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        plus_rect(bounds)
            .and_then(|plus| PLUS.hit(plus, context, at))
            .or_else(|| {
                rows(bounds)
                    .take(self.titles.len())
                    .position(|row| row.contains(at))
                    .map(|row| Hit::Sidebar(SidebarHit::Row(row)))
            })
    }
}

// Its icon over the left edge of the rows' words, in the middle of
// the head. None where the sidebar has no room for it.
fn plus_rect(bounds: Rect) -> Option<Rect> {
    let side = ICON_SIZE + 2.0 * ICON_PADDING;
    let plus = Rect::new(
        bounds.origin.x + ROW_INSET + ROW_PADDING - ICON_PADDING,
        bounds.origin.y + SIDEBAR_TOP_PADDING + (SIDEBAR_HEAD - side) / 2.0,
        side,
        side,
    );
    (plus.right() <= bounds.right() && plus.bottom() <= bounds.bottom()).then_some(plus)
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
        origin.y + SIDEBAR_TOP_PADDING + SIDEBAR_HEAD,
        (size.width - 2.0 * ROW_INSET).max(0.0),
        ROW_HEIGHT,
    )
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
    use flux_color::Color;
    use flux_drawlist::DrawList;
    use flux_font::Weight;
    use flux_math::Rect;

    use flux_drawlist::Icon;
    use flux_keys::Action;
    use flux_math::Point;

    use super::{Sidebar, edge, first_row, plus_rect};
    use crate::hit::{Hit, SidebarHit};
    use crate::view::View;
    use crate::view::tests::{Given, given};

    const BOUNDS: Rect = Rect::new(0.0, 34.0, 230.0, 566.0);
    const THREE: Sidebar<'static> = Sidebar {
        titles: &["flux", "games", "~"],
        current: 1,
    };
    const ON_THE_PLUS: Point = Point::new(24.0, 54.0);
    const ON_THE_FIRST_ROW: Point = Point::new(100.0, 80.0);
    const ON_THE_THIRD_ROW: Point = Point::new(100.0, 150.0);

    fn drawn(titles: &[&str], current: usize, given: &Given) -> DrawList {
        drawn_under(titles, current, given, None)
    }

    fn drawn_under(
        titles: &[&str],
        current: usize,
        given: &Given,
        pointer: Option<Point>,
    ) -> DrawList {
        let sidebar = Sidebar { titles, current };
        let mut list = DrawList::new();
        sidebar.draw(BOUNDS, given.context(pointer), &mut list);
        list
    }

    fn hit(sidebar: Sidebar<'_>, bounds: Rect, at: Point) -> Option<Hit> {
        sidebar.hit(bounds, given().context(None), at)
    }

    #[test]
    fn the_plus_is_in_the_head_with_its_icon_over_the_left_of_the_rows_words() {
        assert_eq!(plus_rect(BOUNDS), Some(Rect::new(10.0, 40.0, 28.0, 28.0)));
        let given = given();
        let list = drawn(&["flux"], 0, &given);
        let icons: Vec<_> = list.icons().collect();
        assert_eq!(
            icons,
            [(
                Icon::Plus,
                Rect::new(16.0, 46.0, 16.0, 16.0),
                given.theme.ui.tab_text
            )]
        );
        let words = list.texts().next().map(|text| text.origin.x);
        assert_eq!(words, Some(16.0));
    }

    #[test]
    fn a_sidebar_with_no_room_for_the_plus_has_none() {
        let narrow = Rect::new(0.0, 34.0, 30.0, 566.0);
        assert_eq!(plus_rect(narrow), None);
        let short = Rect::new(0.0, 34.0, 230.0, 30.0);
        assert_eq!(plus_rect(short), None);
        let mut list = DrawList::new();
        THREE.draw(narrow, given().context(None), &mut list);
        assert_eq!(list.icons().count(), 0);
        assert_eq!(hit(THREE, narrow, ON_THE_PLUS), None);
    }

    #[test]
    fn a_point_on_the_plus_hits_new_tab() {
        assert_eq!(
            hit(THREE, BOUNDS, ON_THE_PLUS),
            Some(Hit::Button(Action::NewTab))
        );
    }

    #[test]
    fn the_pointer_on_the_plus_marks_it_and_gives_its_tooltip() {
        let given = given();
        let list = drawn_under(&["flux"], 0, &given, Some(ON_THE_PLUS));
        let washes: Vec<Rect> = list.shaped().map(|(rect, ..)| rect).collect();
        assert_eq!(washes, [Rect::new(10.0, 40.0, 28.0, 28.0)]);
        let tooltip = Sidebar::tooltip(BOUNDS, given.context(Some(ON_THE_PLUS)));
        assert_eq!(tooltip.map(|tip| tip.action), Some(Action::NewTab));
        assert_eq!(Sidebar::tooltip(BOUNDS, given.context(None)), None);
    }

    #[test]
    fn a_point_on_a_row_hits_that_row() {
        let row = |row| Some(Hit::Sidebar(SidebarHit::Row(row)));
        assert_eq!(hit(THREE, BOUNDS, ON_THE_FIRST_ROW), row(0));
        assert_eq!(hit(THREE, BOUNDS, Point::new(100.0, 110.0)), row(1));
        assert_eq!(hit(THREE, BOUNDS, ON_THE_THIRD_ROW), row(2));
    }

    #[test]
    fn a_point_off_the_rows_and_the_plus_hits_nothing() {
        for (at, why) in [
            (Point::new(100.0, 54.0), "in the head, beside the plus"),
            (Point::new(100.0, 100.5), "in the gap between two rows"),
            (Point::new(100.0, 170.0), "under the last row"),
            (Point::new(3.0, 80.0), "left of a row"),
            (Point::new(227.0, 80.0), "right of a row"),
        ] {
            assert_eq!(hit(THREE, BOUNDS, at), None, "{why}");
        }
    }

    #[test]
    fn the_row_under_the_pointer_is_marked_fainter_than_the_one_in_front() {
        let given = given();
        let ui = &given.theme.ui;
        let list = drawn_under(THREE.titles, 1, &given, Some(ON_THE_THIRD_ROW));
        let faint = ui.tab_bg.between(ui.tab_focused_bg);
        assert_ne!(faint, ui.tab_focused_bg);
        assert_ne!(faint, ui.tab_bg);
        let marks: Vec<_> = list.rects().skip(2).collect();
        assert_eq!(
            marks,
            [
                (Rect::new(6.0, 101.0, 218.0, 32.0), ui.tab_focused_bg),
                (Rect::new(6.0, 134.0, 218.0, 32.0), faint),
            ]
        );
        let colors: Vec<Color> = list.texts().map(|text| text.color).collect();
        assert_eq!(colors, [ui.tab_text, ui.tab_focused_text, ui.tab_text]);
    }

    #[test]
    fn the_row_in_front_keeps_its_mark_under_the_pointer() {
        let given = given();
        let on_it = Some(Point::new(100.0, 110.0));
        let marks: Vec<_> = drawn_under(THREE.titles, 1, &given, on_it)
            .rects()
            .skip(2)
            .collect();
        assert_eq!(
            marks,
            [(
                Rect::new(6.0, 101.0, 218.0, 32.0),
                given.theme.ui.tab_focused_bg
            )]
        );
    }

    #[test]
    fn a_row_that_would_end_past_the_foot_is_neither_drawn_nor_hit() {
        // Room for the first row and all but a point of the second.
        let short = Rect::new(0.0, 34.0, 230.0, 98.0);
        let mut list = DrawList::new();
        THREE.draw(short, given().context(None), &mut list);
        let said: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
        assert_eq!(said, ["flux"]);
        assert_eq!(
            hit(THREE, short, ON_THE_FIRST_ROW),
            Some(Hit::Sidebar(SidebarHit::Row(0)))
        );
        assert_eq!(hit(THREE, short, Point::new(100.0, 110.0)), None);
    }

    #[test]
    fn the_first_row_sits_below_the_head_inset_from_both_sides() {
        assert_eq!(first_row(BOUNDS), Rect::new(6.0, 68.0, 218.0, 32.0));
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

    #[test]
    fn a_title_is_drawn_in_the_middle_of_its_row() {
        let given = given();
        let list = drawn(&["flux"], 0, &given);
        let texts: Vec<_> = list.texts().collect();
        assert_eq!(texts.len(), 1);
        let title = texts[0];
        assert_eq!(title.content, "flux");
        assert_eq!(
            (title.font.size, title.font.weight),
            (13.0, Weight::Regular)
        );
        assert_eq!(title.origin.x, 16.0);
        let middle = title.origin.y + title.font.line_height() / 2.0;
        assert!((middle - (68.0 + 16.0)).abs() < 1e-4, "{middle}");
    }

    #[test]
    fn each_tab_has_a_row_one_under_the_other_in_the_mux_s_order() {
        let given = given();
        let list = drawn(&["flux", "games", "~"], 1, &given);
        let rows: Vec<(&str, f32)> = list
            .texts()
            .map(|text| (text.content.as_str(), text.origin.y))
            .collect();
        let first = rows[0].1;
        assert_eq!(
            rows,
            [
                ("flux", first),
                ("games", first + 33.0),
                ("~", first + 66.0)
            ]
        );
    }

    #[test]
    fn only_the_tab_in_front_is_marked_and_in_the_focused_color() {
        let given = given();
        let ui = &given.theme.ui;
        let list = drawn(&["flux", "games", "~"], 1, &given);
        assert_eq!(
            list.rects().collect::<Vec<_>>(),
            [
                (BOUNDS, ui.tab_bg),
                (Rect::new(229.0, 34.0, 1.0, 566.0), ui.divider),
                (Rect::new(6.0, 101.0, 218.0, 32.0), ui.tab_focused_bg),
            ]
        );
        let colors: Vec<Color> = list.texts().map(|text| text.color).collect();
        assert_eq!(colors, [ui.tab_text, ui.tab_focused_text, ui.tab_text]);
    }

    #[test]
    fn with_no_tab_left_only_the_background_and_its_line_are_drawn() {
        let given = given();
        let list = drawn(&[], 0, &given);
        assert_eq!(list.rects().count(), 2);
        assert_eq!(list.texts().count(), 0);
    }
}
