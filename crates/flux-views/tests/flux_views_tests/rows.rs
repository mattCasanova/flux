// What a tab's row says of its shells: the dot on its icon and the dim
// line under its name.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Item, Text};
use flux_font::{CellSize, Font, Measure};
use flux_math::{Point, Rect};
use flux_mux::{Mux, PaneId, Tab, TabId};
use flux_paneframe::PaneFrame;
use flux_testscene::{Given, HOME, HalfItsSize, given_tabs};
use flux_views::{
    BoxMenu, BoxShown, Context, Dot, Frames, Hit, RowSays, Sidebar, SidebarForm, SidebarHit,
    View as _,
};

use crate::helpers::AsContext as _;

const FULL: f32 = 230.0;
const TRAVEL: Duration = Duration::from_millis(170);
const FIRST_ROW: Rect = Rect::new(6.0, 74.0, 218.0, 44.0);
// The icon ends at 32 across and at 104 and 150 down.
const FIRST_DOT: Rect = Rect::new(27.0, 99.0, 8.0, 8.0);
const FIRST_RING: Rect = Rect::new(25.0, 97.0, 12.0, 12.0);
const SECOND_DOT: Rect = Rect::new(27.0, 145.0, 8.0, 8.0);
const SECOND_RING: Rect = Rect::new(25.0, 143.0, 12.0, 12.0);

// Says of each tab what a test has it say, and counts how often it is
// asked.
#[derive(Debug, Default)]
pub(crate) struct Said {
    pub(crate) rows: HashMap<TabId, RowSays>,
    pub(crate) asked: RefCell<Vec<TabId>>,
}

impl Frames for Said {
    fn input_box(&self, _: PaneId) -> Option<BoxShown<'_>> {
        None
    }

    fn menu(&self, _: PaneId) -> Option<BoxMenu<'_>> {
        None
    }

    fn frame(&self, _: PaneId) -> Option<&PaneFrame> {
        None
    }

    fn running_since(&self, _: PaneId) -> Option<Instant> {
        None
    }

    fn row(&self, tab: &Tab) -> RowSays {
        self.asked.borrow_mut().push(tab.id());
        self.rows.get(&tab.id()).cloned().unwrap_or_default()
    }

    fn foot(&self, _: PaneId) -> flux_views::FootSays {
        flux_views::FootSays::default()
    }

    fn page(&self, _: PaneId) -> Option<flux_views::PageShown<'_>> {
        None
    }
}

pub(crate) fn says(command: Option<&str>, branch: Option<&str>, dot: Option<Dot>) -> RowSays {
    let hidden = |text: &str| text.as_bytes().to_vec().into();
    RowSays {
        command: command.map(hidden),
        branch: branch.map(hidden),
        dot,
        ..RowSays::default()
    }
}

// A tab for each, the first in front.
pub(crate) fn tabs<const N: usize>(rows: [RowSays; N]) -> (Given, Said) {
    let given = given_tabs(N, 0);
    let ids = given.tabs.tabs().iter().map(Tab::id);
    let said = Said {
        rows: ids.zip(rows).collect(),
        asked: RefCell::default(),
    };
    (given, said)
}

pub(crate) fn full() -> Sidebar {
    Sidebar::new(SidebarForm::Full, FULL)
}

pub(crate) fn drawn_at(
    sidebar: &Sidebar,
    width: f32,
    (given, said): &(Given, Said),
    now: Instant,
    pointer: Option<Point>,
) -> DrawList {
    let mut list = DrawList::new();
    let context = Context {
        now,
        frames: said,
        ..given.context(pointer)
    };
    sidebar.draw(Rect::new(0.0, 34.0, width, 566.0), context, &mut list);
    list
}

fn drawn(width: f32, tabs: &(Given, Said)) -> DrawList {
    let sidebar = Sidebar::new(SidebarForm::Full, width);
    drawn_at(&sidebar, width, tabs, Instant::now(), None)
}

// The rows' words, less the search field's in the head.
fn words(list: &DrawList) -> Vec<&Text> {
    list.texts().filter(|text| text.origin.y > 68.0).collect()
}

// A line each: a branch is drawn after its icon, apart from what is before
// it on its line.
pub(crate) fn said(list: &DrawList) -> Vec<String> {
    let mut lines: Vec<(f32, String)> = Vec::new();
    for text in words(list) {
        match lines.last_mut() {
            Some((down, line)) if (*down - text.origin.y).abs() < 1e-3 => {
                line.push_str(&text.content);
            }
            _ => lines.push((text.origin.y, text.content.clone())),
        }
    }
    lines.into_iter().map(|(_, line)| line).collect()
}

