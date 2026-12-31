// The row under the pointer: the buttons that float over it, and the card
// beside the sidebar that says all its tab is.

use std::time::Instant;

use flux_drawlist::{DrawList, Icon, Text};
use flux_math::{Padding, Point, Rect};
use flux_mux::{PaneId, Tab};
use flux_paneframe::{Changed, HiddenBytes, PaneFrame};
use flux_testscene::{Given, given_tabs};
use flux_views::{
    BoxMenu, BoxShown, Context, FootSays, Frames, Hit, MainArea, Root, RowSays, Sidebar,
    SidebarForm, SidebarHit, View as _,
};

use crate::helpers::AsContext as _;

const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
const SIDEBAR: Sidebar = Sidebar::new(SidebarForm::Full, 230.0);
const ROOT: Root<'static> = Root {
    sidebar: &SIDEBAR,
    main_area: &MainArea::new(Padding::NONE),
    window_buttons_width: 78.0,
    foot_is: flux_views::FootIs::Off,
    zoom: 1.0,
};
// The third row is from 166 to 210 down, and ends 224 across.
const ON_THE_THIRD_ROW: Point = Point::new(100.0, 190.0);
// Three points inside its top right corner: two buttons of 20 a side, a
// point inside it. The one for the rest of its tab, then the close.
const BUTTONS: Rect = Rect::new(179.0, 169.0, 42.0, 22.0);
const ON_ITS_MORE: Point = Point::new(190.0, 180.0);
const ON_ITS_CLOSE: Point = Point::new(210.0, 180.0);
// Six points from the sidebar, level with the row.
const CARD_LEFT: f32 = 236.0;

// Whoever keeps the shells, saying one thing of every tab.
#[derive(Debug, Default)]
struct Says {
    row: RowSays,
    foot: FootSays,
}

impl Frames for Says {
    fn frame(&self, _: PaneId) -> Option<&PaneFrame> {
        None
    }

    fn input_box(&self, _: PaneId) -> Option<BoxShown<'_>> {
        None
    }

    fn menu(&self, _: PaneId) -> Option<BoxMenu<'_>> {
        None
    }

    fn running_since(&self, _: PaneId) -> Option<Instant> {
        None
    }

    fn row(&self, _: &Tab) -> RowSays {
        self.row.clone()
    }

    fn foot(&self, _: PaneId) -> FootSays {
        self.foot.clone()
    }

    fn page(&self, _: PaneId) -> Option<flux_views::PageShown<'_>> {
        None
    }
}

fn hidden(text: &str) -> HiddenBytes {
    text.as_bytes().to_vec().into()
}

// In a repository, with a command that runs.
fn building() -> Says {
    Says {
        row: RowSays {
            command: Some(hidden("cargo build")),
            branch: Some(hidden("main")),
            ..RowSays::default()
        },
        foot: FootSays {
            folder: Some(hidden("/Users/someone/src/orbit")),
            branch: Some(hidden("main")),
            changes: Some(Changed {
                files: 3,
                added: 58,
                removed: 9,
                and_more: false,
            }),
        },
    }
}

fn three() -> Given {
    given_tabs(3, 1)
}

fn drawn_in(window: Rect, given: &Given, says: &Says, pointer: Option<Point>) -> DrawList {
    let mut list = DrawList::new();
    let context = Context {
        frames: says,
        ..given.context(pointer)
    };
    ROOT.draw(window, context, &mut list);
    list
}

fn drawn(given: &Given, says: &Says, pointer: Option<Point>) -> DrawList {
    drawn_in(WINDOW, given, says, pointer)
}

// The card's ground: the one outlined rect beside the sidebar.
fn card(list: &DrawList, given: &Given) -> Option<Rect> {
    let mut grounds = list
        .rects()
        .filter(|(rect, color)| *color == given.theme.ui.popup_bg && rect.origin.x >= CARD_LEFT);
    let ground = grounds.next().map(|(rect, _)| rect);
    assert_eq!(grounds.next(), None, "one card");
    ground
}

fn on_the_card(list: &DrawList, card: Rect) -> Vec<&Text> {
    list.texts()
        .filter(|text| card.contains(text.origin))
        .collect()
}

fn hit(given: &Given, says: &Says, at: Point) -> Option<Hit> {
    let context = Context {
        frames: says,
        ..given.context(None)
    };
    ROOT.hit(WINDOW, context, at)
}

