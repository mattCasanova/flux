use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Part};
use flux_keys::Action;
use flux_math::{Padding, Point, Rect};
use flux_testscene::{Given, SIDEBAR_CHORD, given};
use flux_views::{Hit, MainArea, Root, Sidebar, SidebarForm, SidebarHit, View};

use crate::helpers::AsContext as _;

const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
const SHOWN: Root<'static> = Root {
    sidebar: &Sidebar::new(SidebarForm::Full, 230.0),
    main_area: &MainArea::new(Padding::NONE),
    window_buttons_width: 78.0,
    foot_is: flux_views::FootIs::Off,
    zoom: 1.0,
};
const PLACEHOLDER: &str = "Search tabs...";
const ON_THE_PLUS: Point = Point::new(24.0, 51.0);
const HIDDEN: Root<'static> = Root {
    sidebar: &Sidebar::new(SidebarForm::Hidden { as_rail: false }, 230.0),
    ..SHOWN
};

#[test]
fn the_title_bar_then_the_main_area_then_the_sidebar_are_drawn() {
    let given = given();
    let mut list = DrawList::new();
    SHOWN.draw(WINDOW, given.context(None), &mut list);
    let rects: Vec<(Rect, Color)> = list.rects().collect();
    assert_eq!(
        rects,
        [
            (
                Rect::new(0.0, 0.0, 1000.0, 34.0),
                given.theme.ui.titlebar_bg
            ),
            (Rect::new(0.0, 33.0, 1000.0, 1.0), given.theme.ui.divider),
            (
                Rect::new(924.0, 3.0, 28.0, 28.0),
                given.theme.ui.tab_text.with_alpha(0.18)
            ),
            (Rect::new(230.0, 34.0, 770.0, 566.0), given.theme.background),
            (Rect::new(0.0, 34.0, 230.0, 566.0), given.theme.ui.tab_bg),
            (Rect::new(0.0, 34.0, 230.0, 34.0), given.theme.background),
            (Rect::new(0.0, 67.0, 230.0, 1.0), given.theme.ui.divider),
            (Rect::new(229.0, 34.0, 1.0, 566.0), given.theme.ui.divider),
            (
                Rect::new(6.0, 74.0, 218.0, 44.0),
                given.theme.ui.tab_focused_bg
            ),
        ]
    );
    let icons: Vec<_> = list.icons().collect();
    assert_eq!(
        icons,
        [
            (
                Icon::PanelLeft,
                Rect::new(930.0, 9.0, 16.0, 16.0),
                given.theme.ui.tab_text
            ),
            (
                Icon::PanelBottom,
                Rect::new(964.0, 9.0, 16.0, 16.0),
                given.theme.ui.tab_text
            ),
            (
                Icon::Plus,
                Rect::new(16.0, 43.0, 16.0, 16.0),
                given.theme.ui.tab_text
            ),
            (
                Icon::Search,
                Rect::new(42.0, 43.0, 16.0, 16.0),
                given.theme.ui.input_dim
            ),
            (
                Icon::SquareTerminal,
                Rect::new(16.0, 88.0, 16.0, 16.0),
                given.theme.ui.tab_focused_text
            ),
        ]
    );
}

#[test]
fn a_hidden_sidebar_draws_nothing_and_the_button_stays() {
    let given = given();
    let mut list = DrawList::new();
    HIDDEN.draw(WINDOW, given.context(None), &mut list);
    assert!(
        list.rects()
            .all(|(_, color)| color != given.theme.ui.tab_bg)
    );
    assert_eq!(list.texts().count(), 0);
    assert_eq!(list.icons().count(), 2, "its button, and the foot's");
    assert_eq!(list.shaped().count(), 0, "its button is no longer on");
}

#[test]
fn with_the_pointer_on_the_button_its_tooltip_is_drawn_last_over_the_rest() {
    let given = given();
    let on_button = Some(Point::new(938.0, 17.0));
    let mut list = DrawList::new();
    SHOWN.draw(WINDOW, given.context(on_button), &mut list);
    let rects: Vec<(Rect, Color)> = list.rects().collect();
    let Some(&(frame, color)) = rects.last() else {
        panic!("nothing was drawn");
    };
    assert_eq!(color, given.theme.ui.popup_bg);
    assert_eq!(frame.origin.y, 38.0, "under the title bar");
    assert!(frame.origin.x >= 4.0 && frame.right() <= 996.0);
    let said: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
    assert_eq!(
        said,
        [
            PLACEHOLDER,
            "flux",
            "Toggle sidebar",
            &SIDEBAR_CHORD.to_symbols()
        ]
    );
}

