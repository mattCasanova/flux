// A box that holds several lines: how tall it is, in the frame of the very
// key that changes that, and what its pane shows above it.

use flux_clipboard::Held;
use flux_drawlist::Item;
use flux_engine::News;
use flux_input::{Composing, Input, Modifiers, NamedKey, Wheel};
use flux_keys::Action;
use flux_lookup::Found;
use flux_math::{Point, Size};
use flux_shell::{hand_back_bytes, submit_bytes};
use flux_testscene::{CELL, named, typed};

use crate::box_pane::{
    BEFORE_ITS_TEXT, Pane, broken, ctrl, ends, opens, replies, runs, runs_line, takes, text_of,
};
use crate::drive::{WINDOW, every_pane, handed, places};
use crate::history::entries;

const SHIFT: Modifiers = Modifiers {
    shift: true,
    control: false,
    alt: false,
    super_key: false,
};
const NONE: Modifiers = Modifiers {
    shift: false,
    ..SHIFT
};
// Those of the text, of the 96 of the window's one pane.
const COLUMNS: usize = 94;
// Its line, the folder and the branch, and the room around them.
const OVER_ITS_ROWS: f32 = 29.0;

fn ends_a_line(pane: &mut Pane) {
    assert!(pane.presses(named(NamedKey::Enter), SHIFT));
}

fn listing() -> String {
    let lines: Vec<String> = (0..50_u8).map(|line| format!("out {line}\r\n")).collect();
    lines.concat()
}

fn pastes(pane: &mut Pane, text: &str) {
    pane.board.hold(Held::Text(text.to_owned()));
    pane.router.run(Action::Paste, handed(pane.now));
}

// What is over the box of the last pane, a line a row, and how far down that
// goes.
fn above(pane: &Pane) -> (Vec<String>, f32) {
    let list = pane.router.draw_list(handed(pane.now));
    let (_, its_place) = pane.boxes().pop().expect("a box");
    let above = list.clipped().filter_map(|(item, clip)| match item {
        Item::CellGrid(grid) => {
            let clip = clip.filter(|clip| {
                clip.bottom() < its_place.origin.y
                    && (clip.origin.x + BEFORE_ITS_TEXT - its_place.origin.x).abs() < 0.01
            })?;
            let rows = text_of(grid).split('\n').map(str::to_owned).collect();
            Some((rows, clip.bottom()))
        }
        Item::Rect { .. } | Item::Text(_) | Item::Icon { .. } => None,
    });
    // With nothing over it all that is blank, and no rows are drawn.
    let line = list.rects().map(|(rect, _)| rect).find(|rect| {
        let down = its_place.origin.y - rect.origin.y;
        (down - OVER_ITS_ROWS + 1.0).abs() < 0.01 && rect.size.height <= 1.0
    });
    let foot = line.expect("the line over it").origin.y - 1.0;
    let rows = above.flat_map(|(more, clip_foot): (Vec<String>, f32)| {
        assert!((clip_foot - foot).abs() < 0.01, "they end over the line");
        more
    });
    (rows.collect(), foot)
}

// The box has room for just these rows, its header is on them, and the pane's
// own rows end above that. All of it is asked of one draw.
fn assert_holds(pane: &Pane, rows: &[&str], said: &str) {
    let (drawn, its_place) = pane.boxes().pop().expect("a box");
    assert_eq!(pane.box_rows(), rows.len(), "{said}");
    let mut text: Vec<String> = text_of(&drawn).split('\n').map(str::to_owned).collect();
    text.resize(rows.len().max(text.len()), String::new());
    assert_eq!(text, rows, "{said}");
    let (_, foot) = above(pane);
    assert!(
        (its_place.origin.y - OVER_ITS_ROWS - foot).abs() < 0.01,
        "{said}: its head is between {foot} and {its_place:?}"
    );
    let (_, row) = pane.caret_at().expect("a caret");
    assert!(usize::from(row) < rows.len(), "{said}");
}

