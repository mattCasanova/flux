use std::rc::Rc;
use std::sync::Arc;

use flux_clipboard::Held;
use flux_config::rows::{
    FONT_FAMILY, FONT_SIZE, SESSION_RESTORE, SIDEBAR_ANIMATE, SIDEBAR_VISIBLE,
};
use flux_config::rows::{THEME_BOLD_IS_BRIGHT, UI_ALL_FONTS, UI_FONT_FAMILY, UI_FONT_WEIGHT};
use flux_config::{Change, Config, UiWeight, WriteError};
use flux_engine::{News, NotSaved, Router};
use flux_font::{CellSize, Families, Font, Measure};
use flux_input::{Input, Modifiers, NamedKey, Wheel};
use flux_keys::Action;
use flux_math::{Point, Size};
use flux_settings::SECTIONS;
use flux_testscene::{HalfItsSize, named, typed};

use crate::drive::{
    Drive as _, WINDOW, any_moment, at_any_moment, chord_of, click, every_pane, noting,
    noting_with, press, said,
};
use crate::fakes::{Board, ShellsRecord};

// A cell that follows the text's size, as a real font's does: half its
// size wide and all of it tall.
#[derive(Debug)]
struct BySize;

impl Measure for BySize {
    fn width(&self, content: &str, font: Font) -> f32 {
        HalfItsSize.width(content, font)
    }

    fn cell(&self, size: f32) -> CellSize {
        CellSize {
            width: size / 2.0,
            height: size,
        }
    }
}

fn flux() -> (Router, Rc<ShellsRecord>) {
    noting(WINDOW, Config::default().sidebar, &HalfItsSize)
}

fn open(router: &mut Router) {
    let _drawn = press(router, chord_of(Action::OpenSettings));
    let _let_go = router.given(Input::Modifiers(Modifiers::default()));
}

fn key(router: &mut Router, key: NamedKey) -> bool {
    router.given(Input::Key(named(key)))
}

fn keys(router: &mut Router, each: &[NamedKey]) {
    for one in each {
        let _drawn = key(router, *one);
    }
}

fn types(router: &mut Router, text: &str) {
    for character in text.chars() {
        let _drawn = router.given(Input::Key(typed(&character.to_string())));
    }
}

// On the first words of the page that read so: a row's name is on its
// body, and a stepper's mark on its button.
fn on(router: &Router, words: &str) -> Point {
    let list = router.drawn();
    let found = list.texts().find(|text| text.content == words);
    let origin = found.map_or_else(
        || panic!("nothing drawn says {words:?}"),
        |text| text.origin,
    );
    Point::new(origin.x + 1.0, origin.y + 1.0)
}

fn click_on(router: &mut Router, words: &str) {
    let at = on(router, words);
    let _drawn = click(router, at);
}

// Which tab is in front, of how many: the rows' own marks are read by
// tests of the rows.
fn in_front(router: &Router) -> (usize, usize) {
    (router.tabs().current(), router.tabs().tabs().len())
}

fn says(router: &Router, words: &str) -> bool {
    said(router).iter().any(|text| text == words)
}

fn asked(router: &mut Router) -> Vec<Change> {
    router.asked_to_save()
}

#[test]
fn the_settings_key_opens_the_page_in_a_tab_of_its_own_and_no_shell_is_made_for_it() {
    let (mut router, shells) = flux();
    open(&mut router);
    assert_eq!(in_front(&router), (1, 2));
    assert_eq!(shells.made().len(), 1, "the first tab's, and no other");
    for words in ["Settings", "Appearance", "Text size", "14", "Font"] {
        assert!(says(&router, words), "{words:?} is drawn");
    }
    assert!(
        says(&router, "\u{2026}/flux/config.toml"),
        "where they are saved: {:?}",
        said(&router)
    );

    router.act(Action::PrevTab);
    assert_eq!(in_front(&router), (0, 2));
    assert!(!says(&router, "Text size"));
    open(&mut router);
    assert_eq!(in_front(&router), (1, 2), "the page there is");
    assert_eq!(every_pane(&router).len(), 2, "and no second");
    assert_eq!(asked(&mut router), [], "opening it saves nothing");
}

