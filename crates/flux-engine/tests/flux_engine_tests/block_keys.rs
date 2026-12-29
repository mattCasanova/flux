// The block a person picks out of a pane's, with a key or a press, and what
// the keys that work on a block do with it.

use flux_clipboard::Held;
use flux_drawlist::Item;
use flux_input::{Button, Input, Modifiers, NamedKey, Press};
use flux_keys::Action;
use flux_math::{Point, Rect};
use flux_testscene::{CELL, named};

use crate::box_pane::{ASKS_AFTER, Pane, ends, replies, runs, runs_line, text_of};
use crate::drive::{RIGHT_PRESS, WINDOW, handed, places};

const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
const ONE: &str = "echo one\none";
const TWO: &str = "echo two\ntwo";

// The shell is asked for its line at each prompt, and says it has none.
fn at_the_next_prompt(pane: &mut Pane, prompt: u32) {
    pane.passes(ASKS_AFTER);
    let _asked = pane.sent();
    pane.writes(&replies(prompt, None, "line="));
}

// At a prompt, under `echo one` and `echo two`, each of which wrote its word.
fn after_two() -> Pane {
    let mut pane = Pane::at_a_prompt();
    for (prompt, word) in [(2, "one"), (3, "two")] {
        let line = runs_line(&format!("echo {word}"));
        pane.writes(&[&*line, word, "\r\n", &ends()].concat());
        at_the_next_prompt(&mut pane, prompt);
    }
    pane
}

// Under a command that wrote a hundred lines, and `echo two` after it.
fn after_a_long_one() -> Pane {
    let mut pane = Pane::at_a_prompt();
    let lines: Vec<String> = (0..100_u8).map(|line| format!("line {line}\r\n")).collect();
    pane.writes(&[&*runs_line("seq"), &lines.concat(), &ends()].concat());
    at_the_next_prompt(&mut pane, 2);
    pane.writes(&[&*runs_line("echo two"), "two\r\n", &ends()].concat());
    at_the_next_prompt(&mut pane, 3);
    pane
}

// Where the block picked is washed. None where none is.
fn wash(pane: &Pane) -> Option<Rect> {
    let color = pane.router.theme().ui.block_selected;
    let list = pane.router.draw_list(handed(pane.now));
    let mut washes = list.rects().filter(|(_, its)| *its == color);
    washes.next().map(|(rect, _)| rect)
}

// With nothing selected, the copy key copies the block picked out: so which it is.
fn copied(pane: &mut Pane) -> Option<String> {
    pane.board.hold(Held::Nothing);
    pane.presses_action(Action::Copy);
    pane.board.text()
}

fn steps(pane: &mut Pane, key: NamedKey) -> bool {
    let action = if key == NamedKey::ArrowUp {
        Action::PrevBlock
    } else {
        Action::NextBlock
    };
    pane.presses_action(action)
}

// The lines of output in view.
fn in_view(pane: &Pane) -> Vec<String> {
    let drawn = pane.router.draw_list(handed(pane.now));
    let grids = drawn.items().iter().filter_map(|item| match item {
        Item::CellGrid(grid) => Some(text_of(grid)),
        Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
    });
    let texts: Vec<String> = grids.collect();
    let lines = texts.iter().flat_map(|text| text.lines());
    lines.map(|line| line.trim_end().to_owned()).collect()
}

fn says(pane: &Pane, words: &str) -> bool {
    let list = pane.router.draw_list(handed(pane.now));
    list.texts().any(|text| text.content == words)
}

// Where a column of the output's row is, counted up from the last, which is
// nought. The box has 35 points under it.
fn on_row(pane: &Pane, up: f32, column: f32) -> Point {
    let (_, place) = places(&pane.router, WINDOW.size)[0];
    Point::new(
        place.origin.x + column * CELL.width,
        place.bottom() - 35.0 - (up + 0.5) * CELL.height,
    )
}

fn button(press: Press) -> Input {
    Input::Button {
        button: Button::Left,
        press,
    }
}

fn clicks(pane: &mut Pane, at: Point) {
    pane.gives(Input::PointerMoved(at));
    pane.gives(button(Press::Pressed));
    pane.gives(button(Press::Released));
}

fn runs_from_the_menu_bar(pane: &mut Pane, action: Action) {
    pane.router.run(action, handed(pane.now));
}

