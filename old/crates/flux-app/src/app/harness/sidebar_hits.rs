//! Where a press on the sidebar lands: on each row, on each row's
//! close button, and at the edges between them. The places are
//! written out in pixels for the test app's 2x screen, so they hold
//! whatever code works them out: a row is 92 px tall, the first
//! starts 68 px under the titlebar (12 px of pad, then the 56 px band
//! that holds the plus), and the close button is a 36 px
//! square whose left edge is 58 px in from the panel's right edge
//! and whose top is 28 px under its row's.

use flux_types::num;

use crate::keys::Action;

use super::test_app::{RUNNING, TestApp};

/// A row's height, in pixels.
const ROW: f64 = 92.0;
/// From the titlebar's foot to the first row's top.
const FIRST: f64 = 68.0;
/// How many rows fit the test app's 1000 px window: ten with no
/// titlebar, nine under the 68 px one of macOS.
const FIT: usize = if cfg!(target_os = "macos") { 9 } else { 10 };
/// The close button: its side, how far its left edge is in from the
/// panel's right edge, and how far its top is under its row's.
const BUTTON: f64 = 36.0;
const BUTTON_IN: f64 = 58.0;
const BUTTON_DOWN: f64 = 28.0;

/// The top of row `row`, in pixels from the window's top.
fn top_of(t: &TestApp, row: usize) -> f64 {
    f64::from(t.app.view.titlebar_height_px()) + FIRST + ROW * num::f64_from_usize(row)
}

/// The panel's right edge.
fn edge(t: &TestApp) -> f64 {
    f64::from(t.app.sidebar_width_px())
}

/// The middle of row `row`'s close button.
fn button_of(t: &TestApp, row: usize) -> (f64, f64) {
    (
        edge(t) - BUTTON_IN + BUTTON / 2.0,
        top_of(t, row) + BUTTON_DOWN + BUTTON / 2.0,
    )
}

/// The test app with `count` tabs in all, the last on screen.
fn with_tabs(count: usize) -> Option<TestApp> {
    let mut t = TestApp::new()?;
    for _ in 1..count {
        t.act(Action::NewTab);
    }
    assert_eq!((t.tabs(), t.current_tab()), (count, count - 1));
    Some(t)
}

/// A press in the middle of each row shows its tab. A row that would
/// end past the window's foot is not drawn, and a press on the part
/// of it that would show is on the panel's blank.
#[test]
fn a_press_on_each_row_shows_its_tab() {
    let Some(mut t) = with_tabs(11) else { return };
    assert!(top_of(&t, FIT - 1) + ROW <= 1000.0 && top_of(&t, FIT) + ROW > 1000.0);
    for row in (0..FIT).rev() {
        t.click(100.0, top_of(&t, row) + ROW / 2.0);
        assert_eq!(t.current_tab(), row, "row {row}");
        assert_eq!(t.app.sidebar.hovered_row(), Some(row));
    }
    // A shorter window: the last of them would end below its foot.
    let last = FIT - 1;
    t.app.handle_resize(1600, 950);
    assert!(top_of(&t, last) + 20.0 < 950.0 && top_of(&t, last) + ROW > 950.0);
    t.click(100.0, top_of(&t, last) + 20.0);
    assert_eq!(t.current_tab(), 0, "a row not drawn was pressed");
    assert!(t.app.sidebar.offers_nothing());
    t.click(100.0, top_of(&t, last - 1) + ROW / 2.0);
    assert_eq!(t.current_tab(), last - 1, "the last row drawn");
}

/// A row begins on its first pixel and ends before the next row's;
/// there is no row above the first or below the last. Across, a row
/// is the panel's width and no more.
#[test]
fn a_row_runs_from_its_first_pixel_to_the_next_rows() {
    let Some(mut t) = with_tabs(3) else { return };
    let at = |t: &mut TestApp, y: f64| t.app.tab_at_pixel(100.0, y);
    let above = top_of(&t, 0) - 0.5;
    assert_eq!(at(&mut t, above), None, "above the first row");
    for row in 0..3 {
        let (first, last) = (top_of(&t, row), top_of(&t, row) + ROW - 0.5);
        assert_eq!(at(&mut t, first), Some(row), "row {row}'s first pixel");
        assert_eq!(at(&mut t, last), Some(row), "its last");
    }
    let below = top_of(&t, 3);
    assert_eq!(at(&mut t, below), None, "below the last row");
    let (y, right) = (top_of(&t, 1) + 1.0, edge(&t));
    assert_eq!(t.app.tab_at_pixel(0.0, y), Some(1), "the panel's left edge");
    assert_eq!(t.app.tab_at_pixel(right - 0.5, y), Some(1));
    assert_eq!(t.app.tab_at_pixel(right, y), None, "past its right");
    assert_eq!(t.app.tab_at_pixel(-0.5, y), None, "before its left");
}