// 770 points of main area: 110 cells of 7 at 14 points, and 102 of 7.5 at
// 15.
#[test]
fn a_press_on_more_makes_the_text_larger_at_once_and_asks_for_that_line_alone() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &BySize);
    let pane = every_pane(&router)[0];
    let columns = || shells.told_last(pane).map(|size| size.grid.columns);
    assert_eq!(columns(), Some(110));
    let handed = at_any_moment(&BySize);
    router.run(Action::OpenSettings, handed);
    let more = on(&router, "+");
    assert!(router.input(Input::PointerMoved(more), handed));
    assert!(router.input(crate::engine::LEFT_PRESS, handed));
    assert_eq!(asked(&mut router), [FONT_SIZE.set_to(15.0)]);
    assert_eq!(asked(&mut router), [], "once");
    let words: Vec<String> = router
        .draw_list(handed)
        .texts()
        .map(|text| text.content.clone())
        .collect();
    assert!(
        words.contains(&"15".to_owned()),
        "the row says it: {words:?}"
    );
    assert!(
        !words.contains(&"settings applied".to_owned()),
        "and no notice does"
    );

    // Its tab was behind, so its shell learns the size as it comes in front.
    assert!(router.input(Input::Key(named(NamedKey::Escape)), handed));
    assert_eq!(in_front(&router), (0, 2), "back where the person was");
    assert_eq!(columns(), Some(102));
}

#[test]
fn the_keys_move_the_row_in_focus_and_press_it() {
    let (mut router, _shells) = flux();
    open(&mut router);
    assert!(
        !key(&mut router, NamedKey::ArrowRight),
        "no row has the keys yet"
    );
    keys(&mut router, &[NamedKey::ArrowDown, NamedKey::ArrowRight]);
    assert_eq!(asked(&mut router), [FONT_SIZE.set_to(15.0)]);
    keys(&mut router, &[NamedKey::ArrowLeft, NamedKey::ArrowLeft]);
    assert_eq!(
        asked(&mut router),
        [FONT_SIZE.set_to(14.0), FONT_SIZE.set_to(13.0)]
    );

    // Eight rows fit, so a page down is the ninth, a toggle that is on:
    // Space turns it, Right asks for on and Left for off.
    keys(&mut router, &[NamedKey::PageDown, NamedKey::Space]);
    assert_eq!(asked(&mut router), [THEME_BOLD_IS_BRIGHT.set_to(false)]);
    keys(&mut router, &[NamedKey::ArrowLeft, NamedKey::ArrowRight]);
    assert_eq!(
        asked(&mut router),
        [THEME_BOLD_IS_BRIGHT.set_to(true)],
        "off when it is off is nothing"
    );

    // Tab shows the next section, with no row in focus.
    keys(&mut router, &[NamedKey::Tab]);
    assert!(says(&router, "Theme") && !says(&router, "Text size"));
    keys(&mut router, &[NamedKey::Tab]);
    assert!(says(&router, "Show sidebar") && !says(&router, "Theme"));
    keys(&mut router, &[NamedKey::ArrowUp, NamedKey::Space]);
    let slides = Config::default().sidebar.animate;
    assert_eq!(
        asked(&mut router),
        [SIDEBAR_ANIMATE.set_to(!slides)],
        "its last"
    );
    let _held = router.given(Input::Modifiers(Modifiers {
        shift: true,
        ..Modifiers::default()
    }));
    keys(&mut router, &[NamedKey::Tab]);
    assert!(says(&router, "Theme"), "Shift+Tab goes back");
}

