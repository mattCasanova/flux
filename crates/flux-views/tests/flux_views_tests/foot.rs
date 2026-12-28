use std::time::Instant;

use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Outline};
use flux_font::Face;
use flux_math::{Padding, Point, Rect};
use flux_mux::{PaneId, Tab};
use flux_paneframe::{Changed, PaneFrame};
use flux_testscene::{Given, given};
use flux_views::{
    BoxMenu, BoxShown, Context, FootHit, FootSays, Frames, Hit, MainArea, Root, RowSays, Sidebar,
    SidebarForm, View as _,
};

use crate::helpers::AsContext as _;

const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
const ROOT: Root<'static> = Root {
    sidebar: &Sidebar::new(SidebarForm::Full, 230.0),
    main_area: &MainArea::new(Padding::NONE),
    window_buttons_width: 78.0,
    foot_is: flux_views::FootIs::Shown(flux_views::FootLook::Colorful),
    zoom: 1.0,
};
// 46 points at the window's foot, beside the sidebar.
const STRIP: Rect = Rect::new(230.0, 554.0, 770.0, 46.0);
// Ten points in, and five from its top and its foot. A letter of its 13
// points is 6.5 wide, and a button is 39 wider than its words.
const FOLDER: Rect = Rect::new(240.0, 559.0, 104.0, 36.0);
const BRANCH: Rect = Rect::new(352.0, 559.0, 65.0, 36.0);
// After the branch: `3 · +58 −9` is ten letters.
const COUNT: Rect = Rect::new(425.0, 559.0, 104.0, 36.0);
const ON_THE_COUNT: Point = Point::new(470.0, 577.0);
const ON_THE_FOLDER: Point = Point::new(241.0, 560.0);
const ON_THE_BRANCH: Point = Point::new(416.0, 594.0);
const BETWEEN_THEM: Point = Point::new(348.0, 577.0);

// Whoever keeps the shells, saying one thing of every pane.
#[derive(Debug, Default)]
struct Says(FootSays);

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
        RowSays::default()
    }

    fn foot(&self, _: PaneId) -> FootSays {
        self.0.clone()
    }

    fn page(&self, _: PaneId) -> Option<flux_views::PageShown<'_>> {
        None
    }
}

fn says(folder: Option<&str>, branch: Option<&str>) -> Says {
    let hidden = |text: &str| text.as_bytes().to_vec().into();
    Says(FootSays {
        folder: folder.map(hidden),
        branch: branch.map(hidden),
        changes: None,
    })
}

fn in_a_repository() -> Says {
    says(Some("/Users/someone/src/flux"), Some("main"))
}

const fn changed(files: usize, added: usize, removed: usize) -> Changed {
    Changed {
        files,
        added,
        removed,
        and_more: false,
    }
}

fn with(Says(says): Says, changes: Changed) -> Says {
    Says(FootSays {
        changes: Some(changes),
        ..says
    })
}

fn drawn_in(root: Root<'_>, window: Rect, says: &Says, pointer: Option<Point>) -> DrawList {
    let given = given();
    let mut list = DrawList::new();
    let context = Context {
        frames: says,
        ..given.context(pointer)
    };
    root.draw(window, context, &mut list);
    list
}

fn drawn(says: &Says, pointer: Option<Point>) -> DrawList {
    drawn_in(ROOT, WINDOW, says, pointer)
}

// The words of the strip's buttons, left to right.
fn words(list: &DrawList) -> Vec<String> {
    let in_it = list.texts().filter(|text| STRIP.contains(text.origin));
    in_it.map(|text| text.content.clone()).collect()
}

fn hit(given: &Given, says: &Says, at: Point) -> Option<Hit> {
    let context = Context {
        frames: says,
        ..given.context(None)
    };
    ROOT.hit(WINDOW, context, at)
}

#[test]
fn the_strip_is_at_the_windows_foot_beside_the_sidebar_and_the_panes_end_over_it() {
    assert_eq!(
        ROOT.panes_room(WINDOW),
        Rect::new(230.0, 34.0, 770.0, 520.0)
    );
    let without = Root {
        foot_is: flux_views::FootIs::Off,
        zoom: 1.0,
        ..ROOT
    };
    assert_eq!(
        without.panes_room(WINDOW),
        Rect::new(230.0, 34.0, 770.0, 566.0)
    );
    let list = drawn(&in_a_repository(), None);
    let theme = given().theme;
    assert!(
        list.rects()
            .any(|ground| ground == (STRIP, theme.background))
    );
    assert_eq!(
        words(&drawn_in(without, WINDOW, &in_a_repository(), None)),
        [""; 0]
    );
}

