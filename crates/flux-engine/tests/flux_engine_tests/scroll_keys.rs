// The keys that scroll a pane's view through the lines kept, and the bar at
// the pane's edge that says where the view is.

use flux_drawlist::Item;
use flux_input::{Input, KeyInput, Modifiers, NamedKey};
use flux_keys::Action;
use flux_math::Rect;
use flux_testscene::named;

use crate::box_pane::{ASKS_AFTER, Pane, ends, replies, runs, text_of};
use crate::drive::{Drive as _, ON_THE_SEARCH, WINDOW, click, handed, places};

const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
const ALT: Modifiers = Modifiers { alt: true, ..NONE };

fn listing() -> String {
    let lines: Vec<String> = (0..100_u8).map(|line| format!("line {line}\r\n")).collect();
    lines.concat()
}

// At a prompt, under a command that wrote a hundred lines.
fn listed() -> Pane {
    let mut pane = Pane::at_a_prompt();
    pane.writes(&[&*runs(), &listing(), &ends()].concat());
    pane.passes(ASKS_AFTER);
    let _asked = pane.sent();
    pane.writes(&replies(2, None, "line="));
    pane
}

// A command that has written a hundred lines and runs still: the keys are
// its own.
fn listing_still() -> Pane {
    let mut pane = Pane::at_a_prompt();
    pane.writes(&[&*runs(), &listing()].concat());
    pane
}

// Which of the hundred lines are in view, first and last.
fn in_view(pane: &Pane) -> (usize, usize) {
    let drawn = pane.router.draw_list(handed(pane.now));
    let grids = drawn.items().iter().filter_map(|item| match item {
        Item::CellGrid(grid) => Some(text_of(grid)),
        Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
    });
    let texts: Vec<String> = grids.collect();
    let lines = texts.iter().flat_map(|text| text.lines());
    let numbers: Vec<usize> = lines
        .filter_map(|line| line.strip_prefix("line ")?.trim().parse().ok())
        .collect();
    let first = numbers.iter().min().expect("a line in view");
    let last = numbers.iter().max().expect("a line in view");
    (*first, *last)
}

// The bar's track and its thumb, where the pane has one: three points wide,
// one in from the pane's right edge.
fn bar(pane: &Pane) -> Option<(Rect, Rect)> {
    let (_, place) = places(&pane.router, WINDOW.size)[0];
    let list = pane.router.draw_list(handed(pane.now));
    let at_the_edge = |rect: &Rect| {
        (rect.origin.x - (place.right() - 4.0)).abs() < 0.01 && (rect.size.width - 3.0).abs() < 0.01
    };
    let mut rects = list.rects().map(|(rect, _)| rect).filter(at_the_edge);
    Some((rects.next()?, rects.next()?))
}

#[test]
fn page_up_at_a_prompt_shows_as_much_again_of_the_older_lines_and_page_down_comes_back() {
    let mut pane = listed();
    let (first, last) = in_view(&pane);
    assert_eq!(last, 99, "at rest the newest are in view");
    assert_eq!(bar(&pane), None, "and a view at rest has no bar");

    assert!(pane.presses(named(NamedKey::PageUp), NONE));
    let (first_above, last_above) = in_view(&pane);
    assert!(first_above < first && last_above < last);
    assert!(
        first.abs_diff(last_above) <= 1,
        "a page is what the pane shows: {last_above} is the last, and {first} was the first"
    );
    assert_eq!(pane.sent(), [b""; 0], "the shell is sent no key");

    assert!(pane.presses(named(NamedKey::PageDown), NONE));
    assert_eq!(in_view(&pane), (first, last));
    assert_eq!(bar(&pane), None);
}

#[test]
fn alt_with_an_arrow_goes_a_line_at_a_time() {
    let mut pane = listed();
    let (first, last) = in_view(&pane);
    assert!(pane.presses(named(NamedKey::ArrowUp), ALT));
    assert!(pane.presses(named(NamedKey::ArrowUp), ALT));
    let (two_up, _) = in_view(&pane);
    assert_eq!(two_up + 2, first);
    assert!(pane.presses(named(NamedKey::ArrowDown), ALT));
    assert_eq!(in_view(&pane).0 + 1, first);
    assert!(pane.presses(named(NamedKey::ArrowDown), ALT));
    assert_eq!(in_view(&pane), (first, last), "at rest again");
    assert_eq!(pane.sent(), [b""; 0]);
}

// The key as the system sends it again while it is held down.
fn holds(pane: &mut Pane, key: NamedKey, held: Modifiers) -> bool {
    pane.gives(Input::Modifiers(held));
    let again = KeyInput {
        repeat: true,
        ..named(key)
    };
    let drawn = pane.gives(Input::Key(again));
    pane.gives(Input::Modifiers(Modifiers::default()));
    drawn
}

