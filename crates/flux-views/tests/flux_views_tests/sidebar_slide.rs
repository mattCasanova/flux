use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flux_drawlist::{DrawList, Icon, Item};
use flux_keys::Action;
use flux_math::{Padding, Point, Rect};
use flux_mux::{Mux, Tab};
use flux_notices::Notice;
use flux_testscene::{Given, HOME, given_tabs};
use flux_views::{Context, Hit, MainArea, Root, Sidebar, SidebarForm, SidebarHit, View};

use crate::helpers::AsContext as _;

const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
const MAIN: Rect = Rect::new(48.0, 34.0, 952.0, 566.0);
const TRAVEL: Duration = Duration::from_millis(170);
const FULL: f32 = 230.0;
// At half its time a rail is seven eighths of the way open.
const AT_HALF_TIME: f32 = 48.0 + 182.0 * 0.875;
const MAIN_AREA: MainArea = MainArea::new(Padding::NONE);
const ON_THE_PLUS: Point = Point::new(24.0, 51.0);
const ON_THE_FIELD: Point = Point::new(100.0, 51.0);
// Under the rows, over the pane once the rail is open.
const ON_THE_BLANK: Point = Point::new(150.0, 400.0);
const LONG: &str = "a-folder-with-a-name-far-longer-than-any-sidebar-is-wide";

const fn root(sidebar: &Sidebar) -> Root<'_> {
    Root {
        sidebar,
        main_area: &MAIN_AREA,
        window_buttons_width: 78.0,
        foot_is: flux_views::FootIs::Off,
        zoom: 1.0,
    }
}

// Pointed at from `t0`.
fn opening(t0: Instant) -> Sidebar {
    let mut sidebar = Sidebar::new(SidebarForm::Rail, FULL);
    assert!(sidebar.aim(true, t0));
    sidebar
}

fn at(given: &Given, now: Instant) -> Context<'_> {
    Context {
        now,
        ..given.context(None)
    }
}

fn drawn(sidebar: &Sidebar, context: Context<'_>) -> DrawList {
    let mut list = DrawList::new();
    root(sidebar).draw(WINDOW, context, &mut list);
    list
}

fn panel(list: &DrawList, given: &Given) -> Rect {
    list.rects()
        .find(|&(_, color)| color == given.theme.ui.tab_bg)
        .map_or_else(|| panic!("no panel is drawn"), |(rect, _)| rect)
}

fn hit(sidebar: &Sidebar, given: &Given, now: Instant, point: Point) -> Option<Hit> {
    root(sidebar).hit(WINDOW, at(given, now), point)
}

fn the_pane(given: &Given) -> Option<Hit> {
    given.tabs.current_tab().map(Tab::focus).map(Hit::Pane)
}

fn close_to(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-3
}

#[test]
fn a_rail_pointed_at_slides_to_its_full_width_and_the_main_area_stays() {
    let given = given_tabs(3, 1);
    let t0 = Instant::now();
    let sidebar = opening(t0);
    let room = root(&sidebar).panes_room(WINDOW);
    assert_eq!(room, MAIN);
    for (now, width) in [
        (t0, 48.0),
        (t0 + TRAVEL / 2, AT_HALF_TIME),
        (t0 + TRAVEL, FULL),
    ] {
        let list = drawn(&sidebar, at(&given, now));
        let panel = panel(&list, &given);
        assert_eq!((panel.origin.x, panel.origin.y), (0.0, 34.0));
        assert!(close_to(panel.size.width, width), "{panel:?}, not {width}");
        assert!(
            list.rects()
                .any(|(rect, color)| rect == MAIN && color == given.theme.background)
        );
    }
    assert!((sidebar.room() - 48.0).abs() < f32::EPSILON);
}

#[test]
fn an_open_rail_is_over_the_main_area_and_under_a_notice() {
    let given = given_tabs(1, 0);
    let t0 = Instant::now();
    let notice = Notice::warning("no room for another split in a pane so small".repeat(4));
    let list = drawn(
        &opening(t0),
        Context {
            notice: Some(&notice),
            over: None,
            ..at(&given, t0 + TRAVEL)
        },
    );
    let place = |wanted| list.rects().position(|(_, color)| color == wanted);
    let main = list.rects().position(|(rect, _)| rect == MAIN);
    let ui = &given.theme.ui;
    assert!(main.is_some());
    assert!(main < place(ui.tab_bg));
    assert!(place(ui.tab_bg) < place(ui.notice_bg));
}