// What a renderer may keep from one frame to the next goes by these.
#[test]
fn the_window_is_drawn_in_named_parts_with_the_tooltip_s_last() {
    let given = given();
    let parts = |pointer: Option<Point>| -> Vec<Option<Part>> {
        let mut list = DrawList::new();
        SHOWN.draw(WINDOW, given.context(pointer), &mut list);
        list.into_runs().iter().map(|run| run.part).collect()
    };
    // No pane has a frame here: the main area is its ground alone.
    let at_rest = [Some(Part::TitleBar), None, Some(Part::Sidebar)];
    assert_eq!(parts(None), at_rest);
    let with_a_tooltip = [&at_rest[..], &[Some(Part::Tooltip)]].concat();
    assert_eq!(parts(Some(Point::new(938.0, 17.0))), with_a_tooltip);
}

#[test]
fn with_the_pointer_anywhere_else_no_tooltip_is_drawn() {
    let given = given();
    for pointer in [None, Some(Point::new(600.0, 17.0))] {
        let mut list = DrawList::new();
        SHOWN.draw(WINDOW, given.context(pointer), &mut list);
        assert!(
            list.rects()
                .all(|(_, color)| color != given.theme.ui.popup_bg)
        );
        let said: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
        assert_eq!(said, [PLACEHOLDER, "flux"], "and no more");
    }
}

#[test]
fn the_button_toggles_the_sidebar_shown_or_hidden() {
    let given = given();
    let on_button = Point::new(938.0, 17.0);
    for root in [SHOWN, HIDDEN] {
        assert_eq!(
            root.hit(WINDOW, given.context(None), on_button),
            Some(Hit::Button(Action::ToggleSidebar))
        );
    }
}

// The one pane of the tab in front, as a hit.
fn the_pane(given: &Given) -> Option<Hit> {
    given.tabs.current_tab().map(|tab| Hit::Pane(tab.focus()))
}

#[test]
fn a_point_on_the_bare_title_bar_hits_nothing_and_one_below_the_rows_the_sidebar() {
    let given = given();
    let hit = |at| SHOWN.hit(WINDOW, given.context(None), at);
    assert_eq!(hit(Point::new(20.0, 20.0)), None);
    assert_eq!(
        hit(Point::new(100.0, 300.0)),
        Some(Hit::Sidebar(SidebarHit::Ground))
    );
}

#[test]
fn a_point_in_the_main_area_hits_the_pane_there() {
    let given = given();
    let in_the_main_area = Point::new(600.0, 300.0);
    assert!(the_pane(&given).is_some());
    for root in [SHOWN, HIDDEN] {
        assert_eq!(
            root.hit(WINDOW, given.context(None), in_the_main_area),
            the_pane(&given)
        );
    }
}

#[test]
fn the_sidebars_row_search_field_and_plus_are_hit_only_while_it_is_shown() {
    let given = given();
    let on_the_row = Point::new(100.0, 80.0);
    let on_the_search = Point::new(100.0, 51.0);
    assert_eq!(
        SHOWN.hit(WINDOW, given.context(None), on_the_row),
        Some(Hit::Sidebar(SidebarHit::Row(0)))
    );
    assert_eq!(
        SHOWN.hit(WINDOW, given.context(None), on_the_search),
        Some(Hit::Sidebar(SidebarHit::Search))
    );
    assert_eq!(
        SHOWN.hit(WINDOW, given.context(None), ON_THE_PLUS),
        Some(Hit::Button(Action::NewTab))
    );
    for at in [on_the_row, on_the_search, ON_THE_PLUS] {
        assert_eq!(
            HIDDEN.hit(WINDOW, given.context(None), at),
            the_pane(&given),
            "the main area is there instead"
        );
    }
}

#[test]
fn the_sidebars_edge_is_hit_from_a_little_way_into_the_main_area_and_not_when_hidden() {
    let given = given();
    let edge = Some(Hit::Sidebar(SidebarHit::Edge));
    for x in [228.0, 230.0, 232.0] {
        let at = Point::new(x, 300.0);
        assert_eq!(SHOWN.hit(WINDOW, given.context(None), at), edge, "{x}");
        assert_eq!(
            HIDDEN.hit(WINDOW, given.context(None), at),
            the_pane(&given),
            "{x}"
        );
    }
    let in_the_title_bar = Point::new(230.0, 20.0);
    assert_eq!(
        SHOWN.hit(WINDOW, given.context(None), in_the_title_bar),
        None
    );
}