#[test]
fn the_draw_after_each_key_has_the_boxs_rows_and_room_for_just_those() {
    let mut pane = Pane::at_a_prompt();
    let full = "x".repeat(COLUMNS);
    let nearly = "x".repeat(COLUMNS - 1);
    pane.types(&nearly);
    assert_holds(&pane, &[&nearly], "a row but for its last column");
    pane.types("x");
    assert_holds(&pane, &[&full, ""], "a full row, and the caret after it");
    assert_eq!(pane.caret_at(), Some((0, 1)));
    pane.types("y");
    assert_holds(&pane, &[&full, "y"], "one more");
    ends_a_line(&mut pane);
    assert_holds(&pane, &[&full, "y", ""], "Shift+Enter");
    pane.types("z");
    for (key, held, rows) in [
        (named(NamedKey::Backspace), NONE, &[&*full, "y", ""][..]),
        (named(NamedKey::Backspace), NONE, &[&full, "y"]),
        (named(NamedKey::Backspace), NONE, &[&full, ""]),
        // The caret alone had that row.
        (named(NamedKey::ArrowLeft), NONE, &[&full]),
        (named(NamedKey::End), NONE, &[&full, ""]),
        (typed("u"), ctrl(), &[""]),
    ] {
        assert!(pane.presses(key.clone(), held));
        assert_holds(&pane, rows, &format!("{key:?}"));
    }
    assert_eq!(pane.sent(), [b""; 0]);
}

#[test]
fn text_being_composed_makes_the_box_taller_and_dropped_no_longer() {
    let mut pane = Pane::at_a_prompt();
    let nearly = "x".repeat(COLUMNS - 1);
    pane.types(&nearly);
    let composing = Input::Composing(Composing {
        text: "\u{6f22}".to_owned(),
        marked: Some(3..3),
    });
    assert!(pane.gives(composing.clone()));
    assert_holds(&pane, &[&nearly, "\u{6f22}"], "composed");
    pane.gives(Input::FocusLost);
    assert_eq!(pane.box_rows(), 1, "with no keyboard");
    pane.gives(Input::FocusGained);
    pane.gives(composing);
    pane.gives(Input::Composing(Composing::ended()));
    assert_holds(&pane, &[&nearly], "given up");
}

#[test]
fn a_paste_of_forty_lines_shows_ten_and_scrolls_inside_to_the_caret() {
    let mut pane = Pane::at_a_prompt();
    let listing = listing();
    pane.writes(&[&*runs(), &listing, &ends()].concat());
    let lines: Vec<String> = (0..40_u8).map(|line| format!("l{line}")).collect();
    pastes(&mut pane, &lines.join("\r\n"));
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    assert_holds(&pane, &refs[30..], "the last ten");
    assert_eq!(pane.caret_at(), Some((3, 9)));
    assert_eq!(pane.sent(), [b""; 0], "nothing runs");
    let (over, _) = above(&pane);
    assert_eq!(over.last().map(String::as_str), Some("out 49"));

    for _ in 0..39_u8 {
        assert!(pane.presses(named(NamedKey::ArrowUp), NONE));
    }
    assert_holds(&pane, &refs[..10], "the first ten");
    assert_eq!(pane.caret_at(), Some((2, 0)));
    pane.enters();
    // The prompt after the listing had not been asked yet.
    let line = submit_bytes(3, lines.join("\n").as_bytes(), Some(2));
    assert_eq!(pane.sent(), [[hand_back_bytes(2, None), line].concat()]);
}

// The output is moved up by the box, and is all there a scroll away.
#[test]
fn the_output_ends_above_the_box_however_tall_that_is_and_still_scrolls() {
    let mut pane = Pane::at_a_prompt();
    let listing = listing();
    pane.writes(&[&*runs(), &listing, &ends()].concat());
    let (before, foot) = above(&pane);
    for _ in 0..3_u8 {
        ends_a_line(&mut pane);
    }
    let (now, higher) = above(&pane);
    assert!((foot - higher - 3.0 * CELL.height).abs() < 0.01);
    assert_eq!(now.last(), before.last());
    let at = Point::new(500.0, 100.0);
    pane.gives(Input::PointerMoved(at));
    pane.gives(Input::Wheel(Wheel::Lines { x: 0.0, y: 3.0 }));
    let (scrolled, _) = above(&pane);
    assert_eq!(scrolled.last().map(String::as_str), Some("out 46"));
    ends_a_line(&mut pane);
    let (typed_on, _) = above(&pane);
    assert_eq!(
        typed_on[0], scrolled[0],
        "typing leaves the view where it is"
    );
}

