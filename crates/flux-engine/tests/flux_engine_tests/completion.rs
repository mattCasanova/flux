// Tab in a pane's box: what is asked, of whom, and what an answer does to the
// line, however late it comes. The shell's marks are written by hand, and the
// test answers for the disk.

use std::time::Duration;

use flux_clipboard::Held;
use flux_complete::{Candidate, Found, Kind, Look};
use flux_engine::{CompletionAsked, CompletionFound, News};
use flux_input::{Composed, Composing, Input, KeyInput, Modifiers, NamedKey};
use flux_keys::Action;
use flux_testlog::logged;
use flux_testscene::{named, typed};
use log::Level;

use crate::box_pane::{Pane, ends, mark, opens, replies, runs, takes};
use crate::branches::in_folder;
use crate::drive::{every_pane, handed};
use crate::history::entries;

// A name with a slash after it is a folder's.
pub(crate) fn answer(asked: &CompletionAsked, names: &[&str]) -> News {
    let of = |name: &&str| {
        let kind = match asked.look {
            Look::Branches(_) => Kind::Branch { is_current: false },
            _ if name.ends_with('/') => Kind::Folder,
            _ => Kind::File,
        };
        Candidate::of(name.trim_end_matches('/').as_bytes(), kind).expect("a name to type")
    };
    let found = Found::new(asked.look.clone(), names.iter().map(of).collect(), false);
    News::Completion(CompletionFound {
        asked: asked.clone(),
        found: Some(found),
    })
}

fn folder(path: &str) -> Look {
    Look::Folder(path.into())
}

// At a prompt in `/work`, with nothing to ask of its branch.
pub(crate) fn at_work() -> Pane {
    let mut pane = Pane::at_a_prompt();
    pane.writes(&in_folder("/work"));
    pane
}

fn tabs(pane: &mut Pane) -> bool {
    pane.presses(named(NamedKey::Tab), Modifiers::default())
}

fn hears(pane: &mut Pane, news: News) -> bool {
    pane.router.hear(news, handed(pane.now))
}

// A Tab that asks one thing and changes nothing yet.
pub(crate) fn asks(pane: &mut Pane) -> CompletionAsked {
    assert!(!tabs(pane), "nothing is drawn until it is answered");
    asked_once(pane)
}

// One in a walk, which ends that and the list of it with it.
pub(crate) fn asks_in_a_walk(pane: &mut Pane) -> CompletionAsked {
    assert!(pane.menu().is_some());
    assert!(tabs(pane), "the list is gone");
    assert_eq!(pane.menu(), None);
    asked_once(pane)
}

fn asked_once(pane: &Pane) -> CompletionAsked {
    let mut asked = pane.wanted.asked();
    assert_eq!(asked.len(), 1, "one question");
    asked.remove(0)
}

pub(crate) fn is_told(pane: &mut Pane, asked: &CompletionAsked, names: &[&str]) -> bool {
    hears(pane, answer(asked, names))
}

// The text with a bar where the caret is, in a box of one row.
pub(crate) fn shown(pane: &Pane) -> String {
    let mut text = pane.text();
    let caret = pane.caret().expect("a caret").into();
    while text.chars().count() < caret {
        text.push(' ');
    }
    let before: String = text.chars().take(caret).collect();
    let after: String = text.chars().skip(caret).collect();
    format!("{before}|{after}")
}

#[test]
fn a_tab_asks_for_the_words_folder_and_its_answer_fills_in_the_one_name_that_fits() {
    let mut pane = at_work();
    pane.types("cat sub/my");
    let wanted = asks(&mut pane);
    assert_eq!(wanted.look, folder("/work/sub"));
    assert_eq!(pane.text(), "cat sub/my");
    assert!(is_told(&mut pane, &wanted, &["my file", "other"]));
    assert_eq!(shown(&pane), "cat sub/my\\ file|");
    assert_eq!(pane.sent(), [b""; 0], "the shell hears nothing of it");
    assert!(!is_told(&mut pane, &wanted, &["my file"]), "once");
}

