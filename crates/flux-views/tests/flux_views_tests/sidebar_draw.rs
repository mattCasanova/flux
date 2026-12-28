use flux_color::Color;
use flux_drawlist::DrawList;
use flux_font::{Measure as _, Weight};
use flux_keys::Action;
use flux_math::{Point, Rect};
use flux_mux::Mux;
use flux_testscene::{Given, HalfItsSize, given, given_tabs};
use flux_views::{Hit, Sidebar, SidebarForm, SidebarHit, View};

use crate::helpers::AsContext as _;

const BOUNDS: Rect = Rect::new(0.0, 34.0, 230.0, 566.0);
const SIDEBAR: Sidebar = Sidebar::new(SidebarForm::Full, 230.0);
const GROUND: Option<Hit> = Some(Hit::Sidebar(SidebarHit::Ground));
const ON_THE_PLUS: Point = Point::new(24.0, 51.0);
const ON_THE_SEARCH: Point = Point::new(100.0, 51.0);
const ON_THE_FIRST_ROW: Point = Point::new(100.0, 80.0);
const ON_THE_SECOND_ROW: Point = Point::new(100.0, 130.0);
const ON_THE_THIRD_ROW: Point = Point::new(100.0, 180.0);
const SECOND_ROW: Rect = Rect::new(6.0, 120.0, 218.0, 44.0);
const THIRD_ROW: Rect = Rect::new(6.0, 166.0, 218.0, 44.0);
// The background, the head, its line and the edge line.
const BEFORE_THE_MARKS: usize = 4;

// The box of the buttons over the row under the pointer is 22 tall, and
// the wash under one of them less.
const BUTTONS_TALL: f32 = 22.0;

// The rows' marks: less the head's rects, and that box.
fn marks(list: &DrawList) -> impl Iterator<Item = (Rect, Color)> + '_ {
    let rows = list.rects().skip(BEFORE_THE_MARKS);
    rows.filter(|(rect, _)| rect.size.height > BUTTONS_TALL)
}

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

// The rows' words: the search field's come first.
fn titles(list: &DrawList) -> impl Iterator<Item = &flux_drawlist::Text> {
    list.texts().skip(1)
}

fn hit(given: &Given, bounds: Rect, at: Point) -> Option<Hit> {
    SIDEBAR.hit(bounds, given.context(None), at)
}

#[test]
fn the_head_is_a_band_of_the_window_s_color_with_a_line_under_it() {
    let given = given_tabs(0, 0);
    let list = drawn(&given);
    assert_eq!(
        list.rects().collect::<Vec<_>>(),
        [
            (BOUNDS, given.theme.ui.tab_bg),
            (Rect::new(0.0, 34.0, 230.0, 34.0), given.theme.background),
            (Rect::new(0.0, 67.0, 230.0, 1.0), given.theme.ui.divider),
            (Rect::new(229.0, 34.0, 1.0, 566.0), given.theme.ui.divider),
        ]
    );
    assert_ne!(given.theme.background, given.theme.ui.tab_bg);
}

#[test]
fn a_sidebar_shorter_than_its_head_keeps_the_band_inside_it() {
    let short = Rect::new(0.0, 34.0, 230.0, 20.0);
    let mut list = DrawList::new();
    SIDEBAR.draw(short, three().context(None), &mut list);
    let band = list.rects().nth(1).map(|(rect, _)| rect);
    assert_eq!(band, Some(short));
}

#[test]
fn a_point_on_the_plus_hits_new_tab() {
    assert_eq!(
        hit(&three(), BOUNDS, ON_THE_PLUS),
        Some(Hit::Button(Action::NewTab))
    );
}

#[test]
fn a_point_on_the_search_field_or_its_icon_hits_search() {
    let given = three();
    let search = Some(Hit::Sidebar(SidebarHit::Search));
    assert_eq!(hit(&given, BOUNDS, ON_THE_SEARCH), search);
    assert_eq!(hit(&given, BOUNDS, Point::new(46.0, 51.0)), search);
    assert_eq!(hit(&given, BOUNDS, Point::new(100.0, 36.0)), search);
}

#[test]
fn a_point_on_a_row_hits_that_row() {
    let given = three();
    let row = |row| Some(Hit::Sidebar(SidebarHit::Row(row)));
    assert_eq!(hit(&given, BOUNDS, ON_THE_FIRST_ROW), row(0));
    assert_eq!(hit(&given, BOUNDS, ON_THE_SECOND_ROW), row(1));
    assert_eq!(hit(&given, BOUNDS, ON_THE_THIRD_ROW), row(2));
}

#[test]
fn a_row_s_place_with_no_tab_in_it_is_the_ground() {
    let given = given_tabs(2, 0);
    assert_eq!(hit(&given, BOUNDS, ON_THE_THIRD_ROW), GROUND);
}

#[test]
fn a_point_off_the_rows_the_search_field_and_the_plus_hits_the_ground() {
    let given = three();
    for (at, why) in [
        (Point::new(4.0, 51.0), "in the head, left of the plus"),
        (Point::new(40.0, 51.0), "between the plus and the field"),
        (Point::new(225.0, 51.0), "right of the field"),
        (Point::new(100.0, 70.0), "between the head and the rows"),
        (Point::new(100.0, 119.0), "in the gap between two rows"),
        (Point::new(100.0, 211.0), "under the last row"),
        (Point::new(3.0, 80.0), "left of a row"),
        (Point::new(226.0, 80.0), "right of a row"),
    ] {
        assert_eq!(hit(&given, BOUNDS, at), GROUND, "{why}");
    }
}

