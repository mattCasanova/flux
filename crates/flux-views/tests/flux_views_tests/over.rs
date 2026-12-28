// What lies over the whole window: the list of things to do, and the sheet of
// keys.

use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Text};
use flux_font::{Font, Weight};
use flux_math::{Padding, Point, Rect};
use flux_testscene::{Given, SIDEBAR_CHORD, given_tabs};
use flux_views::{
    Choices, Context, Hit, MainArea, Menu, MenuHit, MenuRow, MenuRows, MenuTone, Over, Root,
    Sidebar, SidebarForm, View as _,
};

use crate::helpers::AsContext as _;

const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
const WIDER: Rect = Rect::new(0.0, 0.0, 1200.0, 800.0);
const SIDEBAR: Sidebar = Sidebar::new(SidebarForm::Full, 230.0);
const ROOT: Root<'static> = Root {
    sidebar: &SIDEBAR,
    main_area: &MainArea::new(Padding::NONE),
    window_buttons_width: 78.0,
    foot_is: flux_views::FootIs::Off,
    zoom: 1.0,
};
const SCRIM: Color = Color::new(0.0, 0.0, 0.0, 0.45);
const SAYS: Font = Font::ui(13.0, Weight::Regular);
// 560 wide in the middle of the window, 20 points under the title bar's 34.
const CARD_LEFT: f32 = 220.0;
const CARD_TOP: f32 = 54.0;
const CARD_WIDTH: f32 = 560.0;
// Its lines are 25 tall, five points inside it: the field's, then the rows'.
const ON_THE_FIELD: Point = Point::new(500.0, 70.0);
const ON_THE_SECOND_ROW: Point = Point::new(500.0, 120.0);
const ON_A_TAB_S_ROW: Point = Point::new(100.0, 190.0);
// The sheet's widest row with the tests' measure: "Select text in a
// full-screen app" is 208, then 24 of room, and "Shift+drag" is 65.
const COLUMN: f32 = 297.0;
// Where the sheet's words start in the wider window: 18 points inside it.
const SHEET_LEFT: f32 = 285.0;
// As wide as three columns ask, and too low for two.
const LOW: Rect = Rect::new(0.0, 0.0, 1100.0, 500.0);

#[derive(Debug)]
struct Things(Vec<(&'static str, &'static str)>);

impl MenuRows for Things {
    fn count(&self) -> usize {
        self.0.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow> {
        let (name, keys) = self.0.get(index)?;
        Some(MenuRow {
            icon: Icon::ChevronRight,
            name: (*name).to_owned(),
            typed: 0,
            says: (*keys).into(),
            tone: MenuTone::Plain,
        })
    }
}

fn three() -> Things {
    Things(vec![
        ("New tab", "Cmd+T"),
        ("Split right", "Cmd+Enter"),
        ("Quit Flux", "Cmd+Q"),
    ])
}

fn many() -> Things {
    Things(vec![("Do a thing", ""); 12])
}

struct Scene<'a> {
    given: Given,
    menu: Menu,
    things: &'a Things,
    looked_for: &'a str,
    title: &'a str,
    shows_through: bool,
}

impl<'a> Scene<'a> {
    fn of(things: &'a Things) -> Self {
        let mut menu = Menu::default();
        menu.fit(9, things.count());
        Self {
            given: given_tabs(3, 1),
            menu,
            things,
            looked_for: "",
            title: "COMMANDS",
            shows_through: false,
        }
    }

    fn context(&self, pointer: Option<Point>) -> Context<'_> {
        Context {
            over: Some(Over::Choices(Choices {
                menu: &self.menu,
                rows: self.things,
                title: self.title,
                looked_for: self.looked_for,
                shows_through: self.shows_through,
            })),
            has_keyboard: None,
            ..self.given.context(pointer)
        }
    }

    fn drawn_in(&self, window: Rect, pointer: Option<Point>) -> DrawList {
        let mut list = DrawList::new();
        ROOT.draw(window, self.context(pointer), &mut list);
        list
    }

    fn drawn(&self) -> DrawList {
        self.drawn_in(WINDOW, None)
    }

    fn hit(&self, at: Point) -> Option<Hit> {
        ROOT.hit(WINDOW, self.context(None), at)
    }
}

fn sheet(given: &Given, pointer: Option<Point>) -> Context<'_> {
    Context {
        over: Some(Over::Sheet),
        has_keyboard: None,
        ..given.context(pointer)
    }
}

fn sheet_drawn(given: &Given, window: Rect) -> DrawList {
    let mut list = DrawList::new();
    ROOT.draw(window, sheet(given, None), &mut list);
    list
}

