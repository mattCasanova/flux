// The branch in each command's header, with a stand-in for whoever looks
// it up.

use std::rc::Rc;
use std::slice;

use flux_config::{Config, Footer};
use flux_engine::{BranchAsked, BranchRead, ChangesAsked, ChangesRead, News, Router, StateStart};
use flux_input::Input;
use flux_keys::{Action, Keymap};
use flux_mux::PaneId;
use flux_paneframe::{BranchTold, Changed, ChangesTold, HiddenBytes};
use flux_testlog::logged;
use log::Level;

use crate::drive::{Drive as _, WINDOW, any_moment, every_pane, start_with, told};
use crate::fakes::{Board, Counts, Desk, DeskShells, Lookups};
use crate::headers::{mark_saying, nonce};

pub(crate) struct Panes {
    pub(crate) router: Router,
    desk: Rc<Desk>,
    lookups: Rc<Lookups>,
    counts: Rc<Counts>,
}

impl Panes {
    pub(crate) fn new() -> Self {
        Self::started(false, &Board::empty())
    }

    // With what stands in for the clipboard.
    pub(crate) fn with_a_board(board: &Rc<Board>) -> Self {
        Self::started(false, board)
    }

    // With the strip at the window's foot, which says the folder and the
    // branch of a prompt that waits.
    pub(crate) fn with_the_strip() -> Self {
        Self::started(true, &Board::empty())
    }

    fn started(with_the_strip: bool, board: &Rc<Board>) -> Self {
        let (shells, desk) = DeskShells::signed(Some(nonce()));
        let lookups = Rc::<Lookups>::default();
        let counts = Rc::<Counts>::default();
        let sidebar = Config::default().sidebar;
        let start = StateStart {
            branches: lookups.stand_in(),
            changes: counts.stand_in(),
            clipboard: board.stand_in(),
            footer: Footer {
                show: with_the_strip,
                muted: false,
            },
            ..start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells))
        };
        Self {
            router: Router::new(start, any_moment()),
            desk,
            lookups,
            counts,
        }
    }

    // Of whoever asks git what is changed, since the last look.
    pub(crate) fn counts_asked(&self) -> Vec<ChangesAsked> {
        self.counts.asked()
    }

    // The one question that git was asked since the last look.
    pub(crate) fn count_asked(&self) -> ChangesAsked {
        let mut asked = self.counts_asked();
        assert_eq!(asked.len(), 1, "{asked:?}");
        asked.remove(0)
    }

    // git's answer. True when what is drawn changed.
    pub(crate) fn counted(&mut self, asked: &ChangesAsked, changes: Option<Changed>) -> bool {
        let read = ChangesRead {
            pane: asked.pane,
            told: ChangesTold {
                prompt: asked.prompt,
                folder: asked.folder.clone(),
                changes,
            },
        };
        self.router.hear(News::Changes(read), any_moment())
    }

    // The strip's words, left to right.
    pub(crate) fn strip(&self) -> Vec<String> {
        let list = self.router.drawn();
        let in_it = list
            .texts()
            .filter(|text| text.origin.y >= WINDOW.size.height - STRIP);
        in_it.map(|text| text.content.clone()).collect()
    }

    // True when what is drawn changed.
    pub(crate) fn wrote(&mut self, pane: PaneId, written: &str) -> bool {
        self.feed(pane, written);
        told(&mut self.router, pane)
    }

    // With no news of it.
    pub(crate) fn feed(&self, pane: PaneId, written: &str) {
        self.desk.feed(pane, written.as_bytes());
    }

    pub(crate) fn end(&self, pane: PaneId) {
        self.desk.end(pane);
    }

    pub(crate) fn reads_keys(&self, pane: PaneId, reads_keys: bool) {
        self.desk.reads_keys(pane, reads_keys);
    }

    pub(crate) fn rows(&self, pane: PaneId) -> u16 {
        self.desk.rows(pane)
    }

    pub(crate) fn into_parts(self) -> (Router, Rc<Desk>) {
        (self.router, self.desk)
    }

    pub(crate) fn writes(&mut self, pane: PaneId, written: &str) {
        let _drawn = self.wrote(pane, written);
    }

    // The one question that writing this led to.
    pub(crate) fn asked_by(&mut self, pane: PaneId, written: &str) -> BranchAsked {
        self.writes(pane, written);
        let mut asked = self.lookups.asked();
        assert_eq!(asked.len(), 1, "{asked:?}");
        asked.remove(0)
    }

    // True when what is drawn changed.
    pub(crate) fn answered(&mut self, asked: &BranchAsked, branch: Option<&str>) -> bool {
        let read = BranchRead {
            pane: asked.pane,
            told: BranchTold {
                prompt: asked.prompt,
                folder: asked.folder.clone(),
                branch: branch.map(|name| name.as_bytes().to_vec().into()),
            },
        };
        self.router.hear(News::Branch(read), any_moment())
    }

    // Each header drawn, top first: its folder and its branch. Last, what
    // the strip says of the prompt that waits, as a header would say it.
    pub(crate) fn headers(&self) -> Vec<String> {
        let list = self.router.drawn();
        let mut headers: Vec<String> = Vec::new();
        let mut strip: Vec<&str> = Vec::new();
        for text in list.texts() {
            if text.origin.x < self.router.sidebar().room() {
                continue;
            }
            if text.origin.y >= WINDOW.size.height - STRIP {
                strip.push(&text.content);
                continue;
            }
            match headers.last_mut() {
                Some(header) if text.content.starts_with("git:(") => {
                    *header = format!("{header} {}", text.content);
                }
                _ if text.content.starts_with(['/', '~']) => headers.push(text.content.clone()),
                _ => {}
            }
        }
        match strip[..] {
            [folder] => headers.push(folder.to_owned()),
            [folder, branch] => headers.push(format!("{folder} git:({branch})")),
            _ => {}
        }
        headers
    }
}