#[test]
fn the_row_under_the_pointer_has_a_close_button_over_its_top_right_corner() {
    let given = three();
    let says = Says::default();
    let ui = &given.theme.ui;
    let list = drawn(&given, &says, Some(ON_THE_THIRD_ROW));
    let boxes: Vec<_> = list
        .rects()
        .filter(|(rect, color)| *color == ui.popup_bg && rect.origin.x < CARD_LEFT)
        .collect();
    assert_eq!(boxes, [(BUTTONS, ui.popup_bg)]);
    let close: Vec<_> = list.icons().filter(|(icon, ..)| *icon == Icon::X).collect();
    let place = Rect::new(204.0, 174.0, 12.0, 12.0);
    assert_eq!(close, [(Icon::X, place, ui.tab_text)]);
    let none = drawn(&given, &says, None);
    assert!(none.icons().all(|(icon, ..)| icon != Icon::X));
}

#[test]
fn the_close_button_is_washed_under_the_pointer_and_is_a_place_of_its_own() {
    let given = three();
    let says = Says::default();
    let ui = &given.theme.ui;
    let wash = ui.tab_text.with_alpha(0.18);
    let cell = Rect::new(200.0, 170.0, 20.0, 20.0);
    let washed = |pointer| {
        let list = drawn(&given, &says, Some(pointer));
        list.rects().any(|at| at == (cell, wash))
    };
    assert!(washed(ON_ITS_CLOSE));
    assert!(!washed(ON_THE_THIRD_ROW));
    let part = |at| hit(&given, &says, at);
    assert_eq!(part(ON_ITS_CLOSE), Some(Hit::Sidebar(SidebarHit::Close(2))));
    for (x, y) in [(200.0, 170.0), (219.9, 189.9)] {
        let close = Some(Hit::Sidebar(SidebarHit::Close(2)));
        assert_eq!(part(Point::new(x, y)), close, "{x}, {y}");
    }
    // The box's own edge, and all else of the row, are the row's.
    for (x, y) in [
        (178.5, 180.0),
        (220.5, 180.0),
        (210.0, 191.5),
        (100.0, 190.0),
    ] {
        let row = Some(Hit::Sidebar(SidebarHit::Row(2)));
        assert_eq!(part(Point::new(x, y)), row, "{x}, {y}");
    }
    assert!(Hit::Sidebar(SidebarHit::Close(2)).shows_the_pointer());
}

#[test]
fn the_button_for_the_rest_is_before_the_close_and_is_a_place_of_its_own() {
    let given = three();
    let says = Says::default();
    let ui = &given.theme.ui;
    let cell = Rect::new(180.0, 170.0, 20.0, 20.0);
    let list = drawn(&given, &says, Some(ON_ITS_MORE));
    let wash = ui.tab_text.with_alpha(0.18);
    assert!(list.rects().any(|at| at == (cell, wash)));
    let dots = list
        .icons()
        .filter(|(icon, ..)| *icon == Icon::EllipsisVertical);
    let place = Rect::new(184.0, 174.0, 12.0, 12.0);
    assert_eq!(
        dots.collect::<Vec<_>>(),
        [(Icon::EllipsisVertical, place, ui.tab_text)]
    );
    let more = Some(Hit::Sidebar(SidebarHit::More(2)));
    for (x, y) in [(190.0, 180.0), (180.0, 170.0), (199.9, 189.9)] {
        assert_eq!(hit(&given, &says, Point::new(x, y)), more, "{x}, {y}");
    }
    assert!(Hit::Sidebar(SidebarHit::More(2)).shows_the_pointer());
}

// By its tab's number, wherever the pointer is: its menu hangs from it.
#[test]
fn the_button_for_the_rest_is_found_by_its_tab() {
    let given = three();
    let says = Says::default();
    let context = Context {
        frames: &says,
        ..given.context(None)
    };
    let third = Rect::new(180.0, 170.0, 20.0, 20.0);
    assert_eq!(ROOT.more_button(WINDOW, context, 2), Some(third));
    let first = Rect::new(180.0, 78.0, 20.0, 20.0);
    assert_eq!(ROOT.more_button(WINDOW, context, 0), Some(first));
    assert_eq!(ROOT.more_button(WINDOW, context, 3), None, "no such tab");
    let rail = Root {
        sidebar: &Sidebar::new(SidebarForm::Rail, 230.0),
        ..ROOT
    };
    assert_eq!(rail.more_button(WINDOW, context, 2), None, "a closed rail");
}