// The card: the last ground in the menus' color.
fn card(list: &DrawList, given: &Given) -> Option<Rect> {
    let grounds = list
        .rects()
        .filter(|(_, color)| *color == given.theme.ui.popup_bg);
    grounds.last().map(|(rect, _)| rect)
}

fn said(list: &DrawList, what: &str) -> Option<Text> {
    list.texts().find(|text| text.content == what).cloned()
}

fn says(list: &DrawList, what: &str) -> bool {
    said(list, what).is_some()
}

#[test]
fn a_list_of_things_to_do_is_in_the_window_s_middle_near_its_top() {
    let things = three();
    let scene = Scene::of(&things);
    let list = scene.drawn();
    // A field's line, three rows and the keys' line, and five points round them.
    let all = Rect::new(CARD_LEFT, CARD_TOP, CARD_WIDTH, 5.0 * 25.0 + 10.0);
    assert_eq!(card(&list, &scene.given), Some(all));
}

#[test]
fn it_stays_where_it_is_with_fewer_rows() {
    let (three, none) = (three(), Things(Vec::new()));
    let empty = Scene::of(&none);
    let with_none = card(&empty.drawn(), &empty.given);
    let full = Scene::of(&three);
    let with_three = card(&full.drawn(), &full.given);
    let top_left = |card: Option<Rect>| card.map(|card| (card.origin, card.size.width));
    assert_eq!(top_left(with_none), top_left(with_three));
    assert_eq!(
        with_none.map(|card| card.size.height),
        Some(2.0 * 25.0 + 10.0)
    );
}

#[test]
fn all_that_is_under_it_is_dimmed_the_title_bar_too() {
    let things = three();
    let scene = Scene::of(&things);
    let list = scene.drawn();
    let rects: Vec<(Rect, Color)> = list.rects().collect();
    let scrim = rects.iter().position(|rect| *rect == (WINDOW, SCRIM));
    let ground = rects
        .iter()
        .rposition(|(_, color)| *color == scene.given.theme.ui.popup_bg);
    assert!(scrim.is_some(), "the whole window is dimmed");
    assert!(scrim < ground, "and the card is not");
    let dims = rects.iter().filter(|(_, color)| *color == SCRIM).count();
    assert_eq!(dims, 1);
}

// A list of themes: the window under it is what is being chosen.
#[test]
fn one_that_shows_through_dims_nothing_and_is_drawn_and_pressed_as_any() {
    let things = three();
    let dimmed = Scene::of(&things);
    let clear = Scene {
        shows_through: true,
        ..Scene::of(&things)
    };
    let list = clear.drawn();
    assert_eq!(list.rects().filter(|(_, color)| *color == SCRIM).count(), 0);
    let texts = |drawn: &DrawList| -> Vec<String> {
        drawn.texts().map(|text| text.content.clone()).collect()
    };
    // The same but for its last line, which says what its keys do here.
    let (said, as_any) = (texts(&list), texts(&dimmed.drawn()));
    let keys = said.len() - 1;
    assert_eq!(said[..keys], as_any[..keys]);
    assert_eq!(
        said[keys],
        "\u{2191} \u{2193} to preview    enter to keep    esc to put back"
    );
    assert_eq!(list.rects().count() + 1, dimmed.drawn().rects().count());
}

#[test]
fn each_thing_is_in_flux_s_own_face_with_its_keys_at_the_right() {
    let things = three();
    let scene = Scene::of(&things);
    let list = scene.drawn();
    let name = said(&list, "Split right").expect("its name");
    assert_eq!(
        name.font, SAYS,
        "no command to type: not the terminal's face"
    );
    // After five points of card, eight of row, an icon of 14 and eight more.
    let keys = said(&list, "Cmd+Enter").expect("its keys");
    let right = CARD_LEFT + CARD_WIDTH - 5.0 - 8.0;
    assert_eq!(
        (name.origin.x, keys.origin.x),
        (CARD_LEFT + 5.0 + 8.0 + 14.0 + 8.0, right - 9.0 * 6.5)
    );
    assert_eq!(keys.color, scene.given.theme.ui.input_dim);
    let icons = list
        .icons()
        .filter(|(icon, _, _)| *icon == Icon::ChevronRight);
    assert_eq!(icons.count(), 3);
}

#[test]
fn its_field_says_what_to_do_until_something_is_typed() {
    let things = three();
    let mut scene = Scene::of(&things);
    let empty = scene.drawn();
    assert!(says(&empty, "type to search"));
    assert!(says(&empty, "COMMANDS"), "all in view: no count");
    assert!(empty.icons().any(|(icon, _, _)| icon == Icon::Search));
    scene.looked_for = "spl";
    let typed = scene.drawn();
    assert!(says(&typed, "spl"));
    assert!(!says(&typed, "type to search"));
    assert!(says(
        &typed,
        "\u{2191} \u{2193} to navigate    enter to run    esc to dismiss"
    ));
}