#[test]
fn a_number_typed_on_its_row_is_taken_at_enter_and_dropped_at_escape() {
    let (mut router, shells) = flux();
    open(&mut router);
    keys(&mut router, &[NamedKey::ArrowDown]);
    types(&mut router, "x");
    assert!(!says(&router, "x"), "a letter begins nothing");
    types(&mut router, "2a0");
    assert!(
        says(&router, "20"),
        "a digit does, and a number takes no letter"
    );
    assert_eq!(asked(&mut router), [], "nothing changes until Enter");
    keys(&mut router, &[NamedKey::Enter]);
    assert_eq!(asked(&mut router), [FONT_SIZE.set_to(20.0)]);

    // Enter opens the number whole, to be typed over.
    keys(&mut router, &[NamedKey::Enter]);
    types(&mut router, "9");
    assert!(says(&router, "9") && !says(&router, "20"));
    keys(&mut router, &[NamedKey::Escape]);
    assert!(says(&router, "20"), "dropped");
    assert_eq!(in_front(&router), (1, 2), "and the page stays");

    keys(&mut router, &[NamedKey::Enter]);
    types(&mut router, "999");
    keys(&mut router, &[NamedKey::Enter]);
    assert!(
        says(&router, "not changed: text size is 4 to 200"),
        "{:?}",
        said(&router)
    );
    assert_eq!(asked(&mut router), []);
    assert_eq!(
        shells.sent(),
        [],
        "nothing typed on the page reaches a shell"
    );
}

#[test]
fn a_number_half_typed_is_dropped_when_the_tab_goes_behind() {
    let (mut router, _shells) = flux();
    open(&mut router);
    keys(&mut router, &[NamedKey::ArrowDown]);
    types(&mut router, "30");
    router.act(Action::PrevTab);
    assert_eq!(asked(&mut router), [], "only Enter says a number is meant");
    open(&mut router);
    assert!(says(&router, "14") && !says(&router, "30"));
}

// Two rows, each a list of the families the renderer found: the terminal's
// of the monospace ones, and that of Flux's own screens of them all, after
// the system's own.
#[test]
fn a_font_is_picked_from_the_families_installed_for_the_terminal_and_for_fluxs_own_text() {
    let (mut router, _shells) = flux();
    let named = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    let installed = Families {
        every: named(&["Avenir", "Courier", "Menlo"]),
        monospace: named(&["Courier", "Menlo"]),
    };
    let handed = at_any_moment(&HalfItsSize);
    let _drawn = router.hear(News::Fonts(Arc::new(installed)), handed);
    open(&mut router);
    click_on(&mut router, "Menlo");
    assert!(says(&router, "Courier"));
    assert!(!says(&router, "Avenir"), "no terminal is drawn in it");
    click_on(&mut router, "Courier");
    assert_eq!(asked(&mut router), [FONT_FAMILY.set_to("Courier")]);
    assert_eq!(router.face().family, "Courier");

    click_on(&mut router, "Interface");
    click_on(&mut router, "System");
    click_on(&mut router, "Avenir");
    assert_eq!(asked(&mut router), [UI_FONT_FAMILY.set_to("Avenir")]);
    assert_eq!(router.face().interface.font_family, "Avenir");
    assert!(says(&router, "Avenir"), "the row says it");
}

// Closed with its key, which has the file say so as the row does: the
// page says what the window has, so a press on the row opens it.
#[test]
fn a_sidebar_closed_with_its_key_is_off_on_the_page_and_a_press_opens_it() {
    let (mut router, _shells) = flux();
    open(&mut router);
    click_on(&mut router, "Sidebar");
    router.act(Action::ToggleSidebar);
    assert!(!router.sidebar().shown());
    assert_eq!(
        asked(&mut router),
        [SIDEBAR_VISIBLE.set_to(false)],
        "its key saves it"
    );
    click_on(&mut router, "Show sidebar");
    assert!(router.sidebar().shown());
    assert_eq!(asked(&mut router), [SIDEBAR_VISIBLE.set_to(true)]);
}