#[test]
fn a_row_with_no_room_beside_its_icon_has_no_button() {
    let given = three();
    let says = Says::default();
    let narrow = Sidebar::new(SidebarForm::Full, 60.0);
    let bounds = Rect::new(0.0, 34.0, 60.0, 566.0);
    let on_the_row = Point::new(40.0, 180.0);
    let context = Context {
        frames: &says,
        ..given.context(Some(on_the_row))
    };
    let mut list = DrawList::new();
    narrow.draw(bounds, context, &mut list);
    assert!(list.icons().all(|(icon, ..)| icon != Icon::X));
    let row = Some(Hit::Sidebar(SidebarHit::Row(2)));
    assert_eq!(narrow.hit(bounds, context, on_the_row), row);
}

// A letter of the 13 points is 6.5 wide and one of the 11.5 is 5.75; the
// terminal's face is 8. The widest line is the last: an icon and its room,
// 17, `Terminal`, 16 before the count and the count's ten letters, 136.5.
// That is under the least a card is wide.
#[test]
fn the_card_is_beside_the_sidebar_level_with_its_row_and_says_all_of_the_tab() {
    let given = three();
    let says = building();
    let ui = &given.theme.ui;
    let list = drawn(&given, &says, Some(ON_THE_THIRD_ROW));
    let frame = Rect::new(CARD_LEFT, 166.0, 180.0, 112.0);
    assert_eq!(card(&list, &given), Some(frame));
    let said: Vec<(&str, f32)> = on_the_card(&list, frame)
        .into_iter()
        .map(|text| (text.content.as_str(), text.origin.x))
        .collect();
    assert_eq!(
        said,
        [
            ("~/src/orbit", 265.0),
            ("main", 265.0),
            ("cargo build", 265.0),
            ("Terminal", 265.0),
            ("3 \u{b7} ", 346.5),
            ("+58 ", 369.5),
            ("\u{2212}9", 392.5),
        ]
    );
    let icons: Vec<_> = list
        .icons()
        .filter(|(_, place, _)| frame.contains(place.origin))
        .map(|(icon, place, color)| (icon, place.origin, color))
        .collect();
    assert_eq!(
        icons,
        [
            (Icon::FolderFilled, Point::new(248.0, 183.0), ui.input_text),
            (Icon::GitBranch, Point::new(248.0, 205.0), ui.input_text),
            (Icon::ChevronRight, Point::new(248.0, 227.0), ui.input_text),
            (Icon::SquareTerminal, Point::new(248.0, 249.0), ui.input_dim),
        ]
    );
}

#[test]
fn the_card_is_drawn_after_all_else_and_goes_with_the_pointer() {
    let given = three();
    let says = building();
    let on_the_row = drawn(&given, &says, Some(ON_THE_THIRD_ROW));
    let said_last = on_the_row.texts().last().map(|text| text.content.as_str());
    assert_eq!(said_last, Some("\u{2212}9"));
    let on_the_plus = Point::new(24.0, 51.0);
    let under_the_rows = Point::new(100.0, 400.0);
    for elsewhere in [None, Some(under_the_rows), Some(on_the_plus)] {
        let without = drawn(&given, &says, elsewhere);
        assert_eq!(card(&without, &given), None, "{elsewhere:?}");
    }
    // On the row's own button it stays.
    let on_the_button = drawn(&given, &says, Some(ON_ITS_CLOSE));
    assert!(card(&on_the_button, &given).is_some());
}

#[test]
fn a_tab_whose_shell_has_said_nothing_has_its_folder_and_what_it_is() {
    let given = three();
    let list = drawn(&given, &Says::default(), Some(ON_THE_THIRD_ROW));
    let frame = Rect::new(CARD_LEFT, 166.0, 180.0, 68.0);
    assert_eq!(card(&list, &given), Some(frame));
    let said: Vec<&str> = on_the_card(&list, frame)
        .into_iter()
        .map(|text| text.content.as_str())
        .collect();
    assert_eq!(said, ["~/flux", "Terminal"]);
}

#[test]
fn a_program_s_title_is_said_dim_in_the_terminal_s_face_before_what_runs() {
    let given = three();
    let mut says = building();
    says.row.title = Some(hidden("Fix the parser"));
    let list = drawn(&given, &says, Some(ON_THE_THIRD_ROW));
    let frame = Rect::new(CARD_LEFT, 166.0, 180.0, 134.0);
    assert_eq!(card(&list, &given), Some(frame));
    let texts = on_the_card(&list, frame);
    let title = texts[2];
    assert_eq!(title.content, "Fix the parser");
    assert_eq!(title.origin.x, 248.0, "it has no icon");
    assert_eq!(title.color, given.theme.ui.input_dim);
    assert_eq!(title.font.face, flux_font::Face::Mono);
    assert_eq!(texts[3].content, "cargo build");
}