#[test]
fn the_keys_step_from_the_newest_block_up_to_the_oldest_and_down_past_the_newest_to_none() {
    let mut pane = after_two();
    assert_eq!(wash(&pane), None);
    assert_eq!(copied(&mut pane), None, "none is picked yet");
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    let newest = wash(&pane).expect("the newest is washed");
    assert_eq!(copied(&mut pane).as_deref(), Some(TWO));
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    let oldest = wash(&pane).expect("the one above is");
    assert!(oldest.origin.y < newest.origin.y);
    assert_eq!(copied(&mut pane).as_deref(), Some(ONE));
    let _asked = steps(&mut pane, NamedKey::ArrowUp);
    assert_eq!(wash(&pane), Some(oldest), "none is above it");
    assert!(steps(&mut pane, NamedKey::ArrowDown));
    assert_eq!(wash(&pane), Some(newest));
    assert!(steps(&mut pane, NamedKey::ArrowDown));
    assert_eq!(wash(&pane), None, "past the newest is the prompt");
    assert_eq!(copied(&mut pane), None);
    assert_eq!(pane.sent(), [b""; 0], "the shell is sent none of it");
}

#[test]
fn a_step_to_a_block_out_of_view_brings_its_header_to_the_pane_s_top() {
    let mut pane = after_a_long_one();
    assert!(!in_view(&pane).contains(&"line 0".to_owned()));
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    let (_, place) = places(&pane.router, WINDOW.size)[0];
    let washed = wash(&pane).expect("the long one is picked");
    assert_eq!(washed.origin.y, place.origin.y, "from the pane's top");
    assert!(in_view(&pane).contains(&"line 0".to_owned()));
    assert!(steps(&mut pane, NamedKey::ArrowDown));
    assert!(steps(&mut pane, NamedKey::ArrowDown));
    assert_eq!(wash(&pane), None);
    assert!(in_view(&pane).contains(&"two".to_owned()), "at rest again");
}

#[test]
fn with_a_block_picked_and_nothing_typed_the_plain_arrows_step_too() {
    let mut pane = after_two();
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    assert!(pane.presses(named(NamedKey::ArrowUp), NONE));
    assert_eq!(copied(&mut pane).as_deref(), Some(ONE));
    assert!(pane.presses(named(NamedKey::ArrowDown), NONE));
    assert_eq!(copied(&mut pane).as_deref(), Some(TWO));
    assert!(pane.presses(named(NamedKey::ArrowDown), NONE));
    assert_eq!(wash(&pane), None);
    assert_eq!(pane.text().trim(), "", "the box's line is as it was");
}

#[test]
fn what_is_typed_an_escape_and_a_line_entered_each_let_the_pick_go() {
    let mut pane = after_two();
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    pane.types("x");
    assert_eq!(wash(&pane), None, "typed");
    assert!(pane.presses(named(NamedKey::Backspace), NONE));
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    assert!(wash(&pane).is_some());
    assert!(pane.presses(named(NamedKey::Escape), NONE));
    assert_eq!(wash(&pane), None, "an Escape");
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    assert!(pane.enters());
    assert_eq!(wash(&pane), None, "a line entered");
}

#[test]
fn a_press_that_selects_nothing_picks_the_block_it_is_on_and_a_drag_picks_none() {
    let mut pane = after_two();
    // The newest block's one row of output is the last, its line the row
    // above, and its header a row and a half above that.
    let on_two = on_row(&pane, 0.0, 2.0);
    let on_one = on_row(&pane, 3.5, 2.0);
    clicks(&mut pane, on_two);
    let newest = wash(&pane).expect("the block pressed is washed");
    assert_eq!(copied(&mut pane).as_deref(), Some(TWO));
    pane.passes(std::time::Duration::from_millis(600));
    clicks(&mut pane, on_one);
    let oldest = wash(&pane).expect("and now the other");
    assert!(oldest.origin.y < newest.origin.y);
    assert_eq!(copied(&mut pane).as_deref(), Some(ONE));
    pane.passes(std::time::Duration::from_millis(600));
    pane.gives(Input::PointerMoved(on_two));
    pane.gives(button(Press::Pressed));
    pane.gives(Input::PointerMoved(on_row(&pane, 0.0, 3.0)));
    pane.gives(button(Press::Released));
    assert_eq!(wash(&pane), Some(oldest), "a drag is no pick");
    assert_eq!(copied(&mut pane).as_deref(), Some("o"), "what it selected");
}