// What becomes of a line the page asked for is said each time, though
// the sidebar's key asked for the same line before and was told once.
#[test]
fn a_line_the_page_asked_for_that_is_not_saved_is_said_though_a_key_s_was_said_before() {
    let (mut router, _shells) = flux();
    let not_saved = |flux: &mut Router| {
        let changes = asked(flux);
        assert_eq!(changes.len(), 1, "{changes:?}");
        let cause = WriteError::ReadOnly;
        flux.hear(News::NotSaved(NotSaved { changes, cause }), any_moment())
    };
    open(&mut router);
    click_on(&mut router, "Sidebar");
    router.act(Action::ToggleSidebar);
    assert!(not_saved(&mut router), "the key's, once");
    router.act(Action::ToggleSidebar);
    assert!(!not_saved(&mut router), "the key's again");
    click_on(&mut router, "Show sidebar");
    assert!(not_saved(&mut router), "the page's");
    click_on(&mut router, "Show sidebar");
    assert!(not_saved(&mut router), "and each time");
}

// The engine saves a width when the window settles with it, dragged to or
// set here.
#[test]
fn a_width_set_on_the_page_is_the_sidebars_and_is_not_handed_on_as_a_line() {
    let (mut router, _shells) = flux();
    open(&mut router);
    click_on(&mut router, "Sidebar");
    let width = router.sidebar().width();
    click_on(&mut router, "+");
    assert!((router.sidebar().width() - (width + 10.0)).abs() < f32::EPSILON);
    assert_eq!(router.sidebar_width_at_rest(), Some(width + 10.0));
    assert_eq!(asked(&mut router), []);
}

#[test]
fn a_split_is_refused_in_the_settings_tab_and_taken_in_a_shells() {
    let (mut router, shells) = flux();
    open(&mut router);
    router.act(Action::SplitRight);
    assert_eq!(every_pane(&router).len(), 2, "no pane beside the page");
    assert!(says(&router, "the settings page is not split"));
    router.act(Action::PrevTab);
    router.act(Action::SplitRight);
    assert_eq!(every_pane(&router).len(), 3);
    assert_eq!(shells.made().len(), 2);
}

#[test]
fn the_page_closed_leaves_the_shells_as_they_were_and_opens_again_at_its_start() {
    let (mut router, shells) = flux();
    open(&mut router);
    click_on(&mut router, "Session");
    assert!(says(&router, "Scrollback"));
    router.act(Action::CloseTab);
    assert_eq!(in_front(&router), (0, 1));
    assert_eq!((shells.made().len(), shells.alive().len()), (1, 1));
    open(&mut router);
    assert!(says(&router, "Text size") && !says(&router, "Scrollback"));
    router.act(Action::ClosePane);
    assert_eq!(
        in_front(&router),
        (0, 1),
        "its pane closed is its tab closed"
    );
    assert!(!router.quitting());
}

// The move to the pane below has nothing to act on in a tab of one pane,
// so its key is typed: with a modifier held, which the page takes no key
// with.
#[test]
fn a_chord_the_keymap_declines_moves_no_row() {
    let (mut router, _shells) = flux();
    open(&mut router);
    keys(&mut router, &[NamedKey::ArrowDown]);
    let _drawn = press(&mut router, chord_of(Action::FocusPaneDown));
    let _let_go = router.given(Input::Modifiers(Modifiers::default()));
    keys(&mut router, &[NamedKey::ArrowRight]);
    assert_eq!(
        asked(&mut router),
        [FONT_SIZE.set_to(15.0)],
        "the first row has the keys yet"
    );
}