// Each rect that is a disc: the rings and the dots.
fn discs(list: &DrawList) -> Vec<(Rect, Color)> {
    let round = |item: &Item| match item {
        Item::Rect {
            rect,
            color,
            radius,
            ..
        } if *radius > 0.0 && (*radius - rect.size.width / 2.0).abs() < 1e-3 => {
            Some((*rect, *color))
        }
        _ => None,
    };
    list.items().iter().filter_map(round).collect()
}

#[test]
fn the_dots_are_ordered_failed_running_finished_none() {
    let mut dots = [
        Some(Dot::Running),
        None,
        Some(Dot::Failed),
        Some(Dot::Finished),
    ];
    dots.sort();
    let weakest_first = [
        None,
        Some(Dot::Finished),
        Some(Dot::Running),
        Some(Dot::Failed),
    ];
    assert_eq!(dots, weakest_first);
}

#[test]
fn the_line_under_the_name_has_a_color_for_the_tab_in_front_and_one_for_the_rest() {
    let row = || says(Some("cargo build"), None, None);
    let tabs = tabs([row(), row()]);
    let ui = &tabs.0.theme.ui;
    assert_ne!(ui.tab_focused_dim, ui.input_dim);
    let list = drawn(FULL, &tabs);
    let colors: Vec<Color> = words(&list).iter().map(|text| text.color).collect();
    assert_eq!(
        colors,
        [
            ui.tab_focused_text,
            ui.tab_focused_dim,
            ui.tab_text,
            ui.input_dim
        ]
    );
}

#[test]
fn a_command_that_runs_and_the_branch_stand_dim_under_the_name() {
    let row = says(Some("cargo build"), Some("main"), Some(Dot::Running));
    let tabs = tabs([row]);
    let list = drawn(FULL, &tabs);
    assert_eq!(said(&list), ["flux", "cargo build \u{b7} main"]);
    let [name, under, branch] = words(&list)[..] else {
        panic!("two lines, the branch apart");
    };
    let ui = &tabs.0.theme.ui;
    assert_eq!((name.font.size, name.color), (13.0, ui.tab_focused_text));
    assert_eq!((under.font.size, under.color), (11.5, ui.tab_focused_dim));
    assert_eq!((name.origin.x, under.origin.x), (42.0, 42.0));
    // 16.9 and 14.95 points, the two in the middle of 44.
    let top = 74.0 + (44.0 - 16.9 - 14.95) / 2.0;
    assert!((name.origin.y - top).abs() < 1e-3, "{:?}", name.origin);
    assert!((under.origin.y - top - 16.9).abs() < 1e-3);
    // Fourteen characters of 5.75 points, then the branch's icon of 11
    // points, on whole points, and 3 more.
    assert_eq!(under.content, "cargo build \u{b7} ");
    let after = 14.0_f32.mul_add(5.75, 42.0);
    let icon = list.icons().find(|(icon, ..)| *icon == Icon::GitBranch);
    let middle = (under.origin.y + (14.95 - 11.0) / 2.0).round();
    assert_eq!(
        icon,
        Some((
            Icon::GitBranch,
            Rect::new(after.round(), middle, 11.0, 11.0),
            ui.tab_focused_dim
        ))
    );
    assert_eq!(
        (branch.content.as_str(), branch.color),
        ("main", ui.tab_focused_dim)
    );
    assert_eq!(branch.origin, Point::new(after + 14.0, under.origin.y));
}

#[test]
fn a_row_with_no_branch_has_no_branch_s_icon() {
    let tabs = tabs([says(Some("make"), None, None), RowSays::default()]);
    let list = drawn(FULL, &tabs);
    assert_eq!(said(&list), ["flux", "make", "flux"]);
    assert!(list.icons().all(|(icon, ..)| icon != Icon::GitBranch));
}

#[test]
fn at_a_prompt_the_branch_is_alone_and_with_neither_the_name_is_in_the_middle() {
    let tabs = tabs([says(None, Some("main"), None), RowSays::default()]);
    let list = drawn(FULL, &tabs);
    assert_eq!(said(&list), ["flux", "main", "flux"]);
    let name = words(&list)[2].origin.y;
    let middle = 120.0 + (44.0 - 16.9) / 2.0;
    assert!((name - middle).abs() < 1e-3, "{name}");
    assert_eq!(discs(&list), [], "nothing runs and nothing ended");
}