#[test]
fn a_folder_has_its_slash_and_the_next_tab_goes_on_into_it() {
    let mut pane = at_work();
    pane.types("ls sr");
    let work = asks(&mut pane);
    is_told(&mut pane, &work, &["src/"]);
    assert_eq!(shown(&pane), "ls src/|");
    let src = asks(&mut pane);
    assert_eq!(src.look, folder("/work/src"));
    is_told(&mut pane, &src, &["main.rs"]);
    assert_eq!(shown(&pane), "ls src/main.rs|");
}

#[test]
fn several_are_filled_in_as_far_as_they_agree_and_no_further() {
    let mut pane = at_work();
    pane.types("ls ");
    let work = asks(&mut pane);
    assert!(is_told(&mut pane, &work, &["foo.txt", "foobar"]));
    assert_eq!(shown(&pane), "ls foo|");
    assert_eq!(pane.menu(), None);
    let again = asks(&mut pane);
    assert!(is_told(&mut pane, &again, &["foo.txt", "foobar"]));
    assert_eq!(shown(&pane), "ls foo|");
    assert_eq!(
        pane.menu(),
        Some(vec!["*foo.txt".to_owned(), "foobar".to_owned()])
    );
    pane.types("x");
    assert_eq!(pane.menu(), None, "neither fits");
    let of_no_name = asks(&mut pane);
    assert!(!is_told(&mut pane, &of_no_name, &["foo.txt"]));
    assert_eq!(shown(&pane), "ls foox|");
}

#[test]
fn what_needs_no_look_is_filled_in_at_once() {
    for (word, line) in [("~", "cd ~/|"), ("..", "cd ../|")] {
        let mut pane = at_work();
        pane.types(&format!("cd {word}"));
        assert!(tabs(&mut pane));
        assert_eq!(shown(&pane), line);
        assert_eq!(pane.wanted.asked(), []);
    }
}

#[test]
fn branches_are_asked_for_of_the_repository_the_pane_is_in() {
    let mut pane = at_work();
    pane.types("git switch fe");
    let asked = asks(&mut pane);
    assert_eq!(asked.look, Look::Branches("/work".into()));
    assert!(is_told(&mut pane, &asked, &["feat/x", "main"]));
    assert_eq!(shown(&pane), "git switch feat/x|");
}

#[test]
fn a_tab_before_the_folder_is_said_asks_when_it_is() {
    let mut pane = Pane::new();
    pane.types("ls x");
    assert!(!tabs(&mut pane));
    assert_eq!(pane.wanted.asked(), []);
    pane.writes(&in_folder("/work"));
    let wanted = asked_once(&pane);
    assert_eq!(wanted.look, folder("/work"));
}

#[test]
fn a_tab_from_home_before_the_folder_is_said_is_looked_for_at_once() {
    let mut pane = Pane::new();
    pane.types("ls ~/x");
    assert!(!tabs(&mut pane));
    assert_eq!(asked_once(&pane).look, folder(flux_testscene::HOME));
}

#[test]
fn a_line_edited_after_a_tab_that_waited_is_not_completed_when_the_folder_is_said() {
    let mut pane = Pane::new();
    pane.types("ls x");
    assert!(!tabs(&mut pane));
    pane.types("y");
    pane.writes(&in_folder("/work"));
    assert_eq!(pane.wanted.asked(), []);
    assert_eq!(pane.text(), "ls xy");
}

// zsh writes each mark on its own: the folder, then the prompt's start.
#[test]
fn a_tab_that_waited_asks_when_the_folder_and_the_prompt_come_in_two_writes() {
    let mut pane = Pane::new();
    pane.types("ls x");
    assert!(!tabs(&mut pane));
    pane.writes(&in_folder("/work"));
    let wanted = asked_once(&pane);
    assert_eq!(wanted.look, folder("/work"));
    pane.writes(&opens());
    assert_eq!(pane.wanted.asked(), []);
}

#[test]
fn a_tab_that_waited_asks_when_the_folder_and_the_prompt_come_in_one_write() {
    let mut pane = Pane::new();
    pane.types("ls x");
    assert!(!tabs(&mut pane));
    pane.writes(&[in_folder("/work"), opens()].concat());
    let wanted = asked_once(&pane);
    assert_eq!(wanted.look, folder("/work"));
}