// How tall the strip at the window's foot is.
const STRIP: f32 = 46.0;

pub(crate) fn hidden(folder: &str) -> HiddenBytes {
    folder.as_bytes().to_vec().into()
}

pub(crate) fn in_folder(folder: &str) -> String {
    mark_saying("F", &format!("folder={folder};"))
}

pub(crate) fn prompt() -> String {
    [mark_saying("A", ""), mark_saying("B", "")].concat()
}

// What a command writes, up to the next prompt.
pub(crate) fn ran(line: &str) -> String {
    let marks = [mark_saying("C", ""), mark_saying("D;0", ""), prompt()].concat();
    [line, "\r\n", &marks].concat()
}

#[test]
fn a_block_keeps_the_branch_its_prompt_was_drawn_on_and_the_next_prompt_has_the_new_one() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    let first = panes.asked_by(pane, &[in_folder("/repo"), prompt()].concat());
    assert_eq!((first.pane, &first.folder), (pane, &hidden("/repo")));
    assert_eq!(panes.headers(), ["/repo"], "until it is known");
    assert!(panes.answered(&first, Some("main")));
    assert_eq!(panes.headers(), ["/repo git:(main)"]);

    let second = panes.asked_by(pane, &ran("git checkout x"));
    assert_ne!(second.prompt, first.prompt);
    let as_before = ["/repo git:(main)", "/repo git:(main)"];
    assert_eq!(panes.headers(), as_before, "it does not come and go");
    assert!(panes.answered(&second, Some("x")));
    assert_eq!(panes.headers(), ["/repo git:(main)", "/repo git:(x)"]);
}

#[test]
fn a_branch_is_asked_for_once_a_prompt_whatever_else_is_written_and_typed() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    let asked = panes.asked_by(pane, &[in_folder("/repo"), prompt()].concat());
    panes.writes(pane, "typed");
    panes.writes(pane, "");
    panes.router.act(Action::ToggleSidebar);
    assert!(panes.answered(&asked, Some("main")));
    panes.writes(
        pane,
        &["\r\n", &mark_saying("C", ""), "printed\r\n"].concat(),
    );
    assert_eq!(panes.lookups.asked(), []);
    assert!(!panes.answered(&asked, Some("main")), "nothing is new");
}

#[test]
fn a_late_answer_goes_to_the_block_it_was_asked_for() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    let first = panes.asked_by(pane, &[in_folder("/a"), prompt()].concat());
    let elsewhere = ["cd /b\r\n", &mark_saying("C", ""), &mark_saying("D;0", "")].concat();
    let moved = [elsewhere, in_folder("/b"), prompt()].concat();
    let second = panes.asked_by(pane, &moved);
    assert_eq!(second.folder, hidden("/b"));
    assert!(!panes.answered(&second, None), "in no repository");
    assert!(panes.answered(&first, Some("late")));
    assert_eq!(panes.headers(), ["/a git:(late)", "/b"]);
}