#[test]
fn a_dot_is_on_the_icon_s_lower_right_corner_in_its_color_ringed_by_its_row_s() {
    for (dot, name) in [
        (Dot::Running, "running"),
        (Dot::Finished, "finished"),
        (Dot::Failed, "failed"),
        (Dot::Bell, "the bell"),
        (Dot::NeedsYou, "needs you"),
    ] {
        let tabs = tabs([says(None, None, Some(dot)), says(None, None, Some(dot))]);
        let list = drawn(FULL, &tabs);
        let ui = &tabs.0.theme.ui;
        let color = match dot {
            Dot::Running | Dot::Waiting => ui.sidebar_running,
            Dot::Finished => ui.sidebar_finished,
            Dot::Failed => ui.sidebar_failed,
            Dot::Bell => ui.sidebar_bell,
            Dot::NeedsYou => ui.sidebar_blocked,
        };
        assert_eq!(
            discs(&list),
            [
                (FIRST_RING, ui.tab_focused_bg),
                (FIRST_DOT, color),
                (SECOND_RING, ui.tab_bg),
                (SECOND_DOT, color),
            ],
            "{name}"
        );
    }
}

// The old Flux's: a ring of the running color, a point and a half thick,
// with the row's own color inside it.
#[test]
fn a_command_that_waits_for_the_person_has_a_hollow_dot_in_the_running_color() {
    let tabs = tabs([says(None, None, Some(Dot::Waiting)), RowSays::default()]);
    let list = drawn(FULL, &tabs);
    let ui = &tabs.0.theme.ui;
    let inside = Rect::new(FIRST_DOT.origin.x + 1.5, FIRST_DOT.origin.y + 1.5, 5.0, 5.0);
    assert_eq!(
        discs(&list),
        [
            (FIRST_RING, ui.tab_focused_bg),
            (FIRST_DOT, ui.sidebar_running),
            (inside, ui.tab_focused_bg),
        ]
    );
}

#[test]
fn the_dots_are_in_the_old_flux_s_order_with_one_that_needs_you_over_all() {
    let weakest_first = [
        Dot::Finished,
        Dot::Waiting,
        Dot::Running,
        Dot::Bell,
        Dot::Failed,
        Dot::NeedsYou,
    ];
    assert!(weakest_first.is_sorted());
}

#[test]
fn the_ring_of_a_row_under_the_pointer_is_that_row_s_color() {
    let tabs = tabs([RowSays::default(), says(None, None, Some(Dot::Failed))]);
    let on_the_second = Some(Point::new(100.0, 130.0));
    let list = drawn_at(&full(), FULL, &tabs, Instant::now(), on_the_second);
    let ui = &tabs.0.theme.ui;
    let faint = ui.tab_bg.between(ui.tab_focused_bg);
    assert_eq!(discs(&list)[0], (SECOND_RING, faint));
}

#[test]
fn a_closed_rail_has_the_icons_and_their_dots_and_no_words() {
    let row = says(Some("make"), Some("main"), Some(Dot::Running));
    let tabs = tabs([row]);
    let rail = Sidebar::new(SidebarForm::Rail, FULL);
    let list = drawn_at(&rail, 48.0, &tabs, Instant::now(), None);
    let ui = &tabs.0.theme.ui;
    assert_eq!(
        discs(&list),
        [
            (FIRST_RING, ui.tab_focused_bg),
            (FIRST_DOT, ui.sidebar_running)
        ]
    );
    assert_eq!(said(&list), [""; 0]);
}

// Cut once, for the panel as it is when open: nothing of the line changes
// on the way but how much of it shows.
#[test]
fn as_a_rail_opens_the_line_under_the_name_fades_in_with_it_and_is_cut_as_in_full() {
    let row = says(
        Some("cargo run -- serve --port 8080"),
        Some("feature/orbits-that-cross"),
        Some(Dot::Running),
    );
    let tabs = tabs([row]);
    let in_full = drawn(FULL, &tabs);
    let t0 = Instant::now();
    let mut rail = Sidebar::new(SidebarForm::Rail, FULL);
    assert!(rail.aim(true, t0));
    // At half its time it is seven eighths of the way open.
    let list = drawn_at(&rail, 207.25, &tabs, t0 + TRAVEL / 2, None);
    assert_eq!(said(&list), said(&in_full));
    assert!(said(&list)[1].contains('\u{2026}'), "{:?}", said(&list));
    for (half, whole) in words(&list).into_iter().zip(words(&in_full)) {
        assert_eq!(half.origin, whole.origin);
        assert!((half.color.a - 0.875).abs() < 1e-3, "{:?}", half.color);
    }
    assert_eq!(discs(&list)[1], discs(&in_full)[1], "the dot does not fade");
}