// The title bar's 34 points, the strip's 46 and 120 for the panes.
#[test]
fn a_window_too_short_to_leave_the_panes_room_has_no_strip() {
    let window = |tall: f32| Rect::new(0.0, 0.0, 1000.0, tall);
    assert_eq!(ROOT.panes_room(window(200.0)).size.height, 120.0);
    assert_eq!(ROOT.panes_room(window(199.0)).size.height, 165.0);
    let says = in_a_repository();
    assert_eq!(words(&drawn_in(ROOT, window(199.0), &says, None)), [""; 0]);
}

#[test]
fn it_says_the_folder_from_home_and_the_branch_each_in_a_button_with_its_icon() {
    let list = drawn(&in_a_repository(), None);
    assert_eq!(words(&list), ["~/src/flux", "main"]);
    let theme = given().theme;
    let own = theme.ui.footer_button;
    let buttons: Vec<_> = list
        .shaped()
        .filter(|(at, ..)| STRIP.contains(at.origin))
        .collect();
    let edge = Some(Outline {
        width: 1.0,
        color: own.with_alpha(0.8),
    });
    assert_eq!(buttons, [(FOLDER, 5.0, edge), (BRANCH, 5.0, edge)]);
    let icons: Vec<(Icon, Rect, Color)> = list
        .icons()
        .filter(|(_, at, _)| STRIP.contains(at.origin))
        .collect();
    assert_eq!(
        icons,
        [
            (Icon::Folder, Rect::new(250.0, 570.5, 13.0, 13.0), own),
            (Icon::GitBranch, Rect::new(362.0, 570.5, 13.0, 13.0), own),
        ]
    );
    let texts: Vec<_> = list
        .texts()
        .filter(|text| STRIP.contains(text.origin))
        .collect();
    assert_eq!((texts[0].origin.x, texts[0].color), (269.0, own));
    assert_eq!((texts[1].origin.x, texts[1].color), (381.0, own));
    // The terminal's own font, as the old Flux's strip had.
    for text in texts {
        assert_eq!((text.font.face, text.font.size), (Face::Mono, 13.0));
    }
}

#[test]
fn a_folder_with_no_branch_has_one_button_and_a_shell_that_said_no_folder_has_none() {
    let in_a_folder = says(Some("/tmp"), None);
    assert_eq!(words(&drawn(&in_a_folder, None)), ["/tmp"]);
    assert_eq!(words(&drawn(&Says::default(), None)), [""; 0]);
    assert_eq!(words(&drawn(&says(None, Some("main")), None)), [""; 0]);
}

// The old Flux's order. A button is 39 points and its words, there are 8
// between two and 10 at each end, and the mark is a letter wide.
#[test]
fn where_the_strip_and_more_the_folder_keeps_its_last_name_and_the_branch_goes_first() {
    let says = says(Some("/Users/someone/src/flux"), Some("a-branch"));
    let in_a_strip = |wide: f32| {
        let window = Rect::new(0.0, 0.0, 230.0 + wide, 600.0);
        words(&drawn_in(ROOT, window, &says, None))
    };
    assert_eq!(in_a_strip(223.0), ["~/src/flux", "a-branch"]);
    assert_eq!(in_a_strip(222.0), ["\u{2026}/flux", "a-branch"]);
    assert_eq!(in_a_strip(197.0), ["\u{2026}/flux", "a-branch"]);
    assert_eq!(in_a_strip(196.0), ["\u{2026}/flux", "a-bran\u{2026}"]);
    assert_eq!(in_a_strip(158.0), ["\u{2026}/flux", "a\u{2026}"]);
    assert_eq!(in_a_strip(157.0), ["~/src/flux"], "with the branch gone");
    assert_eq!(in_a_strip(124.0), ["~/src/flux"]);
    assert_eq!(in_a_strip(123.0), ["\u{2026}/flux"]);
    assert_eq!(in_a_strip(98.0), ["\u{2026}/flux"]);
    assert_eq!(in_a_strip(97.0), ["\u{2026}flux"]);
    assert_eq!(in_a_strip(72.0), ["\u{2026}x"]);
    assert_eq!(in_a_strip(71.0), [""; 0]);
}