const KNOWN: &str = "/repo git:(main)";

// One pane, at a prompt that has been told it is on `main`.
fn on_main() -> (Panes, PaneId) {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    let first = panes.asked_by(pane, &[in_folder("/repo"), prompt()].concat());
    assert!(panes.answered(&first, Some("main")));
    (panes, pane)
}

#[test]
fn of_two_prompts_between_two_takes_the_first_is_never_asked_for_and_says_no_branch() {
    let (mut panes, pane) = on_main();
    let both = [ran("git checkout x"), ran("git checkout y")].concat();
    let newest = panes.asked_by(pane, &both);
    assert_eq!(panes.headers(), [KNOWN, "/repo", "/repo"]);
    assert!(panes.answered(&newest, Some("y")));
    assert_eq!(panes.headers(), [KNOWN, "/repo", "/repo git:(y)"]);
}

#[test]
fn a_prompt_whose_question_was_replaced_says_no_branch() {
    let (mut panes, pane) = on_main();
    let _replaced = panes.asked_by(pane, &ran("git checkout x"));
    assert_eq!(panes.headers(), [KNOWN, KNOWN], "a guess");
    let newest = panes.asked_by(pane, &ran("git checkout y"));
    assert!(panes.answered(&newest, Some("y")));
    assert_eq!(panes.headers(), [KNOWN, "/repo", "/repo git:(y)"]);
}

#[test]
fn with_no_answer_coming_any_more_no_prompt_but_the_one_after_the_last_guesses() {
    let (mut panes, pane) = on_main();
    for _ in 0..3_u8 {
        let _never_read = panes.asked_by(pane, &ran("git checkout x"));
    }
    assert_eq!(panes.headers(), [KNOWN, "/repo", "/repo", "/repo"]);
}

// With nothing written at it, it keeps its block.
#[test]
fn a_prompt_drawn_again_in_another_folder_is_asked_for_there_and_takes_that_answer_alone() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    let of_a = panes.asked_by(pane, &[in_folder("/a"), prompt()].concat());
    let of_b = panes.asked_by(pane, &[in_folder("/b"), prompt()].concat());
    assert_eq!(of_a.prompt, of_b.prompt);
    assert_eq!(
        (of_a.folder.clone(), of_b.folder.clone()),
        (hidden("/a"), hidden("/b"))
    );
    assert!(!panes.answered(&of_a, Some("of-a")));
    assert_eq!(panes.headers(), ["/b"]);
    assert!(panes.answered(&of_b, Some("of-b")));
    assert!(!panes.answered(&of_a, Some("of-a")), "later still");
    assert_eq!(panes.headers(), ["/b git:(of-b)"]);
}

#[test]
fn a_question_and_its_answer_print_neither_a_folder_nor_a_branch() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    let asked = panes.asked_by(pane, &[in_folder("/SECRET"), prompt()].concat());
    let told = BranchTold {
        prompt: asked.prompt,
        folder: asked.folder.clone(),
        branch: Some(hidden("SECRET")),
    };
    let printed = format!("{asked:?} {told:?}");
    assert!(!printed.contains("SECRET"), "{printed}");
}

#[test]
fn a_prompt_in_a_tab_behind_is_asked_for_and_has_its_branch_when_the_tab_is_in_front() {
    let mut panes = Panes::with_the_strip();
    let behind = every_pane(&panes.router)[0];
    panes.router.act(Action::NewTab);
    let asked = panes.asked_by(behind, &[in_folder("/repo"), prompt()].concat());
    assert_eq!(asked.pane, behind);
    assert!(panes.answered(&asked, Some("main")), "its row says it");
    assert!(!panes.answered(&asked, Some("main")), "and had it");
    panes.router.act(Action::PrevTab);
    assert_eq!(panes.headers(), ["/repo git:(main)"]);
}

fn gives(panes: &mut Panes, input: Input) {
    let _drawn = panes.router.given(input);
}

