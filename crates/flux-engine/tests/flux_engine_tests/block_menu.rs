// A block's menu: let down from the button its header shows while the
// pointer is over the block, or by a right press on the block.

use std::rc::Rc;

use flux_drawlist::Icon;
use flux_engine::Router;
use flux_input::{Input, NamedKey};
use flux_keys::Action;
use flux_math::{Point, Rect};
use flux_mux::PaneId;
use flux_testlog::logged;
use flux_testscene::named;
use log::Level;

use crate::branches::{Panes, in_folder, prompt};
use crate::drive::{
    Drive as _, LEFT_PRESS, LEFT_RELEASE, LINES_KEPT, RIGHT_PRESS, click, every_pane, said,
};
use crate::fakes::Board;
use crate::headers::mark_saying;

const COMMAND: &str = "Copy command";
const OUTPUT: &str = "Copy output";
const BOTH: &str = "Copy command and output";
const FOLDER: &str = "Copy working directory";
const BRANCH: &str = "Copy branch";
const ALL: [&str; 5] = [COMMAND, OUTPUT, BOTH, FOLDER, BRANCH];
const GONE: &str = "that block is gone";
const EMPTY: &str = "nothing to copy";
const LOST_ITS_START: &str = "the start of this block is no longer kept";
const ORBIT: &str = "/work/orbit";
const ON_THE_SIDEBAR: Point = Point::new(100.0, 400.0);
// Where a pane that is full has rows.
const ON_THE_ROWS: Point = Point::new(600.0, 300.0);
// Under everything these panes have written.
const ON_THE_BLANK: Point = Point::new(600.0, 400.0);

// A command its shell says the line of, which runs still.
fn starts(line: &str) -> String {
    [line, "\r\n", &mark_saying("C", &format!("line={line};"))].concat()
}

// It ends, and the next prompt is drawn in the folder said.
fn ends_in(folder: &str) -> String {
    [mark_saying("D;0", ""), in_folder(folder), prompt()].concat()
}

// A prompt in a folder, `ls` run at it, which wrote two lines, and the
// prompt after it in another.
fn ls() -> String {
    let before = [in_folder(ORBIT), prompt()].concat();
    [&*before, &starts("ls"), "a\r\nb\r\n", &ends_in("/tmp")].concat()
}

struct Scene {
    panes: Panes,
    board: Rc<Board>,
    pane: PaneId,
}

impl Scene {
    fn after(written: &str) -> Self {
        let board = Board::empty();
        let mut panes = Panes::with_a_board(&board);
        let pane = every_pane(&panes.router)[0];
        panes.writes(pane, written);
        Self { panes, board, pane }
    }

    fn router(&mut self) -> &mut Router {
        &mut self.panes.router
    }

    // On the header that says this folder.
    fn on_the_header(&self, folder: &str) -> Point {
        let list = self.panes.router.drawn();
        let header = list.texts().find(|text| text.content == folder);
        let at = header.map(|text| text.origin);
        let at = at.unwrap_or_else(|| panic!("no header says {folder}"));
        // Past the sidebar's edge, which is held to be moved.
        Point::new(at.x + 40.0, at.y + 2.0)
    }

    // Two rows under that header: the header is a row and a half.
    fn on_the_rows(&self, folder: &str) -> Point {
        let Point { x, y } = self.on_the_header(folder);
        Point::new(x, y + 40.0)
    }

    fn moves(&mut self, to: Point) -> bool {
        self.router().given(Input::PointerMoved(to))
    }

    // The buttons drawn on the panes' headers.
    fn buttons(&self) -> Vec<Rect> {
        let room = self.panes.router.sidebar().room();
        let list = self.panes.router.drawn();
        let dots = list
            .icons()
            .filter(|(icon, rect, _)| *icon == Icon::EllipsisVertical && rect.origin.x >= room);
        dots.map(|(_, rect, _)| rect).collect()
    }

    // The one drawn with the pointer on the header that says this folder.
    fn on_the_button(&mut self, folder: &str) -> Point {
        let header = self.on_the_header(folder);
        let _drawn = self.moves(header);
        let buttons = self.buttons();
        let [button] = buttons[..] else {
            panic!("one button is drawn: {buttons:?}");
        };
        Point::new(button.origin.x + 2.0, button.origin.y + 2.0)
    }