// The prompt's start with no folder: the wait holds until the prompt is
// open, then the folder is too late.
#[test]
fn a_tab_that_waited_asks_when_the_folder_comes_after_the_prompt_starts() {
    let mut pane = Pane::new();
    pane.types("ls x");
    assert!(!tabs(&mut pane));
    pane.writes(&mark("A"));
    assert_eq!(pane.wanted.asked(), []);
    pane.writes(&in_folder("/work"));
    let wanted = asked_once(&pane);
    assert_eq!(wanted.look, folder("/work"));
}

#[test]
fn a_tab_after_the_prompt_starts_waits_for_the_folder_until_the_prompt_is_open() {
    let mut pane = Pane::new();
    pane.writes(&mark("A"));
    pane.types("ls x");
    assert!(!tabs(&mut pane));
    assert_eq!(pane.wanted.asked(), []);
    pane.writes(&in_folder("/work"));
    let wanted = asked_once(&pane);
    assert_eq!(wanted.look, folder("/work"));
}

#[test]
fn a_tab_that_waited_is_dropped_when_the_prompt_opens_with_no_folder_said() {
    let mut pane = Pane::new();
    pane.types("ls x");
    assert!(!tabs(&mut pane));
    pane.writes(&opens());
    assert_eq!(pane.wanted.asked(), []);
    pane.writes(&in_folder("/work"));
    assert_eq!(pane.wanted.asked(), []);
}

#[test]
fn a_question_before_the_folder_drops_a_tab_that_waited() {
    let mut pane = Pane::new();
    pane.types("ls x");
    assert!(!tabs(&mut pane));
    pane.writes("Password: ");
    pane.desk.asks_for_a_line(pane.id, true);
    let _heard = pane.router.hear(News::Shell(pane.id), handed(pane.now));
    pane.writes(&in_folder("/work"));
    assert_eq!(pane.wanted.asked(), []);
    assert_eq!(pane.text(), "ls x");
}

#[test]
fn an_answer_after_the_first_prompt_opens_still_fills_the_line() {
    let mut pane = Pane::new();
    pane.writes(&in_folder("/work"));
    pane.types("ls x");
    let wanted = asks(&mut pane);
    pane.writes(&opens());
    assert!(is_told(&mut pane, &wanted, &["xyz"]));
    assert_eq!(pane.text(), "ls xyz");
}

#[test]
fn an_answer_before_the_first_prompt_opens_fills_the_line() {
    let mut pane = Pane::new();
    pane.writes(&in_folder("/work"));
    pane.types("ls x");
    let wanted = asks(&mut pane);
    assert!(is_told(&mut pane, &wanted, &["xyz"]));
    assert_eq!(pane.text(), "ls xyz");
    pane.writes(&opens());
    assert_eq!(pane.text(), "ls xyz");
}

#[test]
fn a_tab_that_waited_is_answered_after_the_folder_and_the_first_prompt() {
    let mut pane = Pane::new();
    pane.types("ls x");
    assert!(!tabs(&mut pane));
    pane.writes(&in_folder("/work"));
    let wanted = asked_once(&pane);
    pane.writes(&opens());
    assert!(is_told(&mut pane, &wanted, &["xyz"]));
    assert_eq!(pane.text(), "ls xyz");
}

#[test]
fn with_no_folder_said_only_a_whole_path_and_one_from_home_are_looked_for() {
    let mut pane = Pane::at_a_prompt();
    for (line, at) in [
        ("ls x", None),
        ("git switch x", None),
        ("ls /usr/x", Some("/usr")),
        ("ls ~/x", Some(flux_testscene::HOME)),
    ] {
        pane.types(line);
        assert!(!tabs(&mut pane));
        let looks: Vec<Look> = pane
            .wanted
            .asked()
            .into_iter()
            .map(|one| one.look)
            .collect();
        assert_eq!(looks, Vec::from_iter(at.map(folder)), "{line}");
        pane.presses(typed("u"), crate::box_pane::ctrl());
    }
}

type Happens = fn(&mut Pane);
type Meanwhile = (&'static str, Happens, &'static str);