/// Each row's close button is where it was, and only the hovered
/// row's can be pressed. Its edges: in on its first pixel, out half
/// a pixel before it and on the pixel after its last.
#[test]
fn each_rows_close_button_is_where_it_was() {
    let Some(mut t) = with_tabs(4) else { return };
    let close = |t: &mut TestApp, x: f64, y: f64| t.app.tab_close_at_pixel(x, y);
    for row in 0..4 {
        let (x, y) = button_of(&t, row);
        t.move_to(x, y);
        assert_eq!(t.app.sidebar.hovered_row(), Some(row));
        let (left, top) = (x - BUTTON / 2.0, y - BUTTON / 2.0);
        assert_eq!(
            close(&mut t, left, top),
            Some(row),
            "row {row}'s first pixel"
        );
        let last = (left + BUTTON - 0.5, top + BUTTON - 0.5);
        assert_eq!(close(&mut t, last.0, last.1), Some(row), "its last");
        assert_eq!(close(&mut t, left - 0.5, top), None, "left of it");
        assert_eq!(close(&mut t, left, top - 0.5), None, "above it");
        assert_eq!(close(&mut t, left + BUTTON, top), None, "right of it");
        assert_eq!(close(&mut t, left, top + BUTTON), None, "below it");
        let other = button_of(&t, (row + 1) % 4);
        assert_eq!(close(&mut t, other.0, other.1), None, "a row not hovered");
    }
}

/// A press on the hovered row's close button closes that tab and
/// leaves the one on screen; a press just beside it shows the row's
/// tab.
#[test]
fn a_press_on_a_close_button_closes_that_tab() {
    let Some(mut t) = with_tabs(4) else { return };
    let (x, y) = button_of(&t, 1);
    t.click(x, y);
    assert_eq!((t.tabs(), t.current_tab()), (3, 2), "tab 1 closed");
    t.click(x - BUTTON / 2.0 - 1.0, y);
    assert_eq!((t.tabs(), t.current_tab()), (3, 1), "beside it: shown");
}

/// The card stands beside the panel, level with the row it is for.
#[test]
fn the_card_is_level_with_its_row() {
    let Some(mut t) = with_tabs(3) else { return };
    for row in 0..3 {
        t.move_to(100.0, top_of(&t, row) + ROW / 2.0);
        let (_, left, top) = t.app.sidebar.last_card.clone().expect("a card");
        // Whole pixels, so compared as whole numbers.
        let whole = num::i64_from_f64;
        assert_eq!(i64::from(left), whole(edge(&t)), "row {row}");
        assert_eq!(i64::from(top), whole(top_of(&t, row)), "row {row}");
    }
}

/// The rail, opened, has its rows where the full panel has them.
#[test]
fn an_open_rails_rows_are_the_panels() {
    let Some(mut t) = with_tabs(3) else { return };
    let (_, full, _) = t.open_rail();
    for row in 0..3 {
        let y = top_of(&t, row) + ROW / 2.0;
        assert_eq!(t.app.tab_at_pixel(full - 1.0, y), Some(row), "row {row}");
    }
    let (x, y) = (full - BUTTON_IN + 1.0, top_of(&t, 2) + BUTTON_DOWN + 1.0);
    t.move_to(x, y);
    assert_eq!(t.app.tab_close_at_pixel(x, y), Some(2));
}