#[test]
fn the_plus_and_the_field_have_one_place_in_a_rail_and_in_full() {
    let given = given_tabs(1, 0);
    let t0 = Instant::now();
    let sidebar = opening(t0);
    let icon = |list: &DrawList, wanted| {
        list.icons()
            .find(|&(icon, ..)| icon == wanted)
            .map(|(_, rect, _)| rect)
    };
    let full = Sidebar::new(SidebarForm::Full, FULL);
    let in_full = drawn(&full, at(&given, t0));
    let plus = icon(&in_full, Icon::Plus);
    let field = icon(&in_full, Icon::Search);
    assert_eq!(plus, Some(Rect::new(16.0, 43.0, 16.0, 16.0)));
    assert_eq!(field, Some(Rect::new(42.0, 43.0, 16.0, 16.0)));
    for (now, its_field) in [
        (t0, None),
        (t0 + TRAVEL / 6, field),
        (t0 + TRAVEL * 2 / 3, field),
        (t0 + TRAVEL, field),
    ] {
        let list = drawn(&sidebar, at(&given, now));
        assert_eq!(icon(&list, Icon::Plus), plus, "{:?}", now - t0);
        assert_eq!(icon(&list, Icon::Search), its_field, "{:?}", now - t0);
        assert_eq!(
            hit(&sidebar, &given, now, ON_THE_PLUS),
            Some(Hit::Button(Action::NewTab))
        );
    }
    let search = Some(Hit::Sidebar(SidebarHit::Search));
    assert_eq!(hit(&sidebar, &given, t0 + TRAVEL, ON_THE_FIELD), search);
    let at_rest = Sidebar::new(SidebarForm::Rail, FULL);
    assert_eq!(hit(&at_rest, &given, t0, ON_THE_FIELD), the_pane(&given));
}

#[test]
fn the_titles_fade_in_as_it_opens() {
    let given = given_tabs(1, 0);
    let t0 = Instant::now();
    let sidebar = opening(t0);
    let title = |now| {
        drawn(&sidebar, at(&given, now))
            .texts()
            .find(|text| text.content == "flux")
            .map(|text| text.color)
    };
    let ink = given.theme.ui.tab_focused_text;
    assert_eq!(title(t0), None);
    assert_eq!(title(t0 + Duration::from_millis(1)), None, "a trace");
    let half = title(t0 + TRAVEL / 2).map_or(0.0, |color| color.a);
    assert!(close_to(half, 0.875), "{half}");
    assert_eq!(title(t0 + TRAVEL), Some(ink));
}

// What the panel draws comes after its ground and before the end of
// the list, as there is no notice and no tooltip.
#[test]
fn nothing_of_the_panel_shows_past_its_edge_however_long_a_title_is() {
    let mut given = given_tabs(1, 0);
    given.tabs = Mux::new(Some(Path::new(HOME).join(LONG)));
    given.home = Some(PathBuf::from(HOME));
    let t0 = Instant::now();
    let opening = opening(t0);
    let full = Sidebar::new(SidebarForm::Full, FULL);
    for (sidebar, now) in [
        (&opening, t0 + TRAVEL / 4),
        (&opening, t0 + TRAVEL),
        (&full, t0),
    ] {
        let list = drawn(sidebar, at(&given, now));
        let panel = panel(&list, &given);
        let of_the_panel: Vec<(&Item, Option<Rect>)> = list
            .clipped()
            .skip_while(|(_, clip)| *clip != Some(panel))
            .collect();
        assert!(of_the_panel.len() > 6, "{of_the_panel:?}");
        for (item, clip) in &of_the_panel {
            let inside = clip.is_some_and(|clip| clip.right() <= panel.right());
            assert!(inside, "{item:?} shows in {clip:?}, past {panel:?}");
        }
        let title = of_the_panel.iter().find_map(|(item, clip)| match item {
            Item::Text(text) if text.content.starts_with("a-folder") => *clip,
            _ => None,
        });
        let ends = title.map(Rect::right);
        assert!(
            ends.is_some_and(|ends| close_to(ends, panel.right() - 16.0)),
            "a title ends with its row's room: {ends:?} in {panel:?}"
        );
    }
}

#[test]
fn the_blank_of_an_open_rail_is_its_own_and_past_it_is_the_pane() {
    let given = given_tabs(1, 0);
    let t0 = Instant::now();
    let sidebar = opening(t0);
    let ground = Some(Hit::Sidebar(SidebarHit::Ground));
    let open = t0 + TRAVEL;
    assert_eq!(hit(&sidebar, &given, open, ON_THE_BLANK), ground);
    assert_eq!(
        hit(&sidebar, &given, open, Point::new(229.0, 400.0)),
        ground
    );
    let past = Point::new(231.0, 400.0);
    assert_eq!(hit(&sidebar, &given, open, past), the_pane(&given));
    let at_rest = Sidebar::new(SidebarForm::Rail, FULL);
    assert_eq!(hit(&at_rest, &given, t0, ON_THE_BLANK), the_pane(&given));
}