#[test]
fn where_not_all_are_in_view_the_title_counts_from_the_first() {
    let things = many();
    let mut scene = Scene::of(&things);
    assert!(says(&scene.drawn(), "COMMANDS \u{b7} 1 of 12"));
    scene.menu.choose(3);
    scene.menu.fit(9, 12);
    assert!(says(&scene.drawn(), "COMMANDS \u{b7} 4 of 12"));
    let context = scene.context(None);
    assert_eq!(ROOT.over_rows_in_view(WINDOW, context), Some(9));
}

#[test]
fn a_window_with_no_room_for_a_row_shows_no_list() {
    let things = three();
    let scene = Scene::of(&things);
    let low = Rect::new(0.0, 0.0, 1000.0, 120.0);
    assert_eq!(ROOT.over_rows_in_view(low, scene.context(None)), None);
    assert_eq!(card(&scene.drawn_in(low, None), &scene.given), None);
    let short = Rect::new(0.0, 0.0, 1000.0, 160.0);
    assert_eq!(ROOT.over_rows_in_view(short, scene.context(None)), Some(1));
}

#[test]
fn a_narrow_window_has_it_as_wide_as_there_is_room_for() {
    let things = three();
    let scene = Scene::of(&things);
    let narrow = Rect::new(0.0, 0.0, 400.0, 600.0);
    let card = card(&scene.drawn_in(narrow, None), &scene.given).expect("a card");
    assert_eq!((card.origin.x, card.size.width), (4.0, 392.0));
}

#[test]
fn a_press_lands_on_a_row_or_on_the_card_and_on_nothing_under_it() {
    let things = three();
    let scene = Scene::of(&things);
    assert_eq!(
        scene.hit(ON_THE_SECOND_ROW),
        Some(Hit::Menu(MenuHit::Row(1)))
    );
    assert_eq!(scene.hit(ON_THE_FIELD), Some(Hit::Menu(MenuHit::Ground)));
    assert_eq!(scene.hit(ON_A_TAB_S_ROW), None, "a tab's row is under it");
    assert_eq!(scene.hit(Point::new(500.0, 500.0)), None, "a pane is");
    assert_eq!(
        scene.hit(Point::new(180.0, 17.0)),
        None,
        "the title bar's button is"
    );
}

#[test]
fn nothing_under_it_marks_the_pointer() {
    let things = three();
    let scene = Scene::of(&things);
    let bare = Context {
        over: None,
        ..scene.context(Some(ON_A_TAB_S_ROW))
    };
    let mut without = DrawList::new();
    ROOT.draw(WINDOW, bare, &mut without);
    assert!(
        says(&without, "Terminal"),
        "a row's card, with nothing over it"
    );
    assert!(without.icons().any(|(icon, _, _)| icon == Icon::X));
    let with = scene.drawn_in(WINDOW, Some(ON_A_TAB_S_ROW));
    assert!(!says(&with, "Terminal"));
    assert!(!with.icons().any(|(icon, _, _)| icon == Icon::X));
}

#[test]
fn the_row_under_the_pointer_is_washed() {
    let things = three();
    let scene = Scene::of(&things);
    let ui = &scene.given.theme.ui;
    let faint = ui.popup_bg.between(ui.popup_selected_bg);
    let washed = |list: &DrawList| list.rects().filter(|(_, color)| *color == faint).count();
    assert_eq!(washed(&scene.drawn()), 0);
    assert_eq!(washed(&scene.drawn_in(WINDOW, Some(ON_THE_SECOND_ROW))), 1);
}

#[test]
fn the_sheet_is_in_the_window_s_middle_with_every_action_under_its_group() {
    let given = given_tabs(1, 0);
    let list = sheet_drawn(&given, WIDER);
    // Two columns and the room between, 21 lines under the title and two for
    // the foot, and 18 points round them, in the 766 under the title bar.
    let all = Rect::new(
        267.0,
        154.0,
        2.0 * COLUMN + 36.0 + 36.0,
        30.0 + 23.0 * 20.0 + 36.0,
    );
    assert_eq!(card(&list, &given), Some(all));
    let title = said(&list, "Keyboard shortcuts").expect("a title");
    assert_eq!(title.font, Font::ui(15.0, Weight::Semibold));
    // In the middle of its line of 30, which starts 18 inside the card.
    assert_eq!(title.origin, Point::new(SHEET_LEFT, 154.0 + 18.0 + 5.0));
    for heading in ["Tabs", "Panes", "Edit", "View", "Input box"] {
        let heading = said(&list, heading).expect("a heading");
        assert_eq!(heading.color, given.theme.ui.accent);
    }
    for action in flux_keys::Action::ALL {
        assert!(says(&list, action.label()), "{action:?}");
    }
    assert!(says(&list, "Search history"));
}