/// A press meets the rows of the tabs as they are now, not as they
/// were last drawn. A tab goes as its shell exits, then another by a
/// road that draws nothing (the model changed behind the panel's
/// back): with nothing drawn between, where each one's row was is the
/// panel's blank.
#[test]
fn a_press_meets_the_rows_as_the_tabs_are_now() {
    let Some(mut t) = with_tabs(4) else { return };
    let middle = |t: &TestApp, row: usize| top_of(t, row) + ROW / 2.0;
    t.exit(3);
    assert_eq!(t.tabs(), 3);
    let gone = middle(&t, 3);
    assert_eq!(
        t.app.tab_at_pixel(100.0, gone),
        None,
        "the exited shell's row"
    );
    assert!(!t.app.term.mux.close_tab(0), "a tab left");
    let gone = middle(&t, 2);
    assert_eq!(
        t.app.tab_at_pixel(100.0, gone),
        None,
        "a row not drawn again"
    );
    let kept = middle(&t, 1);
    assert_eq!(t.app.tab_at_pixel(100.0, kept), Some(1));
    // The press itself: on the blank it shows nothing new.
    let before = t.current_tab();
    t.click(100.0, gone);
    assert_eq!((t.tabs(), t.current_tab()), (2, before));
}

/// A press in the resize strip, just inside the panel beside a row,
/// is the edge's: it takes hold of the edge and shows no tab. Just
/// clear of the strip it is the row's.
#[test]
fn a_press_in_the_strip_beside_a_row_takes_the_edge() {
    let Some(mut t) = with_tabs(2) else { return };
    // The strip reaches 3 points, 6 pixels, either side of the edge.
    let (inmost, y) = (edge(&t) - 6.0, top_of(&t, 0) + ROW / 2.0);
    t.move_to(inmost, y);
    t.mouse_down();
    assert!(t.app.mouse.sidebar_drag().is_some(), "the edge is held");
    t.mouse_up();
    assert_eq!(t.current_tab(), 1, "no tab shown");
    t.click(inmost - 1.0, y);
    assert_eq!(t.current_tab(), 0, "beside the strip: the row's");
}

/// Tabs that go or trade places by a road that draws nothing: a
/// press meets the tab now in the row, not the one the row was last
/// drawn for. What each row stands for is held to the tabs before the
/// press is read.
#[test]
fn a_press_after_the_tabs_change_unseen_meets_the_tab_now_there() {
    let Some(mut t) = with_tabs(4) else { return };
    let middle = |t: &TestApp, row: usize| top_of(t, row) + ROW / 2.0;
    assert!(!t.app.term.mux.close_tab(1), "a tab left");
    for row in 0..3 {
        let y = middle(&t, row);
        assert_eq!(t.app.tab_at_pixel(100.0, y), Some(row), "row {row}");
    }
    let gone = middle(&t, 3);
    assert_eq!(t.app.tab_at_pixel(100.0, gone), None, "the last row went");
    // As many rows as before, in another order.
    t.app.term.mux.tabs.swap(0, 2);
    for row in 0..3 {
        let y = middle(&t, row);
        assert_eq!(t.app.tab_at_pixel(100.0, y), Some(row), "row {row}");
    }
}

/// With the tabs as they were, a pointer moving over the rows draws
/// nothing, though a bar slides that a fresh look at the tabs would
/// move on: what was last drawn stands. (Every road to the renderer's
/// rows replaces or changes `last_drawn`.)
#[test]
fn a_pointer_that_only_moves_draws_nothing() {
    let Some(mut t) = with_tabs(3) else { return };
    t.stop_clock();
    t.feed(1, RUNNING);
    let sweep = t.drawn_entries()[1].sweep;
    assert!(
        matches!(sweep, Some(flux_renderer::Sweep::Sliding(_))),
        "{sweep:?}"
    );
    let drawn = t.app.sidebar.last_drawn.clone();
    for row in 0..3 {
        t.app.clock_ahead += std::time::Duration::from_millis(40);
        let (x, y) = button_of(&t, row);
        assert_eq!(t.app.tab_at_pixel(x, y), Some(row), "row {row}");
        assert_eq!(t.app.tab_close_at_pixel(x, y), None, "not hovered");
    }
    assert!(
        t.app.sidebar.last_drawn == drawn,
        "a pointer drew the panel"
    );
    t.app.update_sidebar();
    assert!(t.app.sidebar.last_drawn != drawn, "the bar moves on");
}