// Each ends with the line as it is to stay, whatever the disk says then.
const MEANWHILE: [Meanwhile; 15] = [
    ("a key", |pane| pane.types("x"), "ls fox"),
    (
        "a key the name goes on with",
        |pane| pane.types("o"),
        "ls foo",
    ),
    (
        "a key and it undone",
        |pane| {
            pane.types("x");
            pane.presses(named(NamedKey::Backspace), Modifiers::default());
        },
        "ls fo",
    ),
    (
        "the caret moved",
        |pane| {
            pane.presses(named(NamedKey::ArrowLeft), Modifiers::default());
        },
        "ls fo",
    ),
    (
        "a paste",
        |pane| {
            pane.board.hold(Held::Text("y".to_owned()));
            pane.router.run(Action::Paste, handed(pane.now));
        },
        "ls foy",
    ),
    (
        "a paste undone",
        |pane| {
            pane.board.hold(Held::Text("o".to_owned()));
            pane.router.run(Action::Paste, handed(pane.now));
            pane.presses(named(NamedKey::Backspace), Modifiers::default());
        },
        "ls fo",
    ),
    (
        "text an input method made undone",
        |pane| {
            pane.gives(Input::Composed(Composed {
                text: "o".to_owned(),
            }));
            pane.presses(named(NamedKey::Backspace), Modifiers::default());
        },
        "ls fo",
    ),
    (
        "text composed",
        |pane| {
            pane.gives(Input::Composing(Composing {
                text: "z".to_owned(),
                marked: None,
            }));
            pane.gives(Input::Composing(Composing {
                text: String::new(),
                marked: None,
            }));
        },
        "ls fo",
    ),
    (
        "a walk back and out of it",
        |pane| {
            let before = flux_lookup::Found::Before(entries(&["one"]));
            hears(pane, News::History(before));
            pane.presses(named(NamedKey::ArrowUp), Modifiers::default());
            pane.presses(named(NamedKey::ArrowDown), Modifiers::default());
        },
        "ls fo",
    ),
    (
        "a line cut on its way",
        |pane| {
            pane.enters();
            pane.writes(&replies(2, None, "cut"));
        },
        "ls fo",
    ),
    (
        "an Enter, and the same typed at the next prompt",
        |pane| {
            pane.enters();
            pane.writes(&[takes(2), runs(), ends()].concat());
            pane.types("ls fo");
        },
        "ls fo",
    ),
    (
        "another folder",
        |pane| pane.writes(&in_folder("/other")),
        "ls fo",
    ),
    (
        "what lay on the shell's line",
        |pane| {
            pane.writes(&ends());
            pane.passes(crate::box_pane::ASKS_AFTER);
            pane.writes(&replies(2, None, "line=x"));
        },
        "xls fo",
    ),
    (
        "another pane's keys, and back",
        |pane| {
            pane.router.run(Action::SplitRight, handed(pane.now));
            pane.router.run(Action::ClosePane, handed(pane.now));
        },
        "ls fo",
    ),
    (
        "another window",
        |pane| {
            pane.gives(Input::FocusLost);
        },
        "ls fo",
    ),
];

#[test]
fn an_answer_that_comes_once_anything_is_another_is_dropped() {
    for (what, meanwhile, line) in MEANWHILE {
        let mut pane = at_work();
        pane.types("ls fo");
        let wanted = asks(&mut pane);
        meanwhile(&mut pane);
        is_told(&mut pane, &wanted, &["foobar"]);
        assert_eq!(pane.text(), line, "{what}");
    }
}

#[test]
fn what_is_no_typing_leaves_the_question_as_it_was() {
    let mut pane = at_work();
    pane.types("ls fo");
    let wanted = asks(&mut pane);
    pane.writes("");
    pane.passes(Duration::from_mins(1));
    pane.presses(named(NamedKey::Shift), Modifiers::default());
    pane.gives(Input::Composing(Composing {
        text: String::new(),
        marked: None,
    }));
    assert!(is_told(&mut pane, &wanted, &["foo"]));
    assert_eq!(shown(&pane), "ls foo|");
}

// It may have to be given to another thread.
#[test]
fn a_second_tab_at_the_same_line_asks_the_same_question_again() {
    let mut pane = at_work();
    pane.types("ls fo");
    let first = asks(&mut pane);
    for _ in 0..3_u8 {
        assert_eq!(asks(&mut pane), first);
    }
    assert!(is_told(&mut pane, &first, &["foo"]));
    assert!(!is_told(&mut pane, &first, &["foo"]));
    assert_eq!(shown(&pane), "ls foo|");
    assert_ne!(asks(&mut pane).number, first.number);
}