// In a window 300 points tall the page has room for three of its rows.
#[test]
fn the_wheel_moves_the_rows_and_stops_at_their_ends() {
    let (mut router, _shells) = flux();
    open(&mut router);
    router.resize(Size::new(1000.0, 300.0), at_any_moment(&HalfItsSize));
    let hidden = SECTIONS[0].rows.len() - 3;
    let below = format!("{hidden} more below");
    assert!(says(&router, &below), "{:?}", said(&router));
    let _there = router.given(Input::PointerMoved(on(&router, "Text size")));
    assert!(router.given(Input::Wheel(Wheel::Lines { x: 0.0, y: -2.0 })));
    let both = format!("2 more above \u{b7} {} more below", hidden - 2);
    assert!(says(&router, &both));
    assert!(!says(&router, "Text size"));
    assert!(router.given(Input::Wheel(Wheel::Lines { x: 0.0, y: -99.0 })));
    assert!(says(&router, &format!("{hidden} more above")));
    assert!(
        !router.given(Input::Wheel(Wheel::Lines { x: 0.0, y: -1.0 })),
        "its last row is in view"
    );
    assert!(router.given(Input::Wheel(Wheel::Lines { x: 0.0, y: 99.0 })));
    assert!(says(&router, "Text size"));
}

// Copy, cut and paste are the field's while a row is typed in.
#[test]
fn what_is_copied_and_pasted_on_the_page_is_the_fields() {
    let board = Board::empty();
    let (mut router, _shells) =
        noting_with(WINDOW, Config::default().sidebar, &HalfItsSize, &board);
    open(&mut router);
    keys(&mut router, &[NamedKey::ArrowDown, NamedKey::Enter]);
    router.act(Action::Copy);
    assert_eq!(
        board.text().as_deref(),
        Some("14"),
        "a number is opened whole"
    );
    board.hold(Held::Text("1x".to_owned()));
    router.act(Action::Paste);
    assert!(
        says(&router, "14"),
        "a paste its row cannot hold goes nowhere"
    );
    board.hold(Held::Text("22".to_owned()));
    router.act(Action::Paste);
    keys(&mut router, &[NamedKey::Enter]);
    assert_eq!(asked(&mut router), [FONT_SIZE.set_to(22.0)]);
}

// Its row has a list, as the theme's has: the one picked is the window's
// at once, for the renderer to be told, and its line is asked for.
#[test]
fn a_weight_picked_for_fluxs_own_text_is_the_windows_at_once_and_its_line_is_asked_for() {
    let (mut router, _shells) = flux();
    open(&mut router);
    click_on(&mut router, "Interface");
    assert!(says(&router, "Interface text weight"));
    assert_eq!(router.face().interface.font_weight, UiWeight::Normal);
    click_on(&mut router, "Normal");
    for words in ["Semibold", "Bold"] {
        assert!(says(&router, words), "{words:?} is offered");
    }
    click_on(&mut router, "Semibold");
    assert_eq!(router.face().interface.font_weight, UiWeight::Semibold);
    assert_eq!(
        asked(&mut router),
        [UI_FONT_WEIGHT.set_to(UiWeight::Semibold)]
    );
    assert!(says(&router, "Semibold"), "the row says it");
    assert!(!says(&router, "Bold"), "and its list is shut");
}

// One row of a list is marked, the last the pointer or a key went to.
#[test]
fn the_pointer_on_a_row_of_a_setting_s_list_chooses_it_and_enter_picks_it() {
    let (mut router, _shells) = flux();
    open(&mut router);
    click_on(&mut router, "Interface");
    click_on(&mut router, "Normal");
    let on_bold = on(&router, "Bold");
    assert!(router.given(Input::PointerMoved(on_bold)));
    keys(&mut router, &[NamedKey::ArrowUp, NamedKey::Enter]);
    assert_eq!(
        asked(&mut router),
        [UI_FONT_WEIGHT.set_to(UiWeight::Semibold)],
        "the one over Bold"
    );
}

// Twelve families, of which Courier and Menlo are marked monospace.
fn hear_of_twelve_fonts(router: &mut Router) {
    let every = [
        "Avenir",
        "Baskerville",
        "Courier",
        "Didot",
        "Futura",
        "Georgia",
        "Helvetica",
        "Impact",
        "Menlo",
        "Optima",
        "Palatino",
        "Times",
    ];
    let installed = Families {
        every: every.iter().map(|name| (*name).to_owned()).collect(),
        monospace: vec!["Courier".to_owned(), "Menlo".to_owned()],
    };
    let handed = at_any_moment(&HalfItsSize);
    let _drawn = router.hear(News::Fonts(Arc::new(installed)), handed);
}

