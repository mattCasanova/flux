use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_clipboard::Held;
use flux_config::Config;
use flux_engine::Router;
use flux_input::{Input, NamedKey, Wheel};
use flux_keys::Action;
use flux_mux::{PaneId, Tab};
use flux_testlog::{at, logged};
use flux_testscene::{HalfItsSize, default_theme, named, typed};
use log::Level;

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, ON_THE_SEARCH, WINDOW, chord_of, click, handed, key_of,
    noting_with, on_a_desk_with, press, said, told,
};
use crate::fakes::{Board, Desk, ShellsRecord};

const START: &str = "\x1b[200~";
const END: &str = "\x1b[201~";
const ASK_FOR_MARKS: &[u8] = b"\x1b[?2004h";
const NO_MORE_MARKS: &[u8] = b"\x1b[?2004l";
const CTRL_C: char = '\u{3}';
// The one character that means `ESC [`.
const CSI: char = '\u{9b}';

const PICTURE_ONLY: &str =
    "the clipboard holds a picture: Ctrl+V pastes it into a program that takes pictures";
const NAME_NOT_TYPED: &str = "that file's name cannot be typed";
const NOT_SENT: &str = "the program is not reading: the paste was not sent";
const FILES_NOT_TAKEN: &str = "files cannot be pasted here";
// In no line of the log, at any level, however it came to be
// pasted.
const MARKER: &str = "copied-9f3c-marker";

fn text(copied: &str) -> Held {
    Held::Text(copied.to_owned())
}

fn files(paths: &[&str]) -> Held {
    Held::Files(paths.iter().map(PathBuf::from).collect())
}

// A router whose one pane holds a terminal on the desk, and whose
// clipboard holds `held`.
fn holding(held: Held) -> (Router, Rc<Desk>, Rc<Board>) {
    let board = Board::holding(held);
    let (router, desk) = on_a_desk_with(default_theme(), &board);
    (router, desk, board)
}

fn in_focus(router: &Router) -> PaneId {
    router
        .tabs()
        .current_tab()
        .map_or_else(|| panic!("no tab is in front"), Tab::focus)
}

fn as_text(sent: Vec<(PaneId, Vec<u8>)>) -> Vec<(PaneId, String)> {
    sent.into_iter()
        .map(|(pane, bytes)| {
            let text = String::from_utf8(bytes).unwrap_or_else(|error| panic!("{error}"));
            (pane, text)
        })
        .collect()
}

fn one(pane: PaneId, sent: &str) -> Vec<(PaneId, String)> {
    vec![(pane, sent.to_owned())]
}

fn searched(router: &Router) -> &str {
    router.sidebar().search().text()
}

// What is pasted to a program that asked for no marks goes in one
// send, each line's end as the key that ends a line.
#[test]
fn the_clipboards_text_is_sent_with_a_return_for_each_line_end_to_the_pane_in_focus_alone() {
    let (mut router, desk, _board) = holding(text("ls -la\nsecond\r\nthird\ttabbed é"));
    let copied = "ls -la\rsecond\rthird\ttabbed é";
    let left = in_focus(&router);
    router.act(Action::SplitRight);
    let right = in_focus(&router);
    assert_ne!(left, right);

    router.act(Action::Paste);
    assert_eq!(as_text(desk.sent()), one(right, copied));

    router.act(Action::FocusPaneLeft);
    router.act(Action::Paste);
    assert_eq!(as_text(desk.sent()), one(left, copied));
}

#[test]
fn a_tab_behind_is_pasted_nothing() {
    let (mut router, desk, _board) = holding(text("here"));
    router.act(Action::NewTab);
    let in_front = in_focus(&router);
    router.act(Action::Paste);
    assert_eq!(as_text(desk.sent()), one(in_front, "here"));
}

#[test]
fn a_program_that_asked_for_marks_round_a_paste_is_sent_it_between_them() {
    let (mut router, desk, _board) = holding(text("one\ntwo"));
    let pane = in_focus(&router);
    desk.feed(pane, ASK_FOR_MARKS);
    let _nothing_drawn = told(&mut router, pane);
    router.act(Action::Paste);
    assert_eq!(
        as_text(desk.sent()),
        one(pane, &format!("{START}one\ntwo{END}"))
    );

    desk.feed(pane, NO_MORE_MARKS);
    let _nothing_new = told(&mut router, pane);
    router.act(Action::Paste);
    assert_eq!(as_text(desk.sent()), one(pane, "one\rtwo"), "taken back");
}