#[test]
fn a_point_on_a_button_is_that_buttons_and_any_other_of_the_strip_is_its_ground() {
    let given = given();
    let says = in_a_repository();
    for (at, part) in [
        (ON_THE_FOLDER, FootHit::Folder),
        (ON_THE_BRANCH, FootHit::Branch),
        (BETWEEN_THEM, FootHit::Ground),
        (Point::new(999.0, 554.0), FootHit::Ground),
    ] {
        assert_eq!(hit(&given, &says, at), Some(Hit::Foot(part)), "{at:?}");
    }
    let over_it = hit(&given, &says, Point::new(600.0, 553.0));
    assert!(matches!(over_it, Some(Hit::Pane(_))), "{over_it:?}");
    assert!(Hit::Foot(FootHit::Folder).shows_the_pointer());
    assert!(Hit::Foot(FootHit::Branch).shows_the_pointer());
    assert!(!Hit::Foot(FootHit::Ground).shows_the_pointer());
}

#[test]
fn the_button_under_the_pointer_has_a_stronger_ground_and_its_edge_whole() {
    let theme = given().theme;
    let grounds = |pointer: Option<Point>| -> Vec<(Color, Option<Outline>)> {
        let list = drawn(&in_a_repository(), pointer);
        let buttons = list.items().iter().filter_map(|item| match item {
            flux_drawlist::Item::Rect {
                rect,
                color,
                outline,
                ..
            } if *rect == FOLDER || *rect == BRANCH => Some((*color, *outline)),
            _ => None,
        });
        buttons.collect()
    };
    let own = theme.ui.footer_button;
    let edged = |strength: f32, color: Color| {
        let outline = Outline { width: 1.0, color };
        (theme.foreground.with_alpha(strength), Some(outline))
    };
    let plain = edged(0.05, own.with_alpha(0.8));
    let marked = edged(0.1, own);
    assert_eq!(grounds(None), [plain, plain]);
    assert_eq!(grounds(Some(BETWEEN_THEM)), [plain, plain]);
    assert_eq!(grounds(Some(ON_THE_FOLDER)), [marked, plain]);
    assert_eq!(grounds(Some(ON_THE_BRANCH)), [plain, marked]);
}

// The old Flux's count: how many files, then the lines added and removed,
// with a true minus sign.
#[test]
fn it_says_what_is_changed_after_the_branch_with_what_was_added_and_removed_in_their_colors() {
    let list = drawn(&with(in_a_repository(), changed(3, 58, 9)), None);
    assert_eq!(
        words(&list),
        ["~/src/flux", "main", "3 \u{b7} ", "+58 ", "\u{2212}9"]
    );
    let theme = given().theme;
    let [red, green, own] = [theme.ansi[1], theme.ansi[2], theme.ui.footer_button];
    let edge = Some(Outline {
        width: 1.0,
        color: own.with_alpha(0.8),
    });
    let buttons = list.shaped().filter(|(at, ..)| STRIP.contains(at.origin));
    assert_eq!(buttons.last(), Some((COUNT, 5.0, edge)));
    let icons = list.icons().filter(|(_, at, _)| STRIP.contains(at.origin));
    assert_eq!(
        icons.last(),
        Some((Icon::File, Rect::new(435.0, 570.5, 13.0, 13.0), own))
    );
    let texts: Vec<_> = list
        .texts()
        .filter(|text| STRIP.contains(text.origin))
        .map(|text| (text.origin.x, text.color))
        .skip(2)
        .collect();
    assert_eq!(texts, [(454.0, own), (480.0, green), (506.0, red)]);
}

// A setting (Matt, 2026-12-28): the sidebar's gray for the words and the
// icons, the thin rule's for the edge, and the lines changed still in color.
#[test]
fn a_muted_strip_is_gray_but_for_what_was_added_and_removed() {
    let muted = Root {
        foot_is: flux_views::FootIs::Shown(flux_views::FootLook::Muted),
        ..ROOT
    };
    let says = with(in_a_repository(), changed(3, 58, 9));
    let theme = given().theme;
    let [red, green, gray] = [theme.ansi[1], theme.ansi[2], theme.ui.tab_text];
    assert_ne!(gray, theme.ui.footer_button);
    let edged = |color: Color| Some(Outline { width: 1.0, color });
    let buttons = |pointer: Option<Point>| -> Vec<_> {
        let list = drawn_in(muted, WINDOW, &says, pointer);
        let in_it = list.shaped().filter(|(at, ..)| STRIP.contains(at.origin));
        in_it.map(|(_, _, edge)| edge).collect()
    };
    assert_eq!(buttons(None), [edged(theme.ui.divider); 3]);
    assert_eq!(
        buttons(Some(ON_THE_FOLDER)),
        [
            edged(gray),
            edged(theme.ui.divider),
            edged(theme.ui.divider)
        ]
    );
    let list = drawn_in(muted, WINDOW, &says, None);
    let icons = list.icons().filter(|(_, at, _)| STRIP.contains(at.origin));
    assert_eq!(
        icons.map(|(.., color)| color).collect::<Vec<_>>(),
        [gray; 3]
    );
    let texts = list.texts().filter(|text| STRIP.contains(text.origin));
    assert_eq!(
        texts.map(|text| text.color).collect::<Vec<_>>(),
        [gray, gray, gray, green, red]
    );
    assert_eq!(muted.panes_room(WINDOW), ROOT.panes_room(WINDOW));
}