    fn opened_by_the_button(&mut self, folder: &str) {
        let button = self.on_the_button(folder);
        assert!(click(self.router(), button), "the menu opens");
        assert_ne!(self.offered(), [""; 0]);
    }

    fn opened_by_a_right_press(&mut self, at: Point) {
        let _moved = self.moves(at);
        assert!(self.router().given(RIGHT_PRESS), "the menu opens");
        assert_ne!(self.offered(), [""; 0]);
    }

    // What the menu that is open offers, top to bottom. None while none is.
    fn offered(&self) -> Vec<String> {
        let said = said(&self.panes.router).into_iter();
        said.filter(|line| ALL.contains(&line.as_str())).collect()
    }

    // A press on the row that says so.
    fn pick(&mut self, name: &str) {
        let list = self.panes.router.drawn();
        let row = list.texts().find(|text| text.content == name);
        let at = row.map(|text| text.origin);
        let at = at.unwrap_or_else(|| panic!("no row says {name}"));
        assert!(click(self.router(), Point::new(at.x + 4.0, at.y + 4.0)));
        assert_eq!(self.offered(), [""; 0], "a pick closes it");
    }

    fn copied(&self) -> Option<String> {
        self.board.text()
    }

    fn says(&self, words: &str) -> bool {
        said(&self.panes.router).contains(&words.to_owned())
    }
}

#[test]
fn a_header_shows_its_button_while_the_pointer_is_over_its_block_and_no_other_does() {
    let mut scene = Scene::after(&[ls(), starts("make"), "cc\r\n".to_owned()].concat());
    assert_eq!(scene.buttons(), [], "the pointer is nowhere");
    let on_ls = scene.on_the_header(ORBIT);
    assert!(scene.moves(on_ls), "it is drawn");
    let its_button = scene.buttons();
    assert_eq!(its_button.len(), 1);
    assert!(
        !scene.moves(Point::new(on_ls.x + 30.0, on_ls.y)),
        "as it was"
    );
    let on_its_rows = scene.on_the_rows(ORBIT);
    assert!(!scene.moves(on_its_rows), "the same block");
    assert_eq!(scene.buttons(), its_button);
    let on_the_next = scene.on_the_header("/tmp");
    assert!(scene.moves(on_the_next), "another block");
    let the_next_button = scene.buttons();
    assert_eq!(the_next_button.len(), 1);
    assert!(the_next_button[0].origin.y > its_button[0].origin.y);
    assert!(scene.moves(ON_THE_SIDEBAR));
    assert_eq!(scene.buttons(), []);
}

#[test]
fn a_press_on_the_button_opens_the_blocks_menu_and_selects_nothing() {
    let mut scene = Scene::after(&ls());
    scene.opened_by_the_button(ORBIT);
    assert_eq!(scene.offered(), [COMMAND, OUTPUT, BOTH, FOLDER]);
    // Dragged over its rows before it is let go, as a selection is made.
    let on_its_rows = scene.on_the_rows(ORBIT);
    let _dragged = scene.moves(on_its_rows);
    let _let_go = scene.router().given(LEFT_RELEASE);
    let _closed = scene.router().given(Input::Key(named(NamedKey::Escape)));
    assert_eq!(scene.offered(), [""; 0]);
    scene.router().act(Action::Copy);
    assert_eq!(scene.copied(), None, "nothing was selected by the press");
}

#[test]
fn each_row_copies_its_part_of_the_block() {
    let mut scene = Scene::after(&ls());
    for (row, copied) in [
        (COMMAND, "ls"),
        (OUTPUT, "a\nb"),
        (BOTH, "ls\na\nb"),
        (FOLDER, ORBIT),
    ] {
        scene.opened_by_the_button(ORBIT);
        scene.pick(row);
        assert_eq!(scene.copied().as_deref(), Some(copied), "{row}");
    }
}

#[test]
fn a_right_press_anywhere_on_a_block_opens_its_menu_where_the_pointer_is() {
    let mut scene = Scene::after(&ls());
    let on_its_rows = scene.on_the_rows(ORBIT);
    scene.opened_by_a_right_press(on_its_rows);
    assert_eq!(scene.offered(), [COMMAND, OUTPUT, BOTH, FOLDER]);
    let list = scene.router().drawn();
    let first = list.texts().find(|text| text.content == COMMAND);
    let first = first.map(|text| text.origin).expect("its first row");
    // Its left is the pointer's. So near the window's foot it is let up.
    assert!(first.x > on_its_rows.x && first.x < on_its_rows.x + 30.0);
    scene.pick(OUTPUT);
    assert_eq!(scene.copied().as_deref(), Some("a\nb"));
    let on_the_header = scene.on_the_header(ORBIT);
    scene.opened_by_a_right_press(on_the_header);
    assert_eq!(scene.offered(), [COMMAND, OUTPUT, BOTH, FOLDER]);
}