// The marks go by what the program has asked at the moment of the
// paste, and not by the last news heard of it: a paste that lands
// just after vim asked for marks, with that news still on its way,
// is marked, and one just after vim left is not.
#[test]
fn a_paste_goes_by_what_the_program_asks_now_with_news_of_it_still_on_its_way() {
    let (mut router, desk, _board) = holding(text("one\ntwo"));
    let pane = in_focus(&router);
    desk.feed(pane, ASK_FOR_MARKS);
    router.act(Action::Paste);
    assert_eq!(
        as_text(desk.sent()),
        one(pane, &format!("{START}one\ntwo{END}"))
    );

    desk.feed(pane, NO_MORE_MARKS);
    router.act(Action::Paste);
    assert_eq!(as_text(desk.sent()), one(pane, "one\rtwo"));
}

// The take that asks is a take as any other: what it found written
// is kept and drawn, though the news of it comes after.
#[test]
fn what_a_paste_found_written_when_it_asked_is_drawn() {
    let (mut router, desk, _board) = holding(text("x"));
    let pane = in_focus(&router);
    desk.feed(pane, b"written unseen");
    let before = router.drawn();
    router.act(Action::Paste);
    assert_ne!(router.drawn(), before);
    assert!(!told(&mut router, pane), "the news has nothing more");
}

// Of two panes, the marks go by what each one's own program asked.
#[test]
fn the_marks_go_by_what_the_program_of_the_pane_pasted_to_asked() {
    let (mut router, desk, _board) = holding(text("x"));
    let left = in_focus(&router);
    router.act(Action::SplitRight);
    let right = in_focus(&router);
    desk.feed(left, ASK_FOR_MARKS);
    let _nothing_drawn = told(&mut router, left);

    router.act(Action::Paste);
    assert_eq!(as_text(desk.sent()), one(right, "x"));
    router.act(Action::FocusPaneLeft);
    router.act(Action::Paste);
    assert_eq!(as_text(desk.sent()), one(left, &format!("{START}x{END}")));
}

// Text that holds the end mark would end the paste early, and the
// rest would be read as typed: every escape is taken out of it, and
// with them the mark, and every Ctrl+C.
#[test]
fn no_escape_and_no_ctrl_c_is_left_in_pasted_text_where_the_paste_is_marked() {
    let copied = format!("safe{END}; rm{CTRL_C} -rf{CSI} ~\n");
    let (mut router, desk, _board) = holding(text(&copied));
    let pane = in_focus(&router);
    desk.feed(pane, ASK_FOR_MARKS);
    let _nothing_drawn = told(&mut router, pane);
    router.act(Action::Paste);
    assert_eq!(
        as_text(desk.sent()),
        one(pane, &format!("{START}safe[201~; rm -rf ~\n{END}"))
    );
}

#[test]
fn marked_text_with_nothing_left_in_it_is_no_send_and_nothing_said() {
    let (mut router, desk, _board) = holding(text("\x1b\u{3}"));
    let pane = in_focus(&router);
    desk.feed(pane, ASK_FOR_MARKS);
    let before = said(&router);
    router.act(Action::Paste);
    assert_eq!(desk.sent(), []);
    assert_eq!(said(&router), before);
}

// The old Flux's rule: each path as a word a shell reads back, a
// backslash before whatever is not plain, and a space after each.
#[test]
fn files_are_pasted_as_their_paths_each_typed_as_a_shell_reads_it() {
    let (mut router, desk, _board) = holding(files(&["/tmp/plain.txt", "/tmp/a b's (1).txt"]));
    let pane = in_focus(&router);
    router.act(Action::Paste);
    assert_eq!(
        as_text(desk.sent()),
        one(pane, "/tmp/plain.txt /tmp/a\\ b\\'s\\ \\(1\\).txt ")
    );
    assert!(!said(&router).contains(&NAME_NOT_TYPED.to_owned()));
}