#[test]
fn the_key_copies_the_output_of_the_block_picked_or_of_the_newest_that_ended() {
    let mut pane = after_two();
    pane.board.hold(Held::Nothing);
    pane.presses_action(Action::CopyBlockOutput);
    assert_eq!(pane.board.text().as_deref(), Some("two"));
    assert_eq!(wash(&pane), None, "and none is picked by it");
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    pane.presses_action(Action::CopyBlockOutput);
    assert_eq!(pane.board.text().as_deref(), Some("one"));
}

#[test]
fn the_output_is_copied_while_a_command_runs_too_and_with_no_block_the_pane_says_so() {
    let mut pane = after_two();
    pane.types("make");
    assert!(pane.enters());
    pane.writes(&[&*runs_line("make"), "cc\r\n"].concat());
    pane.board.hold(Held::Nothing);
    pane.presses_action(Action::CopyBlockOutput);
    assert_eq!(
        pane.board.text().as_deref(),
        Some("two"),
        "the last that ended"
    );

    let mut fresh = Pane::at_a_prompt();
    fresh.board.hold(Held::Nothing);
    assert!(fresh.presses_action(Action::CopyBlockOutput));
    assert_eq!(fresh.board.text(), None);
    assert!(says(&fresh, "no block to copy from"));
}

#[test]
fn run_again_puts_the_line_of_the_block_picked_or_of_the_newest_in_the_box_and_runs_nothing() {
    let mut pane = after_two();
    pane.types("draft");
    assert!(pane.presses_action(Action::RerunBlock));
    assert_eq!(pane.text().trim(), "echo two", "in place of what was typed");
    assert_eq!(pane.sent(), [b""; 0], "it is not run");
    assert!(pane.presses_action(Action::Undo));
    assert_eq!(pane.text().trim(), "draft", "one undo takes it back");
    // The keys step with a line in the box too.
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    assert!(pane.presses_action(Action::RerunBlock));
    assert_eq!(pane.text().trim(), "echo one");
    assert!(wash(&pane).is_some(), "the block stays picked");
}

#[test]
fn run_again_says_why_it_put_nothing_in_the_box() {
    let mut fresh = Pane::at_a_prompt();
    assert!(fresh.presses_action(Action::RerunBlock));
    assert!(says(&fresh, "no block to run again"));

    // A command whose shell said no line for it.
    let mut unsaid = Pane::at_a_prompt();
    unsaid.writes(&[&*runs(), "out\r\n", &ends()].concat());
    at_the_next_prompt(&mut unsaid, 2);
    assert!(unsaid.presses_action(Action::RerunBlock));
    assert!(says(&unsaid, "Flux kept no line for that command"));
    assert_eq!(unsaid.text().trim(), "");

    // While a command runs the key is the program's, and the menu bar's
    // line says why.
    let mut busy = after_two();
    busy.types("make");
    assert!(busy.enters());
    busy.writes(&[&*runs_line("make"), "cc\r\n"].concat());
    let _sent = busy.sent();
    assert!(!busy.presses_action(Action::RerunBlock));
    assert!(!says(&busy, "a command is running"));
    // A Mac's Cmd is Flux's own, so a declined chord sends a program
    // nothing. On Linux the chord is Ctrl+Shift, and a declined one
    // is the program's.
    if cfg!(target_os = "macos") {
        assert_eq!(busy.sent(), [b""; 0]);
    } else {
        let _program_had_the_key = busy.sent();
    }
    runs_from_the_menu_bar(&mut busy, Action::RerunBlock);
    assert!(says(&busy, "a command is running"));
    assert_eq!(busy.sent(), [b""; 0]);
}

#[test]
fn the_keys_that_step_are_a_program_s_while_it_has_the_keys() {
    let mut pane = after_two();
    pane.types("make");
    assert!(pane.enters());
    pane.writes(&[&*runs_line("make"), "cc\r\n"].concat());
    let _sent = pane.sent();
    assert!(!steps(&mut pane, NamedKey::ArrowUp));
    assert_eq!(wash(&pane), None);
    runs_from_the_menu_bar(&mut pane, Action::PrevBlock);
    assert!(
        wash(&pane).is_some(),
        "the menu bar's line steps all the same"
    );
}