#[test]
fn a_key_held_down_goes_on_scrolling() {
    let mut pane = listed();
    let (first, _) = in_view(&pane);
    assert!(pane.presses(named(NamedKey::ArrowUp), ALT));
    assert!(holds(&mut pane, NamedKey::ArrowUp, ALT));
    assert!(holds(&mut pane, NamedKey::ArrowUp, ALT));
    assert_eq!(in_view(&pane).0 + 3, first, "a line a time it is sent");
    assert!(holds(&mut pane, NamedKey::PageUp, NONE));
    assert!(in_view(&pane).1 < first, "and a page");
    assert_eq!(pane.sent(), [b""; 0]);
}

// One whose program reads it, as `less` does, is that program's each time
// too: held down it goes on paging there.
#[test]
fn a_key_held_down_while_a_program_has_the_keys_is_sent_it_again() {
    let mut pane = listing_still();
    pane.presses(named(NamedKey::PageUp), NONE);
    holds(&mut pane, NamedKey::PageUp, NONE);
    holds(&mut pane, NamedKey::ArrowDown, ALT);
    assert_eq!(
        pane.sent(),
        [&b"\x1b[5~"[..], b"\x1b[5~", b"\x1b[1;3B"],
        "none of them is swallowed as the rest of a chord"
    );
    assert_eq!(bar(&pane), None);
}

// Its thumb is higher the further up the view is, and it is gone at rest.
#[test]
fn a_view_scrolled_has_a_bar_at_its_pane_s_edge_whose_thumb_says_how_far() {
    let mut pane = listed();
    pane.presses(named(NamedKey::PageUp), NONE);
    let (track, thumb) = bar(&pane).expect("a bar while it is scrolled");
    let (_, place) = places(&pane.router, WINDOW.size)[0];
    assert_eq!(track.origin.y, place.origin.y);
    assert!(thumb.size.height < track.size.height);
    assert!(
        thumb.origin.y > track.origin.y,
        "not at the oldest line yet"
    );
    pane.presses(named(NamedKey::PageUp), NONE);
    let (_, higher) = bar(&pane).expect("a bar still");
    assert!(higher.origin.y < thumb.origin.y);
    for _ in 0..10_u8 {
        pane.presses(named(NamedKey::PageUp), NONE);
    }
    let (_, at_the_top) = bar(&pane).expect("a bar still");
    assert!((at_the_top.origin.y - track.origin.y).abs() < 0.01);
    assert_eq!(in_view(&pane).0, 0, "the oldest line is in view");
}

#[test]
fn what_is_typed_after_a_key_scrolled_puts_the_view_at_rest() {
    let mut pane = listed();
    let at_rest = in_view(&pane);
    pane.presses(named(NamedKey::PageUp), NONE);
    assert_eq!(pane.desk.rested(), []);
    pane.types("ls");
    pane.enters();
    assert_eq!(pane.desk.rested(), [pane.id]);
    assert_eq!(in_view(&pane).1, at_rest.1);
}

// The old Flux's rule: a program that reads keys reads PageUp too.
#[test]
fn while_a_program_has_the_keys_they_are_its_own_and_scroll_nothing() {
    let mut pane = listing_still();
    let at_rest = in_view(&pane);
    for (key, held, sent) in [
        (NamedKey::PageUp, NONE, &b"\x1b[5~"[..]),
        (NamedKey::PageDown, NONE, b"\x1b[6~"),
        (NamedKey::ArrowUp, ALT, b"\x1b[1;3A"),
        (NamedKey::ArrowDown, ALT, b"\x1b[1;3B"),
    ] {
        pane.presses(named(key), held);
        assert_eq!(pane.sent(), [sent], "{key:?}");
        assert_eq!(in_view(&pane), at_rest, "{key:?}");
        assert_eq!(bar(&pane), None, "{key:?}");
    }
}

// A line of the menu bar is no key, and nobody's to read.
#[test]
fn its_line_in_the_menu_bar_scrolls_while_a_program_has_the_keys() {
    let mut pane = listing_still();
    let (first, _) = in_view(&pane);
    pane.router.act(Action::ScrollLineUp);
    assert_eq!(in_view(&pane).0 + 1, first);
    assert!(bar(&pane).is_some());
    pane.router.act(Action::ScrollPageUp);
    assert!(in_view(&pane).1 < first);
    pane.router.act(Action::ScrollPageDown);
    pane.router.act(Action::ScrollLineDown);
    assert_eq!(in_view(&pane).0, first);
    assert_eq!(pane.sent(), [b""; 0]);
}

#[test]
fn while_the_sidebar_has_the_keys_they_scroll_nothing() {
    let mut pane = listed();
    let at_rest = in_view(&pane);
    click(&mut pane.router, ON_THE_SEARCH);
    pane.presses(named(NamedKey::PageUp), NONE);
    pane.presses(named(NamedKey::ArrowUp), ALT);
    assert_eq!(in_view(&pane), at_rest);
    assert_eq!(bar(&pane), None);
}