#[test]
fn a_tab_after_the_folder_changed_is_another_question_for_the_new_one() {
    let mut pane = at_work();
    pane.types("ls fo");
    let of_the_old = asks(&mut pane);
    pane.writes(&in_folder("/other"));
    let of_the_new = asks(&mut pane);
    assert_eq!(of_the_new.look, folder("/other"));
    is_told(&mut pane, &of_the_old, &["fold"]);
    assert_eq!(shown(&pane), "ls fo|");
    is_told(&mut pane, &of_the_new, &["fonew"]);
    assert_eq!(shown(&pane), "ls fonew|");
}

// Written by the shell, and no news of it heard: a line typed ahead did it.
#[test]
fn an_answer_heard_before_the_shell_is_asks_the_shell_first() {
    let printed = [runs(), "printed\r\n".to_owned(), ends()].concat();
    let elsewhere = in_folder("/other");
    for (written, shows) in [(&elsewhere, false), (&printed, true)] {
        let mut pane = at_work();
        pane.types("ls fo");
        let asked = asks(&mut pane);
        pane.desk.feed(pane.id, written.as_bytes());
        let is_drawn = is_told(&mut pane, &asked, &["foo"]);
        assert_eq!(pane.text(), "ls fo", "{written:?}");
        if shows {
            assert!(is_drawn, "what the take found is not lost");
        }
        assert!(!is_told(&mut pane, &asked, &["foo"]));
    }
}

// What it found written is drawn with the name.
#[test]
fn an_answer_heard_before_what_the_shell_printed_is_used_all_the_same() {
    let mut pane = at_work();
    pane.types("ls fo");
    let asked = asks(&mut pane);
    pane.desk.feed(pane.id, b"\x1b[m");
    assert!(is_told(&mut pane, &asked, &["foo"]));
    assert_eq!(shown(&pane), "ls foo|");
}

// The first one's folder is slow, and its answer comes last or first.
#[test]
fn of_two_tabs_at_two_lines_only_the_last_is_answered() {
    for is_first_first in [true, false] {
        let mut pane = at_work();
        pane.types("ls a/fo");
        let first = asks(&mut pane);
        pane.presses(typed("w"), crate::box_pane::ctrl());
        pane.types("b/fo");
        let last = asks(&mut pane);
        if is_first_first {
            assert!(!is_told(&mut pane, &first, &["foa"]));
        }
        assert!(is_told(&mut pane, &last, &["fob"]));
        assert!(!is_told(&mut pane, &first, &["foa"]));
        assert_eq!(shown(&pane), "ls b/fob|");
    }
}

#[test]
fn an_answer_goes_to_the_pane_that_asked_and_to_a_closed_one_not_at_all() {
    let mut pane = at_work();
    pane.types("ls fo");
    let left = asks(&mut pane);
    pane.router.run(Action::SplitRight, handed(pane.now));
    let right = every_pane(&pane.router)[1];
    pane.id = right;
    pane.writes(&[in_folder("/work"), opens()].concat());
    pane.types("ls fo");
    let wanted = asks(&mut pane);
    assert_eq!((left.pane == right, wanted.pane), (false, right));
    assert!(!is_told(&mut pane, &left, &["foo"]), "it lost the keys");
    let of_left = pane.lines().iter().map(crate::box_pane::text_of).next();
    assert_eq!(of_left.as_deref(), Some("ls fo"));

    pane.router.run(Action::ClosePane, handed(pane.now));
    let (changed, lines) = logged(|| is_told(&mut pane, &wanted, &["foo"]));
    assert!(!changed);
    let gone = format!("{right:?} is gone: what a Tab in it asked for is dropped");
    assert_eq!(lines, [(Level::Debug, gone)]);
}

#[test]
fn each_tab_looks_anew_so_a_file_made_since_is_seen() {
    let mut pane = at_work();
    pane.types("ls f");
    let first = asks(&mut pane);
    is_told(&mut pane, &first, &["foo-a", "foo-b"]);
    pane.types("b");
    let since = asks(&mut pane);
    assert_ne!(since.number, first.number);
    is_told(&mut pane, &since, &["foo-a", "foo-b", "foo-bar"]);
    assert_eq!(shown(&pane), "ls foo-b|", "it is not the only one now");
}