#[test]
fn files_go_in_the_marks_too_where_the_program_asked_for_them() {
    let (mut router, desk, _board) = holding(files(&["/tmp/one"]));
    let pane = in_focus(&router);
    desk.feed(pane, ASK_FOR_MARKS);
    let _nothing_drawn = told(&mut router, pane);
    router.act(Action::Paste);
    assert_eq!(
        as_text(desk.sent()),
        one(pane, &format!("{START}/tmp/one {END}"))
    );
}

#[test]
fn a_file_whose_name_cannot_be_typed_is_left_out_and_said_and_the_rest_are_pasted() {
    let (mut router, desk, board) = holding(files(&["/tmp/first", "/tmp/a\nb", "/tmp/last"]));
    let pane = in_focus(&router);
    let ((), lines) = logged(|| router.act(Action::Paste));
    assert_eq!(as_text(desk.sent()), one(pane, "/tmp/first /tmp/last "));
    assert!(said(&router).contains(&NAME_NOT_TYPED.to_owned()));
    assert_eq!(
        at(&lines, Level::Info),
        ["a file is not pasted: its name is not text, or holds a control character"]
    );

    // A path of no characters names no file, and is left out too.
    for unnamed in ["/tmp/only\u{7}this", ""] {
        board.hold(files(&[unnamed]));
        router.act(Action::Paste);
        assert_eq!(desk.sent(), [], "nothing of it is sent");
        assert!(said(&router).contains(&NAME_NOT_TYPED.to_owned()));
    }
}

// One thing is said of a paste, the worst of it: the paths that
// could be typed were not taken, so nothing was pasted at all.
#[test]
fn files_the_shell_did_not_take_are_said_as_not_sent_though_a_name_was_left_out_too() {
    let (mut router, desk, _board) = holding(files(&["/tmp/first", "/tmp/a\nb"]));
    desk.refuse(true);
    router.act(Action::Paste);
    assert_eq!(desk.sent(), []);
    assert!(said(&router).contains(&NOT_SENT.to_owned()));
    assert!(!said(&router).contains(&NAME_NOT_TYPED.to_owned()));
}

#[test]
fn a_picture_and_no_text_is_said_in_the_old_fluxs_words_and_nothing_is_sent() {
    let (mut router, desk, _board) = holding(Held::Picture);
    let before = said(&router);
    let ((), lines) = logged(|| router.act(Action::Paste));
    assert_eq!(desk.sent(), []);
    assert!(!before.contains(&PICTURE_ONLY.to_owned()));
    assert!(said(&router).contains(&PICTURE_ONLY.to_owned()));
    // Information, and no warning: nothing went wrong.
    let warning = router.theme().ui.notice_bg;
    assert_eq!(
        router
            .drawn()
            .rects()
            .filter(|&(_, color)| color == warning)
            .count(),
        0
    );
    assert_eq!(
        at(&lines, Level::Info),
        ["the clipboard holds a picture and no text: nothing is pasted"]
    );
    assert!(at(&lines, Level::Warn).is_empty(), "{lines:?}");
}

#[test]
fn nothing_on_the_clipboard_is_nothing_sent_and_nothing_said() {
    for held in [Held::Nothing, text(""), files(&[])] {
        let (mut router, desk, board) = holding(held);
        let before = router.drawn();
        let ((), lines) = logged(|| router.act(Action::Paste));
        assert_eq!(board.reads(), 1);
        assert_eq!(desk.sent(), []);
        assert_eq!(router.drawn(), before);
        assert!(at(&lines, Level::Warn).is_empty(), "{lines:?}");
        assert!(at(&lines, Level::Info).is_empty(), "{lines:?}");
    }
}

#[test]
fn a_clipboard_that_cannot_be_read_is_said_in_the_errors_own_words() {
    let (mut router, desk, board) = holding(text("never read"));
    board.fail("no pasteboard here");
    let words = "the clipboard could not be opened: no pasteboard here";
    let ((), lines) = logged(|| router.act(Action::Paste));
    assert_eq!(desk.sent(), []);
    assert!(said(&router).contains(&words.to_owned()));
    let warning = router.theme().ui.notice_bg;
    assert_eq!(
        router
            .drawn()
            .rects()
            .filter(|&(_, color)| color == warning)
            .count(),
        1
    );
    assert_eq!(
        at(&lines, Level::Warn),
        [format!("nothing is pasted: {words}")]
    );
}