#[test]
fn a_row_s_keys_end_at_its_column_s_right_and_an_action_with_none_has_a_dash() {
    let given = given_tabs(1, 0);
    let list = sheet_drawn(&given, WIDER);
    let label = SIDEBAR_CHORD.to_label();
    let keys = said(&list, &label).expect("the sidebar's keys");
    let name = said(&list, "Toggle sidebar").expect("its name");
    // The second column starts a column and 36 points after the first.
    let wide = 6.5 * f32::from(u8::try_from(label.chars().count()).expect("a short label"));
    let second = SHEET_LEFT + COLUMN + 36.0;
    assert_eq!(
        (name.origin.x, keys.origin),
        (second, Point::new(second + COLUMN - wide, name.origin.y))
    );
    assert_eq!(keys.color, given.theme.ui.input_dim);
    let unbound = list
        .texts()
        .filter(|text| text.content == "\u{2014}")
        .count();
    assert_eq!(unbound, flux_keys::Action::ALL.len() - 1);
}

#[test]
fn its_foot_says_how_to_close_it_and_names_the_palette_s_keys_where_it_has_any() {
    let given = given_tabs(1, 0);
    assert!(says(&sheet_drawn(&given, WIDER), "Esc closes"));
    let with_keys = Given {
        keymap: flux_keys::Keymap::defaults_for(true),
        ..given_tabs(1, 0)
    };
    let foot = "Esc closes \u{b7} Cmd+Shift+P runs any of these by name";
    assert!(says(&sheet_drawn(&with_keys, WIDER), foot));
}

#[test]
fn a_low_window_has_the_sheet_in_more_columns() {
    let given = given_tabs(1, 0);
    let columns = |window: Rect| {
        let list = sheet_drawn(&given, window);
        let mut lefts: Vec<f32> = ["Tabs", "Panes", "Edit", "View", "Input box"]
            .iter()
            .filter_map(|heading| said(&list, heading))
            .map(|heading| heading.origin.x)
            .collect();
        lefts.sort_by(f32::total_cmp);
        lefts.dedup();
        lefts.len()
    };
    assert_eq!(columns(WIDER), 2);
    assert_eq!(columns(LOW), 3);
}

#[test]
fn what_of_the_sheet_a_window_has_no_room_for_is_left_off_and_none_is_past_its_card() {
    let given = given_tabs(1, 0);
    let small = Rect::new(0.0, 0.0, 500.0, 300.0);
    let list = sheet_drawn(&given, small);
    let card = card(&list, &given).expect("a card");
    assert!(card.origin.x >= 4.0 && card.right() <= 496.0);
    assert!(card.origin.y >= 38.0 && card.bottom() <= 296.0);
    let scrim = list.rects().position(|rect| rect == (small, SCRIM));
    let after: Vec<&Text> = list.texts().collect();
    assert!(scrim.is_some());
    assert!(says(&list, "Keyboard shortcuts"));
    assert!(!says(&list, "Quit Flux"), "there is no room so far down");
    let foot = said(&list, "Esc closes").expect("how to close it, whatever is left off");
    assert_eq!(
        foot.origin.y + 20.0 - 2.0,
        card.bottom() - 18.0,
        "on its last line"
    );
    let sheet_s = after.iter().filter(|text| card.contains(text.origin));
    for text in sheet_s {
        assert!(text.origin.y + 13.0 <= card.bottom(), "{}", text.content);
    }
}

#[test]
fn the_sheet_is_its_own_to_press_and_nothing_under_it_is() {
    let given = given_tabs(3, 1);
    let hit = |at: Point| ROOT.hit(WIDER, sheet(&given, None), at);
    assert_eq!(
        hit(Point::new(600.0, 400.0)),
        Some(Hit::Menu(MenuHit::Ground))
    );
    assert_eq!(hit(ON_A_TAB_S_ROW), None);
    assert_eq!(hit(Point::new(1100.0, 700.0)), None);
}

#[test]
fn the_sheet_casts_a_shadow_on_what_is_dimmed_under_it() {
    let given = given_tabs(1, 0);
    let list = sheet_drawn(&given, Rect::new(0.0, 0.0, 1200.0, 800.0));
    let frame = card(&list, &given).expect("a card");
    let cast: Vec<Rect> = list.shadows().map(|(rect, ..)| rect).collect();
    assert_eq!(cast, [frame]);
}