#[test]
fn of_a_list_that_was_cut_the_only_one_is_offered_and_of_no_folder_nothing_is() {
    let mut pane = at_work();
    pane.types("ls fo");
    let first = asks(&mut pane);
    let one = Candidate::of(b"foo", Kind::File).into_iter().collect();
    let cut = Found::new(first.look.clone(), one, true);
    let told = |by: CompletionAsked, found| News::Completion(CompletionFound { asked: by, found });
    assert!(hears(&mut pane, told(first, Some(cut))));
    assert_eq!(pane.menu(), Some(vec!["*foo".to_owned()]));
    pane.presses(named(NamedKey::Escape), Modifiers::default());
    let again = asks(&mut pane);
    assert!(!hears(&mut pane, told(again, None)));
    asks(&mut pane);
    assert_eq!(shown(&pane), "ls fo|");
}

#[test]
fn a_tab_is_the_programs_while_it_has_the_keys_and_with_shift_it_is_nobodys() {
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let tab = || KeyInput {
        text: Some("\t".to_owned()),
        ..named(NamedKey::Tab)
    };
    let mut pane = at_work();
    pane.types("ls fo");
    assert!(!pane.presses(tab(), shift));
    assert_eq!(shown(&pane), "ls fo|");
    pane.enters();
    pane.writes(&[takes(2), runs()].concat());
    let _the_line = pane.sent();
    pane.presses(tab(), Modifiers::default());
    assert_eq!(pane.sent(), [b"\t"]);
    pane.writes(&ends());
    pane.board.hold(Held::Text("a\tb".to_owned()));
    pane.router.run(Action::Paste, handed(pane.now));
    assert_eq!(pane.text(), "a       b");
    assert_eq!(pane.wanted.asked(), []);
}

#[test]
fn a_word_in_the_middle_of_several_rows_is_completed_where_it_is() {
    let mut pane = at_work();
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    pane.types("cat a fo");
    pane.presses(named(NamedKey::Enter), shift);
    pane.types("ls b");
    for _ in 0..5_u8 {
        pane.presses(named(NamedKey::ArrowLeft), Modifiers::default());
    }
    let wanted = asks(&mut pane);
    assert!(is_told(&mut pane, &wanted, &["foo.txt"]));
    assert_eq!(pane.text(), "cat a foo.txt\nls b");
    assert_eq!(pane.caret_at(), Some((13, 0)));
}

// A name so long that the line wraps, in the frame that has room for it.
#[test]
fn a_line_that_wraps_once_it_is_filled_in_has_its_rows_in_the_same_change() {
    let mut pane = at_work();
    pane.types("cat a");
    let wanted = asks(&mut pane);
    let name = "a".repeat(150);
    assert_eq!(pane.box_rows(), 1);
    assert!(is_told(&mut pane, &wanted, &[&name]));
    assert_eq!(pane.box_rows(), 2);
    assert_eq!(pane.text().replace('\n', ""), format!("cat {name}"));
}

#[test]
fn a_command_walked_to_and_completed_is_the_persons_own() {
    let mut pane = at_work();
    let before = flux_lookup::Found::Before(entries(&["cat fo"]));
    hears(&mut pane, News::History(before));
    pane.types("draft");
    pane.presses(named(NamedKey::ArrowUp), Modifiers::default());
    let wanted = asks_in_a_walk(&mut pane);
    is_told(&mut pane, &wanted, &["foo"]);
    pane.presses(named(NamedKey::ArrowDown), Modifiers::default());
    assert_eq!(shown(&pane), "cat foo|", "no walk is under way");
}

#[test]
fn nothing_typed_looked_for_or_found_is_in_the_log() {
    let ((), lines) = logged(|| {
        let mut pane = Pane::at_a_prompt();
        pane.writes(&in_folder("/SECRET"));
        for line in ["ls SECR", "ls $SECRET/", "git switch SECR"] {
            pane.types(line);
            tabs(&mut pane);
            for wanted in pane.wanted.asked() {
                is_told(&mut pane, &wanted, &["SECRET"]);
                is_told(&mut pane, &wanted, &["SECRET"]);
            }
            pane.presses(typed("u"), crate::box_pane::ctrl());
        }
    });
    assert!(lines.len() >= 2, "{lines:?}");
    assert!(!format!("{lines:?}").contains("SECR"), "{lines:?}");
}