// The old Flux's: these are the program's words, and not Flux's.
#[test]
fn a_program_s_line_of_what_it_is_doing_is_said_in_quotes_after_what_runs() {
    let given = three();
    let mut says = building();
    says.row.doing = Some(hidden("  running tests\nand more"));
    let list = drawn(&given, &says, Some(ON_THE_THIRD_ROW));
    let frame = Rect::new(CARD_LEFT, 166.0, 180.0, 134.0);
    assert_eq!(card(&list, &given), Some(frame));
    let texts = on_the_card(&list, frame);
    assert_eq!(texts[2].content, "cargo build");
    let doing = texts[3];
    assert_eq!(doing.content, "\u{201c}running tests\u{201d}");
    assert_eq!(doing.origin.x, 248.0, "it has no icon");
    assert_eq!(doing.color, given.theme.ui.input_text);
    assert_eq!(doing.font.face, flux_font::Face::Ui);
    assert_eq!(texts[4].content, "Terminal");
    says.row.doing = Some(hidden(" \n"));
    let blank = drawn(&given, &says, Some(ON_THE_THIRD_ROW));
    assert_eq!(on_the_card(&blank, frame)[3].content, "Terminal");
}

// The most a card is wide is 380, with 12 inside each edge.
#[test]
fn a_long_branch_is_cut_at_the_card_s_most_width_and_a_folder_keeps_its_last_names() {
    let given = three();
    let mut says = building();
    let long = "feature/".repeat(12);
    says.foot.branch = Some(hidden(&long));
    says.foot.folder = Some(hidden(&format!(
        "/Users/someone/{}src/orbit",
        "deep/".repeat(20)
    )));
    let list = drawn(&given, &says, Some(ON_THE_THIRD_ROW));
    let frame = card(&list, &given).expect("a card");
    assert_eq!(frame.size.width, 380.0);
    let texts = on_the_card(&list, frame);
    let [folder, branch] = [texts[0], texts[1]].map(|text| text.content.as_str());
    assert!(folder.starts_with('\u{2026}') && folder.ends_with("/src/orbit"));
    assert!(branch.starts_with("feature/") && branch.ends_with('\u{2026}'));
    // 356 points, less the icon's 17 before the branch.
    assert!(folder.chars().count() <= 54, "{folder}");
    assert!(branch.chars().count() <= 52, "{branch}");
}

#[test]
fn a_card_stays_inside_the_window_and_is_left_out_where_it_has_no_room() {
    let given = given_tabs(11, 0);
    let says = Says::default();
    // The eleventh row is from 534 down: a card of 68 points ends at 596.
    let on_the_last = Point::new(100.0, 550.0);
    let list = drawn(&given, &says, Some(on_the_last));
    let frame = Rect::new(CARD_LEFT, 528.0, 180.0, 68.0);
    assert_eq!(card(&list, &given), Some(frame));
    // 180 points and 4 from the window's edge: 420 across is the least.
    let narrow = |width| Rect::new(0.0, 0.0, width, 600.0);
    let in_a_window = |width| {
        card(
            &drawn_in(narrow(width), &given, &says, Some(on_the_last)),
            &given,
        )
    };
    assert!(in_a_window(420.0).is_some());
    assert_eq!(in_a_window(419.0), None);
}

// The count is whole or left off: it is left off where it would take more
// than half the card.
#[test]
fn a_count_that_would_take_half_the_card_is_left_off() {
    let given = three();
    let mut says = building();
    says.foot.changes = Some(Changed {
        files: 123_456,
        added: 12_345_678,
        removed: 12_345_678,
        and_more: true,
    });
    let narrow = Rect::new(0.0, 0.0, 430.0, 600.0);
    let list = drawn_in(narrow, &given, &says, Some(ON_THE_THIRD_ROW));
    let frame = card(&list, &given).expect("a card");
    let texts = on_the_card(&list, frame);
    assert_eq!(
        texts.last().map(|text| text.content.as_str()),
        Some("Terminal")
    );
}

#[test]
fn the_card_casts_a_shadow_and_with_no_card_there_is_none() {
    let given = three();
    let says = building();
    let list = drawn(&given, &says, Some(ON_THE_THIRD_ROW));
    let frame = card(&list, &given).expect("a card");
    let cast: Vec<Rect> = list.shadows().map(|(rect, ..)| rect).collect();
    assert_eq!(cast, [frame]);
    assert_eq!(drawn(&given, &says, None).shadows().count(), 0);
}