// Thirteen to pick from, more than are seen at once: its list has a field,
// and the keys that are none of a menu's are typed into it.
#[test]
fn a_long_list_is_narrowed_by_what_is_typed_and_the_one_picked_is_the_one_shown() {
    let (mut router, _shells) = flux();
    hear_of_twelve_fonts(&mut router);
    open(&mut router);
    click_on(&mut router, "Interface");

    click_on(&mut router, "Normal");
    assert!(!says(&router, "type to search"), "three are seen whole");
    keys(&mut router, &[NamedKey::Escape]);

    click_on(&mut router, "System");
    assert!(says(&router, "type to search"));
    assert!(says(&router, "Avenir") && !says(&router, "Palatino"));
    types(&mut router, "PAL");
    assert!(says(&router, "Palatino"), "whatever the capitals");
    assert!(!says(&router, "Avenir") && !says(&router, "type to search"));
    keys(&mut router, &[NamedKey::Enter]);
    assert_eq!(asked(&mut router), [UI_FONT_FAMILY.set_to("Palatino")]);

    // Searched down to none it is there still, to search again or to close.
    click_on(&mut router, "Palatino");
    types(&mut router, "zz");
    assert!(!says(&router, "Avenir") && says(&router, "zz"));
    keys(&mut router, &[NamedKey::Enter]);
    assert!(says(&router, "zz"), "nothing to pick, and it stays");
    keys(&mut router, &[NamedKey::Backspace, NamedKey::Backspace]);
    assert!(says(&router, "Avenir") && says(&router, "type to search"));
    types(&mut router, "zz");
    keys(&mut router, &[NamedKey::Escape]);
    assert!(!says(&router, "zz"), "closed");
    assert_eq!(asked(&mut router), [], "and nothing is picked");
}

// A monospace font that is not marked as one is in no list of them: with
// every font listed the terminal's row offers them all, at once.
#[test]
fn with_all_fonts_listed_the_terminals_list_is_every_family_and_its_line_is_asked_for() {
    let (mut router, _shells) = flux();
    hear_of_twelve_fonts(&mut router);
    open(&mut router);
    click_on(&mut router, "Menlo");
    assert!(says(&router, "Courier") && !says(&router, "Avenir"));
    keys(&mut router, &[NamedKey::Escape]);

    click_on(&mut router, "List all fonts");
    assert_eq!(asked(&mut router), [UI_ALL_FONTS.set_to(true)]);
    assert!(router.face().interface.all_fonts);
    click_on(&mut router, "Menlo");
    assert!(says(&router, "Avenir") && says(&router, "type to search"));
    types(&mut router, "pal");
    keys(&mut router, &[NamedKey::Enter]);
    assert_eq!(asked(&mut router), [FONT_FAMILY.set_to("Palatino")]);
    assert_eq!(router.face().family, "Palatino");
}

// The old Flux's row, which there began with the next start. Here the
// window stops keeping its tabs at the press, and starts again at the
// next.
#[test]
fn restore_tabs_pressed_stops_the_window_keeping_its_tabs_and_asks_for_its_line() {
    let (mut router, _shells) = flux();
    assert!(router.layout().is_some());
    open(&mut router);
    click_on(&mut router, "Session");
    click_on(&mut router, "Restore tabs");
    assert_eq!(router.layout(), None);
    assert_eq!(asked(&mut router), [SESSION_RESTORE.set_to(false)]);
    click_on(&mut router, "Restore tabs");
    assert!(router.layout().is_some());
    assert_eq!(asked(&mut router), [SESSION_RESTORE.set_to(true)]);
}
