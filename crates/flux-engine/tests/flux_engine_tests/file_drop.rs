// A file dragged onto the window: its path is typed where a paste would go.

use std::path::PathBuf;
use std::rc::Rc;

use flux_engine::Router;
use flux_input::{Dropped, Input};
use flux_keys::Action;
use flux_math::Point;
use flux_mux::{PaneId, Tab};
use flux_testlog::{at, logged};
use flux_testscene::default_theme;
use flux_window::App as _;
use log::Level;

use crate::box_pane::Pane;
use crate::drive::{
    Drive as _, IN_THE_RIGHT_PANE, ON_THE_FIRST_ROW, ON_THE_SEARCH, click, every_pane, handed,
    on_a_desk_with, said,
};
use crate::engine::running;
use crate::fakes::{Board, Desk};

const NAME_NOT_TYPED: &str = "that file's name cannot be typed";
const NOT_SENT: &str = "the program is not reading: the paste was not sent";
const FILES_NOT_TAKEN: &str = "files cannot be pasted here";
// In no line of the log, at any level.
const MARKER: &str = "dropped-4b1e-marker";

// As where the window says no place: winit's own, and every system but a
// Mac.
fn dropped(path: &str) -> Input {
    Input::Dropped(Dropped {
        file: PathBuf::from(path),
        at: None,
    })
}

fn dropped_at(path: &str, at: Point) -> Input {
    Input::Dropped(Dropped {
        file: PathBuf::from(path),
        at: Some(at),
    })
}

// A split right of the default window: the left pane ends at 608 and the
// right begins at 622.
const IN_THE_LEFT_PANE: Point = Point::new(400.0, 300.0);

// Two panes side by side, the right one in focus.
fn split() -> (Router, Rc<Desk>, [PaneId; 2]) {
    let (mut router, desk, _board) = flux();
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    assert_eq!(in_focus(&router), panes[1]);
    (router, desk, [panes[0], panes[1]])
}