// 172 points for the words: 14 for the branch's icon, and 27 characters
// and a part of one.
#[test]
fn a_long_command_gives_way_to_the_branch_and_a_long_branch_to_a_third_of_the_line() {
    let of = |command, branch, width| {
        let list = drawn(width, &tabs([says(Some(command), Some(branch), None)]));
        let said = said(&list);
        said.get(1).cloned().unwrap_or_default()
    };
    let serve = "cargo run -- serve --port 8080";
    assert_eq!(
        of(serve, "main", FULL),
        "cargo run -- serve\u{2026} \u{b7} main"
    );
    let long = "feature/orbits-that-cross-are-found";
    assert_eq!(
        of(serve, long, FULL),
        "cargo ru\u{2026} \u{b7} feature/orbits\u{2026}"
    );
    // The narrowest drag: 62 points for the words, and 48 with the icon.
    assert_eq!(of("vi", "main", 120.0), "vi \u{b7} ma\u{2026}");
    assert_eq!(of("vi", "main", 126.0), "vi \u{b7} main");
    assert_eq!(of(serve, "main", 120.0), "ca\u{2026} \u{b7} m\u{2026}");
    assert_eq!(of(serve, "main", 60.0), "", "no room for a word");
}

#[test]
fn with_no_room_for_a_word_nothing_is_said() {
    let tabs = tabs([says(Some("make"), Some("main"), None)]);
    assert_eq!(said(&drawn(60.0, &tabs)), [""; 0], "nor for the name");
    assert_eq!(said(&drawn(76.0, &tabs)), ["f\u{2026}", "ma\u{2026}"]);
}

fn named(folder: &str, says: RowSays) -> (Given, Said) {
    let (mut given, _) = tabs([RowSays::default()]);
    given.tabs = Mux::new(Some(Path::new(HOME).join(folder)));
    let rows = HashMap::from([(given.tabs.tabs()[0].id(), says)]);
    let frames = Said {
        rows,
        asked: RefCell::default(),
    };
    (given, frames)
}

// 172 points, or 26 characters of the name.
#[test]
fn a_long_name_is_cut_with_a_mark_and_in_one_place_as_a_rail_opens() {
    let tabs = named(
        "a-folder-with-a-name-longer-than-the-row",
        says(None, Some("main"), None),
    );
    let in_full = drawn(FULL, &tabs);
    assert_eq!(
        said(&in_full),
        ["a-folder-with-a-name-long\u{2026}", "main"]
    );
    let t0 = Instant::now();
    let mut rail = Sidebar::new(SidebarForm::Rail, FULL);
    assert!(rail.aim(true, t0));
    let opening = drawn_at(&rail, 207.25, &tabs, t0 + TRAVEL / 2, None);
    assert_eq!(said(&opening), said(&in_full));
}

#[test]
fn what_reorders_text_or_cannot_be_seen_is_a_mark_in_the_name_the_command_and_the_branch() {
    let row = says(Some("ls \u{202e}x"), Some("ma\u{200b}in"), None);
    let list = drawn(FULL, &named("a\u{202e}b", row));
    assert_eq!(
        said(&list),
        ["a\u{fffd}b", "ls \u{fffd}x \u{b7} ma\u{fffd}in"]
    );
}

// The most text a shell may send of each, and how much of it is measured.
#[test]
fn nothing_longer_than_a_line_may_be_is_ever_measured() {
    #[derive(Debug, Default)]
    struct Longest(Cell<usize>);
    impl Measure for Longest {
        fn width(&self, content: &str, font: Font) -> f32 {
            self.0.set(self.0.get().max(content.chars().count()));
            HalfItsSize.width(content, font)
        }

        fn cell(&self, size: f32) -> CellSize {
            HalfItsSize.cell(size)
        }
    }
    let long = "x".repeat(65_536);
    for row in [
        says(Some(&long), Some("main"), None),
        says(Some("make"), Some(&long), None),
        says(Some(&long), Some(&long), None),
        says(None, Some(&long), None),
    ] {
        let (given, frames) = named(&long, row);
        let text = Longest::default();
        let mut list = DrawList::new();
        let context = Context {
            frames: &frames,
            text: &text,
            ..given.context(None)
        };
        full().draw(Rect::new(0.0, 34.0, FULL, 566.0), context, &mut list);
        assert_eq!(said(&list).len(), 2);
        // The mark, and as much of the branch after it as fits a row.
        assert!(text.0.get() <= 500 + 30, "{} at once", text.0.get());
    }
}