// One line: the field leaves out line breaks and control
// characters, as it does of what is typed.
#[test]
fn a_paste_goes_into_the_search_field_at_its_caret_while_it_has_the_keys() {
    let (mut router, desk, board) = holding(text("two\nlines\t"));
    assert!(click(&mut router, ON_THE_SEARCH));
    assert!(router.given(Input::Key(typed("a"))));
    assert!(router.given(Input::Key(typed("z"))));
    assert!(router.given(Input::Key(named(NamedKey::ArrowLeft))));
    router.act(Action::Paste);
    assert_eq!(searched(&router), "atwolinesz");
    assert_eq!(desk.sent(), [], "none of it is a shell's");

    // A press on a pane takes the keys from the field: the next
    // paste is the pane's.
    let pane = in_focus(&router);
    board.hold(text("for the shell"));
    let _the_caret_goes = click(&mut router, IN_THE_MAIN_AREA);
    router.act(Action::Paste);
    assert_eq!(as_text(desk.sent()), one(pane, "for the shell"));
    assert_eq!(searched(&router), "atwolinesz");
}

// Who has the keys says whether it takes files: the search field
// takes none. The words name no taker, as the one who says them
// asked nobody who took it.
#[test]
fn files_are_not_pasted_into_the_search_field_which_is_said() {
    let (mut router, desk, _board) = holding(files(&["/tmp/one"]));
    assert!(click(&mut router, ON_THE_SEARCH));
    let ((), lines) = logged(|| router.act(Action::Paste));
    assert_eq!(searched(&router), "");
    assert_eq!(desk.sent(), []);
    assert!(said(&router).contains(&FILES_NOT_TAKEN.to_owned()));
    assert_eq!(
        at(&lines, Level::Info),
        ["files are not pasted: what has the keys takes none"]
    );
}

// A paste is one send, whole or not at all: one its program's shell
// did not take is said on screen, as the person saw nothing arrive.
// A key refused is the log's alone, and the shell's own to say.
#[test]
fn a_paste_the_shell_did_not_take_is_said_on_screen_and_a_key_it_did_not_take_is_not() {
    let (mut router, desk, _board) = holding(text("too much"));
    desk.refuse(true);
    assert!(!router.given(Input::Key(typed("k"))));
    assert!(!said(&router).contains(&NOT_SENT.to_owned()), "a key");

    let ((), lines) = logged(|| router.act(Action::Paste));
    assert_eq!(desk.sent(), []);
    assert!(said(&router).contains(&NOT_SENT.to_owned()));
    assert_eq!(
        at(&lines, Level::Warn),
        [format!("nothing is pasted: {NOT_SENT}")]
    );

    desk.refuse(false);
    let pane = in_focus(&router);
    router.act(Action::Paste);
    assert_eq!(as_text(desk.sent()), one(pane, "too much"));
}

// A router whose shells note what they are asked, with `held` on
// its clipboard.
fn noting_and_holding(held: Held) -> (Router, Rc<ShellsRecord>, Rc<Board>) {
    let board = Board::holding(held);
    let (router, record) = noting_with(WINDOW, Config::default().sidebar, &HalfItsSize, &board);
    (router, record, board)
}

#[test]
fn a_paste_puts_a_view_the_wheel_turned_at_rest_as_any_typing_does() {
    let (mut router, shells, _board) = noting_and_holding(text("pasted"));
    let pane = in_focus(&router);
    router.act(Action::Paste);
    assert_eq!(shells.rested(), [], "no wheel turned it");
    assert_eq!(shells.sent(), [(pane, b"pasted".to_vec())]);

    let _over_the_pane = router.given(Input::PointerMoved(IN_THE_MAIN_AREA));
    let _scrolled = router.given(Input::Wheel(Wheel::Lines { x: 0.0, y: 3.0 }));
    router.act(Action::Paste);
    assert_eq!(shells.rested(), [pane]);
    assert_eq!(shells.sent(), [(pane, b"pasted".to_vec())]);
}