#[test]
fn a_right_press_on_no_block_opens_nothing() {
    let mut scene = Scene::after(&ls());
    let _moved = scene.moves(ON_THE_BLANK);
    assert!(!scene.router().given(RIGHT_PRESS));
    assert_eq!(scene.offered(), [""; 0]);
}

// Enter on an empty line: the shell draws the next prompt under it.
#[test]
fn a_prompt_nothing_ran_at_offers_where_it_was_drawn_and_no_more() {
    let left = [&in_folder(ORBIT), &*prompt(), "\r\n"].concat();
    let mut scene = Scene::after(&[left, in_folder("/tmp"), prompt()].concat());
    scene.opened_by_the_button(ORBIT);
    assert_eq!(scene.offered(), [FOLDER]);
    scene.pick(FOLDER);
    assert_eq!(scene.copied().as_deref(), Some(ORBIT));
}

#[test]
fn a_block_drawn_in_a_repository_offers_its_branch_and_copies_it() {
    let board = Board::empty();
    let mut panes = Panes::with_a_board(&board);
    let pane = every_pane(&panes.router)[0];
    let asked = panes.asked_by(pane, &[in_folder(ORBIT), prompt()].concat());
    assert!(panes.answered(&asked, Some("fix/quotes")));
    panes.writes(pane, &starts("git status"));
    let mut scene = Scene { panes, board, pane };
    scene.opened_by_the_button(ORBIT);
    assert_eq!(scene.offered(), [COMMAND, FOLDER, BRANCH]);
    assert!(scene.says("fix/quotes"), "on its row");
    scene.pick(BRANCH);
    assert_eq!(scene.copied().as_deref(), Some("fix/quotes"));
}

#[test]
fn a_command_that_runs_copies_what_it_has_written_by_the_pick() {
    let before = [in_folder(ORBIT), prompt()].concat();
    let mut scene = Scene::after(&[&*before, &starts("make"), "cc a.c\r\n"].concat());
    scene.opened_by_the_button(ORBIT);
    assert_eq!(scene.offered(), [COMMAND, OUTPUT, BOTH, FOLDER]);
    let pane = scene.pane;
    scene.panes.writes(pane, "ld\r\n");
    assert_ne!(scene.offered(), [""; 0], "it stays open as its block grows");
    scene.pick(OUTPUT);
    assert_eq!(scene.copied().as_deref(), Some("cc a.c\nld"));
}

#[test]
fn a_command_that_has_written_nothing_offers_its_line_alone() {
    let before = [in_folder(ORBIT), prompt()].concat();
    let mut scene = Scene::after(&[before, starts("sleep 9")].concat());
    scene.opened_by_the_button(ORBIT);
    assert_eq!(scene.offered(), [COMMAND, FOLDER]);
}

#[test]
fn a_second_press_on_the_button_closes_the_menu_and_a_third_opens_it_again() {
    let mut scene = Scene::after(&ls());
    let button = scene.on_the_button(ORBIT);
    assert!(click(scene.router(), button));
    assert_ne!(scene.offered(), [""; 0]);
    let _let_go = scene.router().given(LEFT_RELEASE);
    assert!(scene.router().given(LEFT_PRESS));
    assert_eq!(scene.offered(), [""; 0]);
    let _let_go_again = scene.router().given(LEFT_RELEASE);
    assert!(scene.router().given(LEFT_PRESS));
    assert_ne!(scene.offered(), [""; 0]);
}

// Three times the lines that are kept: the header stays at the pane's top,
// and its block's rows are under it.
#[test]
fn a_block_whose_first_lines_were_dropped_copies_what_is_left_and_says_so() {
    let before = [in_folder(ORBIT), prompt(), starts("seq")].concat();
    let mut scene = Scene::after(&before);
    let pane = scene.pane;
    let lines: Vec<String> = (0..LINES_KEPT * 3)
        .map(|line| format!("{line}\r\n"))
        .collect();
    scene.panes.writes(pane, &lines.concat());
    scene.opened_by_a_right_press(ON_THE_ROWS);
    scene.pick(OUTPUT);
    let copied = scene.copied().expect("what is left");
    assert!(!copied.starts_with("0\n"), "its first lines have gone");
    assert!(copied.ends_with(&format!("\n{}", LINES_KEPT * 3 - 1)));
    assert!(scene.says(LOST_ITS_START));
}