#[test]
fn the_line_under_the_name_stops_with_its_row_s_room() {
    let tabs = tabs([says(None, Some("main"), None)]);
    let list = drawn(FULL, &tabs);
    let clip = list.clipped().find_map(|(item, clip)| match item {
        Item::Text(text) if text.content == "main" => clip,
        _ => None,
    });
    assert_eq!(clip, Some(Rect::new(16.0, 74.0, 198.0, 44.0)));
}

#[test]
fn a_row_is_hit_all_down_its_two_lines_and_not_in_the_gap_after_it() {
    let (given, frames) = tabs([
        says(None, Some("main"), Some(Dot::Failed)),
        RowSays::default(),
    ]);
    let hit = |y| {
        let context = Context {
            frames: &frames,
            ..given.context(None)
        };
        let bounds = Rect::new(0.0, 34.0, FULL, 566.0);
        full().hit(bounds, context, Point::new(30.0, y))
    };
    let row = |row| Some(Hit::Sidebar(SidebarHit::Row(row)));
    assert_eq!(
        (hit(74.0), hit(102.0), hit(117.9)),
        (row(0), row(0), row(0))
    );
    assert_eq!(hit(118.5), Some(Hit::Sidebar(SidebarHit::Ground)));
    assert_eq!((hit(120.0), hit(163.9)), (row(1), row(1)));
    assert_eq!(FIRST_ROW.bottom(), 118.0);
}

// A tab with no room for its row is not asked about.
#[test]
fn what_a_row_says_is_asked_once_a_draw_and_only_for_a_row_that_is_drawn() {
    let tabs = tabs([const { None }; 3].map(|dot| says(None, None, dot)));
    let _list = drawn(FULL, &tabs);
    let ids: Vec<TabId> = tabs.0.tabs.tabs().iter().map(Tab::id).collect();
    assert_eq!(*tabs.1.asked.borrow(), ids);
    tabs.1.asked.borrow_mut().clear();
    let mut list = DrawList::new();
    let context = Context {
        frames: &tabs.1,
        ..tabs.0.context(None)
    };
    full().draw(Rect::new(0.0, 34.0, FULL, 130.0), context, &mut list);
    assert_eq!(*tabs.1.asked.borrow(), ids[..2]);
}

#[test]
fn what_a_row_says_is_printed_with_neither_the_command_nor_the_branch() {
    let printed = format!("{:?}", says(Some("SECRET"), Some("SECRET"), None));
    assert!(!printed.contains("SECRET"), "{printed}");
}

fn titled(title: &str, command: Option<&str>, branch: Option<&str>) -> RowSays {
    RowSays {
        title: Some(title.as_bytes().to_vec().into()),
        ..says(command, branch, Some(Dot::Running))
    }
}

#[test]
fn a_programs_title_is_first_and_the_folder_stands_where_the_command_did() {
    let typed = Some("claude --resume");
    let tabs = named("orbit", titled("Fix the parser", typed, Some("main")));
    let list = drawn(FULL, &tabs);
    assert_eq!(said(&list), ["Fix the parser", "orbit \u{b7} main"]);
    let ui = &tabs.0.theme.ui;
    let colors: Vec<Color> = words(&list).iter().map(|text| text.color).collect();
    assert_eq!(
        colors,
        [ui.tab_focused_text, ui.tab_focused_dim, ui.tab_focused_dim]
    );
    let alone = named("orbit", titled("Fix the parser", typed, None));
    assert_eq!(said(&drawn(FULL, &alone)), ["Fix the parser", "orbit"]);
}

#[test]
fn a_title_is_cut_and_marked_as_any_text_is_and_a_blank_one_is_none() {
    let long = "Fix the parser of quotes left open";
    let of = |title| {
        let tabs = named("orbit", titled(title, Some("claude"), Some("main")));
        let list = drawn(FULL, &tabs);
        said(&list)
    };
    assert_eq!(of(long)[0], "Fix the parser of quotes\u{2026}");
    assert_eq!(of("a\u{202e}b\x7f")[0], "a\u{fffd}b\u{fffd}");
    for blank in [" \t ", "\u{200b}\u{202e}"] {
        assert_eq!(of(blank), ["orbit", "claude \u{b7} main"]);
    }
}

// The name is the mux's, as before.
#[test]
fn the_name_is_that_of_the_folder_whatever_runs() {
    let (mut given, _) = tabs([RowSays::default()]);
    given.tabs = Mux::new(Some(Path::new(HOME).join("orbit")));
    let id = given.tabs.tabs()[0].id();
    let rows = HashMap::from([(id, says(Some("make"), None, None))]);
    let frames = Said {
        rows,
        asked: RefCell::default(),
    };
    assert_eq!(said(&drawn(FULL, &(given, frames))), ["orbit", "make"]);
}