// A router whose one pane holds a terminal on the desk. Its clipboard
// holds nothing: a drop reads none.
fn flux() -> (Router, Rc<Desk>, Rc<Board>) {
    let board = Board::empty();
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

// The old Flux's rule, and a paste's: the path as a word a shell reads
// back, a backslash before whatever is not plain, and a space after it.
#[test]
fn a_file_dropped_is_typed_to_the_program_as_a_shell_reads_its_path() {
    let (mut router, desk, board) = flux();
    let pane = in_focus(&router);
    assert!(router.given(dropped("/tmp/a b's (1).txt")));
    assert_eq!(
        as_text(desk.sent()),
        [(pane, "/tmp/a\\ b\\'s\\ \\(1\\).txt ".to_owned())]
    );
    assert_eq!(board.reads(), 0, "the clipboard is not asked");
}

// Several dragged at once come one after another, each a word.
#[test]
fn files_dropped_together_are_typed_one_after_another() {
    let (mut router, desk, _board) = flux();
    let pane = in_focus(&router);
    for path in ["/tmp/one", "/tmp/two"] {
        assert!(router.given(dropped(path)));
    }
    assert_eq!(
        as_text(desk.sent()),
        [
            (pane, "/tmp/one ".to_owned()),
            (pane, "/tmp/two ".to_owned())
        ]
    );
}

#[test]
fn a_file_whose_name_cannot_be_typed_is_not_sent_and_that_is_said() {
    let (mut router, desk, _board) = flux();
    let (_drawn, lines) = logged(|| router.given(dropped("/tmp/a\nb")));
    assert_eq!(desk.sent(), []);
    assert!(said(&router).contains(&NAME_NOT_TYPED.to_owned()));
    assert_eq!(
        at(&lines, Level::Info),
        ["a file is not pasted: its name is not text, or holds a control character"]
    );
}

#[test]
fn a_file_the_shell_did_not_take_is_said_on_screen() {
    let (mut router, desk, _board) = flux();
    desk.refuse(true);
    let _drawn = router.given(dropped("/tmp/one"));
    assert_eq!(desk.sent(), []);
    assert!(said(&router).contains(&NOT_SENT.to_owned()));
}

// Who has the keys says whether it takes files, as of a paste: the
// search field takes none.
#[test]
fn a_file_dropped_while_the_search_field_has_the_keys_is_refused_in_words() {
    let (mut router, desk, _board) = flux();
    assert!(click(&mut router, ON_THE_SEARCH));
    let _drawn = router.given(dropped("/tmp/one"));
    assert_eq!(router.sidebar().search().text(), "");
    assert_eq!(desk.sent(), []);
    assert!(said(&router).contains(&FILES_NOT_TAKEN.to_owned()));
}

// Matt, 2027-01-01: the pane a file is let go over is the one meant,
// whichever had the keys.
#[test]
fn a_file_let_go_over_a_pane_is_that_panes_which_has_the_keys_after() {
    let (mut router, desk, [left, right]) = split();
    assert!(router.given(dropped_at("/tmp/one", IN_THE_LEFT_PANE)));
    assert_eq!(as_text(desk.sent()), [(left, "/tmp/one ".to_owned())]);
    assert_eq!(in_focus(&router), left);

    let _drawn = router.given(dropped_at("/tmp/two", IN_THE_RIGHT_PANE));
    assert_eq!(as_text(desk.sent()), [(right, "/tmp/two ".to_owned())]);
    assert_eq!(in_focus(&router), right);
}

// Each file of one drag comes by itself, at the one place.
#[test]
fn the_files_of_one_drag_all_go_to_the_pane_they_were_let_go_over() {
    let (mut router, desk, [left, _right]) = split();
    for path in ["/tmp/one", "/tmp/two"] {
        let _drawn = router.given(dropped_at(path, IN_THE_LEFT_PANE));
    }
    assert_eq!(
        as_text(desk.sent()),
        [
            (left, "/tmp/one ".to_owned()),
            (left, "/tmp/two ".to_owned())
        ]
    );
}

#[test]
fn a_file_let_go_where_no_pane_is_goes_to_the_pane_in_focus() {
    let (mut router, desk, [_left, right]) = split();
    for nowhere in [
        ON_THE_FIRST_ROW,
        Point::new(612.0, 300.0),
        Point::new(-40.0, 9000.0),
    ] {
        let _drawn = router.given(dropped_at("/tmp/one", nowhere));
        assert_eq!(as_text(desk.sent()), [(right, "/tmp/one ".to_owned())]);
        assert_eq!(in_focus(&router), right);
    }
}

// As a press on a pane takes the keys from the search field.
#[test]
fn a_file_let_go_over_a_pane_while_the_search_field_has_the_keys_is_the_panes() {
    let (mut router, desk, [left, _right]) = split();
    assert!(click(&mut router, ON_THE_SEARCH));
    let _drawn = router.given(dropped_at("/tmp/one", IN_THE_LEFT_PANE));
    assert_eq!(as_text(desk.sent()), [(left, "/tmp/one ".to_owned())]);
    assert_eq!(router.sidebar().search().text(), "");
    assert!(!said(&router).contains(&FILES_NOT_TAKEN.to_owned()));
}

// The palette has the keys until it is closed, and a drop closes nothing.
#[test]
fn a_file_let_go_over_a_pane_under_the_palette_moves_no_focus() {
    let (mut router, desk, [_left, right]) = split();
    router.act(Action::CommandPalette);
    let _drawn = router.given(dropped_at("/tmp/one", IN_THE_LEFT_PANE));
    assert_eq!(desk.sent(), []);
    assert_eq!(in_focus(&router), right);
    assert!(said(&router).contains(&FILES_NOT_TAKEN.to_owned()));
}

// What lies over the window has the keys, and the pane under it is sent
// nothing.
#[test]
fn a_file_dropped_while_the_palette_is_open_is_refused_in_words() {
    let (mut router, desk, _board) = flux();
    router.act(Action::CommandPalette);
    let _drawn = router.given(dropped("/tmp/one"));
    assert_eq!(desk.sent(), []);
    assert!(said(&router).contains(&FILES_NOT_TAKEN.to_owned()));
    assert!(!said(&router).iter().any(|text| text.contains("/tmp/one")));
}

#[test]
fn a_file_dropped_on_the_settings_page_is_refused_in_words() {
    let (mut router, desk, _board) = flux();
    router.act(Action::OpenSettings);
    let _drawn = router.given(dropped("/tmp/one"));
    assert_eq!(desk.sent(), []);
    assert!(said(&router).contains(&FILES_NOT_TAKEN.to_owned()));
    assert!(!said(&router).iter().any(|text| text.contains("/tmp/one")));
}

#[test]
fn a_file_dropped_at_a_prompt_goes_in_the_box_at_its_caret() {
    let mut pane = Pane::at_a_prompt();
    pane.types("cat ");
    let _drawn = pane.router.input(dropped("/tmp/a b"), handed(pane.now));
    // A space follows the path: what is typed next is another word.
    pane.types("x");
    assert_eq!(pane.text(), "cat /tmp/a\\ b x");
    assert_eq!(pane.sent(), [b""; 0], "nothing is run");
}

// What is dragged comes from another program's window, which is the one
// in front: Flux's comes forward, as for a click, so what is typed next
// goes after the path.
#[test]
fn the_window_comes_forward_for_a_file_dropped_on_it_and_for_nothing_else() {
    let mut running = running();
    running.engine.input(Input::FocusGained);
    assert_eq!(running.window.came_forward.get(), 0);
    running.engine.input(dropped("/tmp/one"));
    assert_eq!(running.window.came_forward.get(), 1);
}

// Where a person keeps a file is theirs: no line of the log holds a path
// that was dropped, at any level, whatever became of it.
#[test]
fn no_line_of_the_log_holds_the_path_of_a_file_dropped() {
    let path = format!("/tmp/{MARKER} dir/{MARKER}.txt");
    let unnamed = format!("/tmp/{MARKER}\nbroken");
    let ((), lines) = logged(|| {
        let mut running = running();
        running.engine.input(dropped(&path));
        running.engine.input(dropped(&unnamed));
        running.engine.input(dropped_at(&path, IN_THE_LEFT_PANE));

        let (mut router, desk, _board) = flux();
        let _sent = router.given(dropped(&path));
        assert_eq!(desk.sent().len(), 1);
        let _left_out = router.given(dropped(&unnamed));
        desk.refuse(true);
        let _refused = router.given(dropped(&path));
        desk.refuse(false);
        assert!(click(&mut router, ON_THE_SEARCH));
        let _not_taken = router.given(dropped(&path));
        assert_eq!(desk.sent(), []);
        let _to_the_pane = router.given(dropped_at(&path, IN_THE_LEFT_PANE));
        assert_eq!(desk.sent().len(), 1);
    });
    assert!(!lines.is_empty(), "the log was caught");
    for (level, line) in &lines {
        assert!(!line.contains(MARKER), "at {level}: {line}");
    }
}