#[test]
fn a_small_pane_keeps_half_of_itself_and_the_smallest_shows_one_row() {
    let mut pane = Pane::at_a_prompt();
    pastes(&mut pane, "a\nb\nc\nd\ne\nf");
    // 38 points and 16 a row, in no more than half.
    for (tall, rows) in [
        (300.0, &["a", "b", "c", "d", "e", "f"][..]),
        (172.0, &["d", "e", "f"]),
        (140.0, &["e", "f"]),
        (139.0, &["f"]),
        (70.0, &["f"]),
    ] {
        pane.resizes(Size::new(WINDOW.size.width, 34.0 + tall));
        assert_holds(&pane, rows, &format!("{tall} points"));
    }
    pane.resizes(WINDOW.size);
    assert_eq!(pane.box_rows(), 6);
}

// In rows, of each pane left to right.
fn heights(pane: &Pane) -> Vec<u16> {
    let boxes = pane.boxes().into_iter();
    boxes.map(|(_, at)| CELL.fit(at.size).rows).collect()
}

#[test]
fn each_of_two_panes_has_a_box_as_tall_as_its_own_text() {
    let mut pane = Pane::at_a_prompt();
    pastes(&mut pane, "a\nb\nc");
    pane.router.run(Action::SplitRight, handed(pane.now));
    let right = every_pane(&pane.router)[1];
    pane.desk.feed(right, opens().as_bytes());
    let _drawn = pane.router.hear(News::Shell(right), handed(pane.now));
    assert_eq!(heights(&pane), [3, 1]);
    pane.types("d");
    ends_a_line(&mut pane);
    assert_eq!(heights(&pane), [3, 2]);
    pane.router.run(Action::FocusPaneLeft, handed(pane.now));
    pane.presses(typed("k"), ctrl());
    pane.presses(named(NamedKey::Backspace), NONE);
    assert_eq!(heights(&pane), [3, 2], "the c is gone and its line is not");
    pane.presses(named(NamedKey::Backspace), NONE);
    assert_eq!(heights(&pane), [2, 2]);
}

#[test]
fn a_long_line_is_wrapped_anew_at_a_new_width_with_its_box_in_the_same_draw() {
    let mut pane = Pane::at_a_prompt();
    let long = "0123456789".repeat(20);
    pastes(&mut pane, &long);
    assert_eq!(pane.box_rows(), 3);
    for wide in [900.0, 630.0, 500.0, 1000.0] {
        pane.resizes(Size::new(wide, 600.0));
        let (_, place) = places(&pane.router, Size::new(wide, 600.0))[0];
        let columns = usize::from(CELL.fit(place.size).columns) - 2;
        let characters: Vec<char> = long.chars().collect();
        let rows: Vec<String> = characters
            .chunks(columns)
            .map(|row| row.iter().collect())
            .collect();
        let mut rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        if long.len().is_multiple_of(columns) {
            rows.push("");
        }
        let shown = rows.len().saturating_sub(10);
        assert_holds(&pane, &rows[shown..], &format!("{wide}"));
    }
}

fn up(pane: &mut Pane) -> bool {
    pane.presses(named(NamedKey::ArrowUp), NONE)
}

fn down(pane: &mut Pane) -> bool {
    pane.presses(named(NamedKey::ArrowDown), NONE)
}

#[test]
fn up_goes_into_a_command_of_three_lines_and_through_it_with_the_box_as_tall_as_each() {
    let mut pane = Pane::at_a_prompt();
    let found = Found::Before(entries(&["one", "for f in a\ndo\n\techo $f; done", "two"]));
    let _nothing_drawn = pane.router.hear(News::History(found), handed(pane.now));
    let of_three = ["for f in a", "do", "        echo $f; done"];
    assert!(up(&mut pane));
    assert_holds(&pane, &["two"], "the newest");
    for row in [2, 1, 0] {
        assert!(up(&mut pane));
        assert_holds(&pane, &of_three, "the one of three");
        assert_eq!(pane.caret_at().map(|(_, at)| at), Some(row));
    }
    assert!(up(&mut pane));
    assert_holds(&pane, &["one"], "past it");
    for rows in [&of_three[..], &["two"], &[""]] {
        assert!(down(&mut pane));
        assert_holds(&pane, rows, "and back");
    }
    assert!(!down(&mut pane));
}