#[test]
fn with_the_pointer_on_the_plus_its_tooltip_is_drawn_last() {
    let given = given();
    let mut list = DrawList::new();
    SHOWN.draw(WINDOW, given.context(Some(ON_THE_PLUS)), &mut list);
    let on_top = list.rects().last().map(|(_, color)| color);
    assert_eq!(on_top, Some(given.theme.ui.popup_bg));
    let said: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
    assert_eq!(
        said,
        [PLACEHOLDER, "flux", "New tab"],
        "no key is bound in this keymap"
    );
}

// A window of 1000 by 600 at twice the size: all of it is laid out in 500
// by 300, and drawn twice as large by whoever draws it.
const HALF_THE_WINDOW: Rect = Rect::new(0.0, 0.0, 500.0, 300.0);
const TWICE: Root<'static> = Root { zoom: 2.0, ..SHOWN };

#[test]
fn the_title_bar_keeps_its_size_on_screen_and_the_rest_starts_below_it() {
    let given = given();
    let mut list = DrawList::new();
    TWICE.draw(HALF_THE_WINDOW, given.context(None), &mut list);
    let rects: Vec<Rect> = list.rects().map(|(rect, _)| rect).take(5).collect();
    assert_eq!(
        rects,
        [
            Rect::new(0.0, 0.0, 500.0, 17.0),
            Rect::new(0.0, 16.5, 500.0, 0.5),
            Rect::new(462.0, 1.5, 14.0, 14.0),
            Rect::new(230.0, 17.0, 270.0, 283.0),
            Rect::new(0.0, 17.0, 230.0, 283.0),
        ],
        "the bar, its line, its button's mark, the main area, the sidebar"
    );
    let icons: Vec<Rect> = list.icons().map(|(_, rect, _)| rect).take(1).collect();
    assert_eq!(icons, [Rect::new(465.0, 4.5, 8.0, 8.0)]);
}

#[test]
fn the_title_bars_button_is_pressed_and_marked_where_it_is_drawn() {
    let given = given();
    let context = given.context(None);
    for on_it in [Point::new(462.0, 0.0), Point::new(475.5, 16.5)] {
        assert_eq!(
            TWICE.hit(HALF_THE_WINDOW, context, on_it),
            Some(Hit::Button(Action::ToggleSidebar)),
            "{on_it:?}"
        );
    }
    // The foot's button is 14 points that end 7 short of the bar's end, at
    // this zoom, and 3 from the sidebar's.
    assert_eq!(
        TWICE.hit(HALF_THE_WINDOW, context, Point::new(486.0, 8.0)),
        Some(Hit::Button(Action::ToggleFooter))
    );
    for beside in [
        Point::new(45.0, 8.0),
        Point::new(461.0, 8.0),
        Point::new(477.5, 8.0),
        Point::new(494.0, 8.0),
    ] {
        assert_eq!(
            TWICE.hit(HALF_THE_WINDOW, context, beside),
            None,
            "{beside:?}"
        );
    }
    // Where the button would be were it twice as large.
    let below = Point::new(468.0, 20.0);
    assert_ne!(
        TWICE.hit(HALF_THE_WINDOW, context, below),
        Some(Hit::Button(Action::ToggleSidebar))
    );
    let marked = |root: Root<'_>, at: Point| {
        let mut list = DrawList::new();
        root.draw(HALF_THE_WINDOW, given.context(Some(at)), &mut list);
        list.shaped()
            .any(|(rect, _, _)| rect == Rect::new(462.0, 1.5, 14.0, 14.0))
    };
    let hidden = Root {
        zoom: 2.0,
        ..HIDDEN
    };
    assert!(marked(hidden, Point::new(468.0, 8.0)));
    assert!(!marked(hidden, below));
}

#[test]
fn the_title_bars_tooltip_hangs_from_the_button_as_it_is_drawn() {
    let given = given();
    let mut list = DrawList::new();
    TWICE.draw(
        HALF_THE_WINDOW,
        given.context(Some(Point::new(468.0, 8.0))),
        &mut list,
    );
    let Some((frame, color)) = list.rects().last() else {
        panic!("nothing was drawn");
    };
    assert_eq!(color, given.theme.ui.popup_bg);
    assert_eq!(frame.origin.y, 21.0, "under the title bar, 17 tall here");
}