// As the old Flux: the edge goes far between two frames, so a press
// ahead of it is meant for what is coming. On its way closed a rail
// has only what is drawn.
#[test]
fn ahead_of_an_opening_rail_s_edge_a_point_is_already_the_rail_s() {
    let given = given_tabs(1, 0);
    let t0 = Instant::now();
    let mut sidebar = opening(t0);
    let along_the_row = Point::new(200.0, 90.0);
    for (point, part) in [
        (ON_THE_FIELD, SidebarHit::Search),
        (along_the_row, SidebarHit::Row(0)),
        (ON_THE_BLANK, SidebarHit::Ground),
    ] {
        let found = hit(&sidebar, &given, t0, point);
        assert_eq!(found, Some(Hit::Sidebar(part)), "{point:?}");
    }
    let turned = t0 + TRAVEL;
    assert!(sidebar.aim(false, turned));
    let found = hit(&sidebar, &given, turned + TRAVEL / 2, ON_THE_BLANK);
    assert_eq!(found, the_pane(&given), "behind a closing one");
}

// The old Flux's rule: on its way open a rail has its whole width, so
// a pointer that outruns it does not close it, and on its way closed
// only what is drawn, so its far edge does not catch one.
#[test]
fn a_pointer_ahead_of_an_opening_rail_is_on_it_and_one_behind_a_closing_rail_is_not() {
    let t0 = Instant::now();
    let mut sidebar = opening(t0);
    let far = Point::new(220.0, 300.0);
    let reaches = |of: &Sidebar, point, now| root(of).sidebar_reaches(WINDOW, point, now);
    assert!(reaches(&sidebar, far, t0));
    assert!(!reaches(&sidebar, Point::new(231.0, 300.0), t0));
    assert!(
        !reaches(&sidebar, Point::new(24.0, 20.0), t0),
        "the title bar"
    );
    let turned = t0 + TRAVEL;
    assert!(sidebar.aim(false, turned));
    assert!(!reaches(&sidebar, far, turned + TRAVEL / 2));
    assert!(reaches(
        &sidebar,
        Point::new(60.0, 300.0),
        turned + TRAVEL / 2
    ));
    assert!(!reaches(&sidebar, Point::new(60.0, 300.0), turned + TRAVEL));
    let hidden = Sidebar::new(SidebarForm::Hidden { as_rail: true }, FULL);
    assert!(!reaches(&hidden, Point::new(0.0, 300.0), t0));
}

#[test]
fn an_open_rail_stays_while_its_field_has_the_keys_and_closes_when_they_leave() {
    let mut mux = Mux::new(None);
    let t0 = Instant::now();
    let mut sidebar = opening(t0);
    assert!(sidebar.press(SidebarHit::Search, &mut mux));
    assert!(!sidebar.aim(false, t0 + TRAVEL));
    assert!(
        sidebar.press(SidebarHit::Ground, &mut mux),
        "the keys leave"
    );
    assert!(sidebar.aim(false, t0 + TRAVEL));
}

#[test]
fn a_rail_that_does_not_slide_jumps_and_asks_for_no_frame() {
    let given = given_tabs(1, 0);
    let t0 = Instant::now();
    let mut sidebar = Sidebar::new(SidebarForm::Rail, FULL).with_animate(false);
    for (pointed_at, width) in [(true, FULL), (false, 48.0)] {
        assert!(sidebar.aim(pointed_at, t0));
        let list = drawn(&sidebar, at(&given, t0));
        assert_eq!(panel(&list, &given).size.width, width);
        assert_eq!(sidebar.next_frame(), None);
        assert!(!sidebar.tick(t0));
    }
}

#[test]
fn hidden_or_made_full_while_open_a_rail_comes_back_closed() {
    let t0 = Instant::now();
    let closed = Sidebar::new(SidebarForm::Rail, FULL);
    let mut hidden = opening(t0);
    hidden.toggle();
    assert_eq!(hidden.next_frame(), None);
    hidden.toggle();
    assert_eq!(hidden, closed);
    let mut full = opening(t0);
    full.toggle_rail();
    assert_eq!(full, Sidebar::new(SidebarForm::Full, FULL));
    full.toggle_rail();
    assert_eq!(full, closed);
}

#[test]
fn only_a_rail_is_ever_opened() {
    let t0 = Instant::now();
    for form in [
        SidebarForm::Full,
        SidebarForm::Hidden { as_rail: true },
        SidebarForm::Hidden { as_rail: false },
    ] {
        let mut sidebar = Sidebar::new(form, FULL);
        assert!(!sidebar.aim(true, t0));
        assert!(!sidebar.tick(t0));
        assert_eq!(sidebar.next_frame(), None);
        assert_eq!(sidebar, Sidebar::new(form, FULL));
    }
}