#[test]
fn a_block_s_menu_offers_to_run_it_again_where_its_shell_said_its_line() {
    let mut pane = after_two();
    let on_one = on_row(&pane, 3.5, 2.0);
    pane.gives(Input::PointerMoved(on_one));
    assert!(pane.gives(RIGHT_PRESS), "the menu opens");
    let list = pane.router.draw_list(handed(pane.now));
    let row = list.texts().find(|text| text.content == "Run again");
    let at = row.map(|text| text.origin).expect("the row is offered");
    clicks(&mut pane, Point::new(at.x + 4.0, at.y + 4.0));
    assert!(!says(&pane, "Run again"), "a pick closes it");
    assert_eq!(pane.text().trim(), "echo one");

    let mut unsaid = Pane::at_a_prompt();
    unsaid.writes(&[&*runs(), "out\r\n", &ends()].concat());
    at_the_next_prompt(&mut unsaid, 2);
    let on_it = on_row(&unsaid, 0.0, 2.0);
    unsaid.gives(Input::PointerMoved(on_it));
    assert!(unsaid.gives(RIGHT_PRESS));
    assert!(says(&unsaid, "Copy output"));
    assert!(!says(&unsaid, "Run again"));
}

// What is in view but the box's own rows, and the rows with nothing on them.
fn output_in_view(pane: &Pane) -> Vec<String> {
    let typed = pane.text();
    let is_the_boxs = |line: &String| line == "\u{276f}" || *line == typed.trim();
    let lines = in_view(pane).into_iter();
    lines
        .filter(|line| !line.is_empty() && !is_the_boxs(line))
        .collect()
}

#[test]
fn the_key_clears_the_pane_down_to_its_prompt_and_keeps_what_is_typed() {
    let mut pane = after_a_long_one();
    pane.types("git st");
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    assert!(wash(&pane).is_some());
    let _asked = pane.sent();
    assert_ne!(output_in_view(&pane), [""; 0]);
    assert!(pane.presses_action(Action::ClearPane));
    assert_eq!(output_in_view(&pane), [""; 0], "no row of output is left");
    assert_eq!(wash(&pane), None, "nor a block picked");
    assert_eq!(pane.text().trim(), "git st");
    assert_eq!(pane.sent(), [b""; 0], "the shell is sent nothing");
    assert_eq!(copied(&mut pane), None, "no block is there to copy");
    pane.board.hold(Held::Nothing);
    assert!(pane.presses_action(Action::CopyBlockOutput));
    assert!(says(&pane, "no block to copy from"));
    assert!(
        pane.presses_action(Action::Undo),
        "the box's undo is as it was"
    );
    assert_ne!(pane.text().trim(), "git st");
}

#[test]
fn a_command_run_after_a_clear_has_its_block_as_ever() {
    let mut pane = after_two();
    assert!(pane.presses_action(Action::ClearPane));
    pane.writes(&[&*runs_line("echo three"), "three\r\n", &ends()].concat());
    at_the_next_prompt(&mut pane, 4);
    assert!(in_view(&pane).contains(&"three".to_owned()));
    assert!(!in_view(&pane).contains(&"two".to_owned()));
    assert!(steps(&mut pane, NamedKey::ArrowUp));
    assert_eq!(copied(&mut pane).as_deref(), Some("echo three\nthree"));
    let _again = steps(&mut pane, NamedKey::ArrowUp);
    assert_eq!(
        copied(&mut pane).as_deref(),
        Some("echo three\nthree"),
        "none is above it"
    );
}

#[test]
fn while_a_command_runs_the_clear_s_key_is_the_program_s_and_the_menu_bar_says_why() {
    let mut pane = after_two();
    pane.types("make");
    assert!(pane.enters());
    pane.writes(&[&*runs_line("make"), "cc\r\n"].concat());
    let _sent = pane.sent();
    assert!(!pane.presses_action(Action::ClearPane));
    assert!(in_view(&pane).contains(&"two".to_owned()), "nothing went");
    if cfg!(target_os = "macos") {
        assert_eq!(pane.sent(), [b""; 0]);
    } else {
        let _program_had_the_key = pane.sent();
    }
    runs_from_the_menu_bar(&mut pane, Action::ClearPane);
    assert!(says(&pane, "a command is running"));
    assert!(in_view(&pane).contains(&"two".to_owned()));
    assert_eq!(pane.sent(), [b""; 0]);
}

#[test]
fn a_program_with_the_whole_pane_is_not_cleared() {
    let mut pane = after_two();
    pane.types("vim");
    assert!(pane.enters());
    pane.writes(&[&*runs_line("vim"), "\x1b[?1049hfile"].concat());
    runs_from_the_menu_bar(&mut pane, Action::ClearPane);
    assert!(says(&pane, "a program has the whole pane"));
    assert!(in_view(&pane).contains(&"file".to_owned()));
}