// It wiped what it had written, between the menu's opening and the pick.
#[test]
fn a_pick_of_a_part_with_nothing_in_it_by_then_says_so_and_copies_nothing() {
    let before = [in_folder(ORBIT), prompt(), starts("top")].concat();
    let mut scene = Scene::after(&[&*before, "load\r\n"].concat());
    scene.opened_by_the_button(ORBIT);
    assert_eq!(scene.offered(), [COMMAND, OUTPUT, BOTH, FOLDER]);
    let pane = scene.pane;
    scene.panes.writes(pane, "\x1b[H\x1b[2J\x1b[3J");
    scene.pick(OUTPUT);
    assert_eq!(scene.copied(), None);
    assert!(scene.says(EMPTY), "{:?}", said(scene.router()));
}

// Its program has the whole screen by the pick, and the block's lines are
// behind that.
#[test]
fn a_pick_of_a_block_that_has_gone_says_so_and_copies_nothing() {
    let mut scene = Scene::after(&ls());
    scene.opened_by_the_button(ORBIT);
    let pane = scene.pane;
    scene.panes.writes(pane, "\x1b[?1049h");
    assert_ne!(scene.offered(), [""; 0], "it is open still");
    scene.pick(OUTPUT);
    assert_eq!(scene.copied(), None);
    assert!(scene.says(GONE));
}

// Word of its program taking the whole screen has not come, so its header
// is drawn still.
#[test]
fn a_menu_asked_of_a_block_that_has_gone_opens_none_and_is_logged() {
    let mut scene = Scene::after(&ls());
    let button = scene.on_the_button(ORBIT);
    scene.panes.feed(scene.pane, "\x1b[?1049h");
    let (_, lines) = logged(|| click(scene.router(), button));
    assert_eq!(scene.offered(), [""; 0]);
    let errors: Vec<_> = lines
        .iter()
        .filter(|(level, _)| *level == Level::Error)
        .collect();
    assert_eq!(errors.len(), 1, "{lines:?}");
    assert!(errors[0].1.contains("which is gone"), "{errors:?}");
}

// Only such a program is told of the mouse, so no press on a block is
// ever a program's.
#[test]
fn a_program_with_the_whole_screen_has_no_blocks_and_so_no_button_and_no_menu() {
    let mut scene = Scene::after(&ls());
    let button = scene.on_the_button(ORBIT);
    let pane = scene.pane;
    scene
        .panes
        .writes(pane, "\x1b[?1049h\x1b[?1000h\x1b[?1006h");
    assert_eq!(scene.buttons(), []);
    let _pressed = click(scene.router(), button);
    assert_eq!(scene.offered(), [""; 0]);
    let _let_go = scene.router().given(LEFT_RELEASE);
    let _opened = scene.router().given(RIGHT_PRESS);
    assert_eq!(scene.offered(), [""; 0]);
}

#[test]
fn a_right_press_on_a_block_of_another_pane_gives_that_pane_the_keys() {
    let mut scene = Scene::after(&ls());
    let first = scene.pane;
    scene.router().act(Action::SplitRight);
    let focus = |router: &Router| router.tabs().current_tab().map(flux_mux::Tab::focus);
    assert_ne!(focus(scene.router()), Some(first));
    let on_its_rows = scene.on_the_rows(ORBIT);
    scene.opened_by_a_right_press(on_its_rows);
    assert_eq!(focus(scene.router()), Some(first));
    assert_eq!(scene.offered(), [COMMAND, OUTPUT, BOTH, FOLDER]);
}

#[test]
fn the_menu_closes_as_its_pane_leaves_the_front() {
    let mut scene = Scene::after(&ls());
    scene.router().act(Action::NewTab);
    scene.router().act(Action::PrevTab);
    scene.opened_by_the_button(ORBIT);
    scene.panes.end(scene.pane);
    let pane = scene.pane;
    let _drawn = crate::drive::told(scene.router(), pane);
    assert_eq!(scene.offered(), [""; 0]);
    assert_eq!(every_pane(scene.router()).len(), 1);
}