// It keeps its height until its line is drawn in the column.
#[test]
fn from_enter_to_the_next_prompt_the_box_goes_from_its_rows_to_one() {
    let mut pane = Pane::at_a_prompt();
    pastes(&mut pane, "for i in 1 2\ndo echo $i\ndone");
    pane.enters();
    let line = submit_bytes(2, b"for i in 1 2\ndo echo $i\ndone", None);
    assert_eq!(pane.sent(), [line], "one line, whatever is in it");
    assert_eq!((pane.box_rows(), pane.caret()), (3, None));
    pane.writes(&takes(2));
    let is_empty = |now: &Pane| now.line().is_some_and(|drawn| drawn.rows.is_empty());
    assert!(is_empty(&pane));
    assert_eq!(pane.box_rows(), 3, "its room is kept");
    pane.writes("for i in 1 2\r\ndo echo $i");
    assert_eq!(pane.box_rows(), 2, "and given up a row for a row");
    pane.writes(&["\r\ndone", &*runs_line("x"), "1\r\n2\r\n"].concat());
    let (rows, _) = above(&pane);
    assert_eq!(
        rows,
        ["", "for i in 1 2", "do echo $i", "done", "1", "2"][1..]
    );
    assert_eq!(pane.box_rows(), 1);
    pane.writes(&ends());
    assert_holds(&pane, &[""], "the next prompt");
}

// Its text is there still, and the command has the room.
#[test]
fn a_command_whose_line_had_no_word_said_of_it_runs_over_a_box_of_one_row() {
    let mut pane = Pane::at_a_prompt();
    pastes(&mut pane, "a\nb\nc");
    pane.enters();
    let reply = broken(&takes(2));
    pane.writes(&[&*reply, "a\r\nb\r\nc", &runs(), "out"].concat());
    assert_eq!((pane.box_rows(), pane.text().as_str()), (1, "c"));
    pane.writes(&["\r\n", &*ends()].concat());
    assert_eq!((pane.box_rows(), pane.text().as_str()), (3, "a\nb\nc"));
    pane.passes(crate::box_pane::ASKS_AFTER);
    pane.writes(&replies(3, Some(2), "line="));
    assert_holds(&pane, &[""], "it had run");
}

#[test]
fn an_interrupt_and_a_hand_back_change_the_height_with_the_text() {
    let mut pane = Pane::new();
    pane.writes(&opens());
    pane.passes(crate::box_pane::ASKS_AFTER);
    pane.types("c");
    pane.writes(&replies(1, None, "line=a%0Ab%0A"));
    assert_holds(&pane, &["a", "b", "c"], "handed back");
    pane.presses(typed("c"), ctrl());
    assert_holds(&pane, &[""], "an interrupt");
}

const MOST: usize = 64 * 1024;

#[test]
fn a_paste_too_long_for_a_command_puts_in_nothing_and_a_notice_says_so() {
    let mut pane = Pane::at_a_prompt();
    pane.types("ls");
    pastes(&mut pane, &"x".repeat(MOST - 1));
    assert_holds(&pane, &["ls"], "nothing went in");
    let list = pane.router.draw_list(handed(pane.now));
    let too_long = "too long to paste: a command holds 64 KB at most";
    assert!(list.texts().any(|text| text.content == too_long));
    pastes(&mut pane, &"x".repeat(MOST - 2));
    assert_eq!(pane.box_rows(), 10, "just the most");
    assert!(!pane.presses(typed("y"), NONE), "and a key does nothing");
}

// Both were typed by a person, and all of it runs.
#[test]
fn a_hand_back_before_a_full_box_is_more_than_the_most_and_all_of_it_is_submitted() {
    let mut pane = Pane::new();
    pane.writes(&opens());
    pane.passes(crate::box_pane::ASKS_AFTER);
    let (ahead, typed_here) = ("a".repeat(MOST), "b".repeat(MOST));
    pastes(&mut pane, &typed_here);
    pane.writes(&replies(1, None, &format!("line={ahead}")));
    pane.sent();
    pane.enters();
    let whole = [ahead, typed_here].concat();
    assert_eq!(pane.sent(), [submit_bytes(2, whole.as_bytes(), None)]);
}