// A picture, nothing at all and an unreadable clipboard send
// nothing, and so leave the view where the wheel put it.
#[test]
fn a_paste_that_sends_nothing_leaves_a_scrolled_view_where_it_is() {
    let (mut router, shells, board) = noting_and_holding(Held::Picture);
    let _over_the_pane = router.given(Input::PointerMoved(IN_THE_MAIN_AREA));
    let _scrolled = router.given(Input::Wheel(Wheel::Lines { x: 0.0, y: 3.0 }));
    router.act(Action::Paste);
    board.hold(Held::Nothing);
    router.act(Action::Paste);
    board.fail("gone");
    router.act(Action::Paste);
    assert_eq!(shells.rested(), []);
    assert_eq!(shells.sent(), []);
}

#[test]
fn the_chord_and_the_menus_line_each_paste_once() {
    let (mut router, shells, board) = noting_and_holding(text("once"));
    let pane = in_focus(&router);
    let _drawn = press(&mut router, chord_of(Action::Paste));
    assert_eq!(board.reads(), 1);
    assert_eq!(shells.sent(), [(pane, b"once".to_vec())]);

    let later = Instant::now() + Duration::from_secs(5);
    let _picked = router.pick(Action::Paste, handed(later));
    assert_eq!(board.reads(), 2);
    assert_eq!(shells.sent(), [(pane, b"once".to_vec())]);
}

// The system may send one press of the chord as the key, as the
// menu's pick, or as both: the clipboard is read once, and one
// paste is sent.
#[test]
fn one_press_sent_as_the_key_and_as_the_menus_pick_pastes_once() {
    let pressed = Instant::now();
    let soon = pressed + Duration::from_millis(5);
    let chord = chord_of(Action::Paste);
    for key_first in [true, false] {
        let (mut router, shells, board) = noting_and_holding(text("once"));
        let pane = in_focus(&router);
        assert!(!router.given(Input::Modifiers(chord.modifiers)));
        if key_first {
            let _drawn = router.input(key_of(chord), handed(pressed));
            let _the_same_press = router.pick(Action::Paste, handed(soon));
        } else {
            let _drawn = router.pick(Action::Paste, handed(pressed));
            let _the_same_press = router.input(key_of(chord), handed(soon));
        }
        assert_eq!(board.reads(), 1, "the key first: {key_first}");
        assert_eq!(shells.sent(), [(pane, b"once".to_vec())]);
    }
}

// The chord's own letter is no typing: a paste's key sends the
// shell only what was pasted.
#[test]
fn the_key_that_pastes_types_nothing_of_its_own() {
    let (mut router, shells, _board) = noting_and_holding(Held::Nothing);
    let _drawn = press(&mut router, chord_of(Action::Paste));
    assert_eq!(shells.sent(), []);
}

// What is pasted is what a person copied: a password as often as
// not. No line of the log holds it at any level, however it was
// pasted and whatever became of it, and none says how long it was.
#[test]
fn no_line_of_the_log_holds_what_was_pasted_or_how_much_of_it_there_was() {
    let copied = MARKER.repeat(137);
    let length = copied.len().to_string();
    let path = format!("/tmp/{MARKER} dir/{MARKER}.txt");
    let unnamed = format!("/tmp/{MARKER}\nbroken");
    let ((), lines) = logged(|| {
        let (mut router, desk, board) = holding(text(&copied));
        let pane = in_focus(&router);
        router.act(Action::Paste);
        desk.feed(pane, ASK_FOR_MARKS);
        let _nothing_drawn = told(&mut router, pane);
        router.act(Action::Paste);
        let _by_the_key = press(&mut router, chord_of(Action::Paste));
        board.hold(files(&[&path, &unnamed]));
        router.act(Action::Paste);
        assert_eq!(desk.sent().len(), 4, "each was sent");

        desk.refuse(true);
        board.hold(text(&copied));
        router.act(Action::Paste);
        board.hold(files(&[&path]));
        router.act(Action::Paste);
        desk.refuse(false);

        assert!(click(&mut router, ON_THE_SEARCH));
        board.hold(text(&copied));
        router.act(Action::Paste);
        assert_eq!(searched(&router), copied);
        board.hold(files(&[&path]));
        router.act(Action::Paste);
        assert_eq!(desk.sent(), []);
    });
    assert!(!lines.is_empty(), "the log was caught");
    for (level, line) in &lines {
        assert!(!line.contains(MARKER), "at {level}: {line}");
        assert!(!line.contains(&length), "at {level}: {line}");
    }
}