// Another program may have changed it since the prompt was drawn.
#[test]
fn a_prompt_that_waits_is_asked_for_again_as_the_window_or_its_tab_comes_forward() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    let first = panes.asked_by(pane, &[in_folder("/repo"), prompt()].concat());
    assert!(panes.answered(&first, Some("6919a10")));
    gives(&mut panes, Input::FocusLost);
    assert_eq!(panes.lookups.asked(), []);
    gives(&mut panes, Input::FocusGained);
    let again = panes.lookups.asked();
    assert_eq!(again, slice::from_ref(&first), "the same prompt, once");
    assert!(panes.answered(&first, Some("master")));
    assert_eq!(panes.headers(), ["/repo git:(master)"]);
    gives(&mut panes, Input::FocusGained);
    assert_eq!(panes.lookups.asked(), [], "it had the keyboard already");

    panes.router.act(Action::NewTab);
    assert_eq!(panes.lookups.asked(), []);
    panes.router.act(Action::PrevTab);
    assert_eq!(panes.lookups.asked(), [first], "its tab is in front again");
}

#[test]
fn a_prompt_whose_command_runs_keeps_the_branch_that_began_on() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    let asked = panes.asked_by(pane, &[in_folder("/repo"), prompt()].concat());
    assert!(panes.answered(&asked, Some("main")));
    panes.writes(pane, &["sleep 9\r\n", &mark_saying("C", "")].concat());
    gives(&mut panes, Input::FocusLost);
    gives(&mut panes, Input::FocusGained);
    assert_eq!(panes.lookups.asked(), []);
}

#[test]
fn two_panes_prompts_are_each_answered_for_their_own() {
    let mut panes = Panes::with_the_strip();
    panes.router.act(Action::SplitRight);
    let [left, right] = [0, 1].map(|index| every_pane(&panes.router)[index]);
    let at_a_prompt = [in_folder("/repo"), prompt()].concat();
    let of_the_left = panes.asked_by(left, &at_a_prompt);
    let of_the_right = panes.asked_by(right, &at_a_prompt);
    assert!(panes.answered(&of_the_right, Some("right")));
    assert_eq!(panes.headers(), ["/repo git:(right)"], "the pane in focus");
    let _heard = panes.answered(&of_the_left, Some("left"));
    assert_eq!(panes.headers(), ["/repo git:(right)"]);
    panes.router.act(Action::FocusPaneLeft);
    assert_eq!(panes.headers(), ["/repo git:(left)"]);
}

#[test]
fn an_answer_for_a_pane_that_has_closed_or_a_block_that_has_gone_is_nothing() {
    let mut panes = Panes::with_the_strip();
    let first = every_pane(&panes.router)[0];
    let wiped = panes.asked_by(first, &[in_folder("/repo"), prompt()].concat());
    panes.writes(first, &["x\r\n", &mark_saying("C", ""), "\x1bc"].concat());
    let after = [mark_saying("D;0", ""), "\x1bc".to_owned()].concat();
    panes.writes(first, &after);
    assert!(!panes.answered(&wiped, Some("main")), "its block has gone");

    panes.router.act(Action::SplitRight);
    let second = every_pane(&panes.router)[1];
    let asked = panes.asked_by(second, &[in_folder("/repo"), prompt()].concat());
    panes.router.act(Action::ClosePane);
    let (changed, lines) = logged(|| panes.answered(&asked, Some("main")));
    assert!(!changed);
    let gone = format!("{second:?} is gone: a branch read for it is dropped");
    assert_eq!(lines, [(Level::Debug, gone)]);
}

#[test]
fn a_prompt_whose_shell_says_no_folder_is_not_asked_for() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    panes.writes(pane, &prompt());
    assert_eq!(panes.lookups.asked(), []);
}

#[test]
fn no_line_of_the_log_names_a_branch_or_the_folder_it_is_of() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    let ((), lines) = logged(|| {
        let asked = panes.asked_by(pane, &[in_folder("/SECRET"), prompt()].concat());
        assert!(panes.answered(&asked, Some("SECRET")));
        panes.router.act(Action::ClosePane);
        let _gone = panes.answered(&asked, Some("SECRET"));
    });
    assert!(lines.len() > 3, "{lines:?}");
    assert!(!format!("{lines:?}").contains("SECRET"), "{lines:?}");
}