#[test]
fn nothing_changed_is_no_count_and_more_than_was_read_is_said_as_more() {
    let none = with(in_a_repository(), changed(0, 0, 0));
    assert_eq!(words(&drawn(&none, None)), ["~/src/flux", "main"]);
    let short = Changed {
        and_more: true,
        ..changed(12, 0, 4)
    };
    assert_eq!(
        words(&drawn(&with(in_a_repository(), short), None)),
        ["~/src/flux", "main", "12+ \u{b7} ", "+0 ", "\u{2212}4"]
    );
    // And of a folder with no branch read.
    let no_branch = with(says(Some("/tmp"), None), changed(1, 2, 3));
    assert_eq!(
        words(&drawn(&no_branch, None)),
        ["/tmp", "1 \u{b7} ", "+2 ", "\u{2212}3"]
    );
}

// Half a number is another number. The count's button is 104 points wide,
// and 8 from the one before it.
#[test]
fn where_the_strip_and_more_the_count_is_whole_or_left_off() {
    let says = with(
        says(Some("/Users/someone/src/flux"), Some("a-branch")),
        changed(3, 58, 9),
    );
    let in_a_strip = |wide: f32| {
        let window = Rect::new(0.0, 0.0, 230.0 + wide, 600.0);
        words(&drawn_in(ROOT, window, &says, None)).join("|")
    };
    let count = "3 \u{b7} |+58 |\u{2212}9";
    assert_eq!(in_a_strip(335.0), format!("~/src/flux|a-branch|{count}"));
    assert_eq!(in_a_strip(334.0), format!("\u{2026}/flux|a-branch|{count}"));
    assert_eq!(in_a_strip(309.0), format!("\u{2026}/flux|a-branch|{count}"));
    assert_eq!(
        in_a_strip(308.0),
        format!("\u{2026}/flux|a-bran\u{2026}|{count}")
    );
    assert_eq!(
        in_a_strip(269.0),
        format!("~/src/flux|{count}"),
        "the branch goes"
    );
    assert_eq!(in_a_strip(236.0), format!("~/src/flux|{count}"));
    assert_eq!(in_a_strip(235.0), format!("\u{2026}/flux|{count}"));
    assert_eq!(in_a_strip(210.0), format!("\u{2026}/flux|{count}"));
    assert_eq!(
        in_a_strip(209.0),
        "\u{2026}/flux|a-branch",
        "the count goes"
    );
}

#[test]
fn the_count_is_a_place_of_its_own_and_no_button() {
    let given = given();
    let says = with(in_a_repository(), changed(3, 58, 9));
    assert_eq!(
        hit(&given, &says, ON_THE_COUNT),
        Some(Hit::Foot(FootHit::Changes))
    );
    assert!(!Hit::Foot(FootHit::Changes).shows_the_pointer());
    // Nothing is lit under the pointer.
    assert_eq!(drawn(&says, Some(ON_THE_COUNT)), drawn(&says, None));
}

// Hung over its button, as the window ends under it: 4 over, and a line of
// 12-point text with 5 round it.
#[test]
fn a_button_under_the_pointer_says_what_a_press_on_it_does_over_itself() {
    let says = in_a_repository();
    let tip_at = |pointer: Point, tip: &str| {
        let list = drawn(&says, Some(pointer));
        list.texts()
            .find(|text| text.content == tip)
            .map(|text| text.origin.y)
    };
    let top = FOLDER.origin.y - 4.0 - (12.0 * 1.3 + 10.0);
    let folders = tip_at(ON_THE_FOLDER, "Change working directory");
    assert!(folders.is_some_and(|y| (y - (top + 5.0)).abs() < 0.001));
    assert!(tip_at(ON_THE_BRANCH, "Change git branch").is_some());
    assert_eq!(tip_at(ON_THE_BRANCH, "Change working directory"), None);
    assert_eq!(tip_at(BETWEEN_THEM, "Change working directory"), None);
    assert_eq!(tip_at(BETWEEN_THEM, "Change git branch"), None);
}