/// A press on the hovered row's close button as the rail has just
/// finished opening, with no frame since: the last frame, drawn part
/// open, had no button, and the press still closes the row's tab, not
/// shows it.
#[test]
fn a_close_press_as_the_rail_finishes_opening_closes() {
    let Some(mut t) = with_tabs(3) else { return };
    t.stop_clock();
    t.act(Action::SidebarRail);
    t.move_to(edge(&t) / 2.0, top_of(&t, 1) + ROW / 2.0);
    assert_eq!(t.app.sidebar.hovered_row(), Some(1));
    // A frame most of the way open, its words nearly all shown.
    t.app.clock_ahead += std::time::Duration::from_millis(120);
    t.app.update_sidebar();
    t.app.clock_ahead += crate::rail::TRAVEL;
    let full = f64::from(t.app.sidebar_drawn_px(t.app.now()));
    let (x, y) = (full - BUTTON_IN + 1.0, top_of(&t, 1) + BUTTON_DOWN + 1.0);
    assert_eq!(t.app.tab_close_at_pixel(x, y), Some(1));
}

/// The tabs' ids, top to bottom.
fn ids(t: &TestApp) -> Vec<u64> {
    t.app.term.mux.tabs.iter().map(|tab| tab.id).collect()
}

/// A shell exits in a background tab and its tab goes; then comes a
/// press where the pointer already was, with no move and no frame
/// between. Each press meets the tab whose row is there now: on a
/// row, the tab that moved up into it; on a close button whose row a
/// tab above it left, the tab that moved up into that row; on a close
/// button with nothing gone above, its own tab; where a row no longer
/// is, nothing.
///
/// The second of those is master's behaviour, kept, not a choice made
/// here: a press closes the tab in that row now, which may not be the
/// tab the last frame on screen showed there.
#[test]
fn after_a_shell_exits_a_press_meets_the_tab_now_there() {
    let Some(mut t) = with_tabs(7) else { return };
    // The tabs' ids; tab n's shell is shell n.
    let id = ids(&t);
    let press = |t: &mut TestApp| {
        t.mouse_down();
        t.mouse_up();
    };
    // On row 2 (tab 2), tab 1's shell exits: tab 3 moves up into it.
    t.move_to(100.0, top_of(&t, 2) + ROW / 2.0);
    t.exit(1);
    assert_eq!(ids(&t), [id[0], id[2], id[3], id[4], id[5], id[6]]);
    press(&mut t);
    let shown = t.app.term.mux.tabs[t.current_tab()].id;
    assert_eq!(shown, id[3], "the row's tab now");
    // On row 1's close button (tab 2), tab 0's shell exits above it:
    // tab 3 moves up into row 1, and it is tab 3 that closes.
    let (x, y) = button_of(&t, 1);
    t.move_to(x, y);
    t.exit(0);
    press(&mut t);
    assert_eq!(ids(&t), [id[2], id[4], id[5], id[6]], "row 1's tab now");
    // On row 0's close button (tab 2), tab 6's shell exits below it.
    let (x, y) = button_of(&t, 0);
    t.move_to(x, y);
    t.exit(6);
    press(&mut t);
    assert_eq!(ids(&t), [id[4], id[5]], "tab 2 closed, as its button said");
    // On row 1's close button (tab 5), tab 4's shell exits: the row
    // the pointer was over is gone, and a press closes nothing.
    let (x, y) = button_of(&t, 1);
    t.move_to(x, y);
    t.exit(4);
    assert_eq!(ids(&t), [id[5]]);
    press(&mut t);
    assert_eq!(ids(&t), [id[5]], "nothing closed");
}

/// A resize that leaves the hovered row below the window's foot
/// leaves it undrawn, and takes its card down. (Master placed the card
/// level with where the row would have been, below the foot.)
#[test]
fn a_rows_card_goes_when_a_resize_leaves_the_row_undrawn() {
    let Some(mut t) = with_tabs(11) else { return };
    let last = FIT - 1;
    t.move_to(100.0, top_of(&t, last) + ROW / 2.0);
    let (_, _, top) = t.app.sidebar.last_card.clone().expect("a card");
    assert_eq!(i64::from(top), num::i64_from_f64(top_of(&t, last)));
    t.app.handle_resize(1600, 950);
    assert_eq!(
        t.app.sidebar.hovered_row(),
        Some(last),
        "the pointer did not move"
    );
    assert!(
        t.app.sidebar.last_card.is_none(),
        "a card for a row not drawn"
    );
}