// The edge is at 230: the old Flux's 3 points either side of it,
// from the sidebar's top to its foot.
#[test]
fn a_point_within_reach_of_the_right_edge_hits_the_edge() {
    let given = three();
    let edge = Some(Hit::Sidebar(SidebarHit::Edge));
    for x in [227.0, 229.5, 230.0, 233.0] {
        assert_eq!(hit(&given, BOUNDS, Point::new(x, 300.0)), edge, "{x}");
    }
    assert_eq!(
        hit(&given, BOUNDS, Point::new(230.0, 34.0)),
        edge,
        "its top"
    );
    assert_eq!(hit(&given, BOUNDS, Point::new(230.0, 599.0)), edge);
    assert_eq!(
        hit(&given, BOUNDS, Point::new(230.0, 51.0)),
        edge,
        "by the head"
    );
}

#[test]
fn a_point_out_of_reach_of_the_edge_or_above_or_below_it_does_not_hit_it() {
    let given = three();
    for (x, y, instead) in [
        (226.5, 300.0, GROUND),
        (233.5, 300.0, None),
        (230.0, 33.0, None),
        (230.0, 600.0, None),
    ] {
        assert_eq!(hit(&given, BOUNDS, Point::new(x, y)), instead, "{x}, {y}");
    }
}

#[test]
fn the_row_under_the_pointer_is_marked_fainter_than_the_one_in_front() {
    let given = three();
    let ui = &given.theme.ui;
    let list = drawn_under(&given, Some(ON_THE_THIRD_ROW));
    let faint = ui.tab_bg.between(ui.tab_focused_bg);
    assert_ne!(faint, ui.tab_focused_bg);
    assert_ne!(faint, ui.tab_bg);
    let marks: Vec<_> = marks(&list).collect();
    assert_eq!(marks, [(SECOND_ROW, ui.tab_focused_bg), (THIRD_ROW, faint)]);
    // The old Flux's corners, seven points round.
    for row in [SECOND_ROW, THIRD_ROW] {
        let round = list.shaped().any(|(rect, radius, edge)| {
            rect == row && radius.to_bits() == 7.0_f32.to_bits() && edge.is_none()
        });
        assert!(round, "{row:?}");
    }
    let colors: Vec<Color> = titles(&list).map(|text| text.color).collect();
    assert_eq!(colors, [ui.tab_text, ui.tab_focused_text, ui.tab_text]);
}

#[test]
fn the_row_in_front_keeps_its_mark_under_the_pointer() {
    let given = three();
    let list = drawn_under(&given, Some(ON_THE_SECOND_ROW));
    let marks: Vec<_> = marks(&list).collect();
    assert_eq!(marks, [(SECOND_ROW, given.theme.ui.tab_focused_bg)]);
}

#[test]
fn a_row_that_would_end_past_the_foot_is_neither_drawn_nor_hit() {
    // Room for the first row and all but a point of the second.
    let short = Rect::new(0.0, 34.0, 230.0, 129.0);
    let given = three();
    let mut list = DrawList::new();
    SIDEBAR.draw(short, given.context(None), &mut list);
    assert_eq!(titles(&list).count(), 1);
    assert_eq!(
        hit(&given, short, ON_THE_FIRST_ROW),
        Some(Hit::Sidebar(SidebarHit::Row(0)))
    );
    assert_eq!(hit(&given, short, ON_THE_SECOND_ROW), GROUND);
}

#[test]
fn a_title_is_drawn_in_the_middle_of_its_row() {
    let given = given();
    let list = drawn(&given);
    let texts: Vec<_> = titles(&list).collect();
    assert_eq!(texts.len(), 1);
    let title = texts[0];
    assert_eq!(title.content, "flux");
    assert_eq!(
        (title.font.size, title.font.weight),
        (13.0, Weight::Regular)
    );
    assert_eq!(title.origin.x, 42.0, "the icon, and 10 points after it");
    let middle = title.origin.y + HalfItsSize.line_height(title.font) / 2.0;
    assert!((middle - (74.0 + 22.0)).abs() < 1e-4, "{middle}");
}

#[test]
fn a_row_is_called_by_its_tab_s_title_which_home_cuts_short() {
    let mut at_home = given();
    at_home.tabs = Mux::new(at_home.home.clone());
    let said: Vec<String> = titles(&drawn(&at_home))
        .map(|text| text.content.clone())
        .collect();
    assert_eq!(said, ["~"]);
    at_home.home = None;
    let whole: Vec<String> = titles(&drawn(&at_home))
        .map(|text| text.content.clone())
        .collect();
    assert_eq!(whole, ["someone"]);
}

#[test]
fn each_tab_has_a_row_one_under_the_other_in_the_mux_s_order() {
    let list = drawn(&three());
    let rows: Vec<(&str, f32)> = titles(&list)
        .map(|text| (text.content.as_str(), text.origin.y))
        .collect();
    let first = rows[0].1;
    assert_eq!(
        rows,
        [
            ("flux", first),
            ("flux", first + 46.0),
            ("flux", first + 92.0)
        ]
    );
}

#[test]
fn only_the_tab_in_front_is_marked_and_in_the_focused_color() {
    let given = three();
    let ui = &given.theme.ui;
    let list = drawn(&given);
    let marks: Vec<_> = list.rects().skip(BEFORE_THE_MARKS).collect();
    assert_eq!(marks, [(SECOND_ROW, ui.tab_focused_bg)]);
    let colors: Vec<Color> = titles(&list).map(|text| text.color).collect();
    assert_eq!(colors, [ui.tab_text, ui.tab_focused_text, ui.tab_text]);
}

#[test]
fn with_no_tab_left_only_the_head_is_drawn_over_the_background() {
    let list = drawn(&given_tabs(0, 0));
    assert_eq!(list.rects().count(), BEFORE_THE_MARKS);
    assert_eq!(titles(&list).count(), 0);
}
