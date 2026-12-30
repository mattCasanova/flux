// A press on the folder or the branch of the strip at the window's foot: the
// old Flux's `footer/pick.rs`.

use flux_complete::Look;
use flux_config::Footer;
use flux_engine::{BranchRead, CompletionAsked, News};
use flux_input::{Button, Input, Modifiers, NamedKey, Press};
use flux_math::Point;
use flux_paneframe::BranchTold;
use flux_testscene::named;

use crate::box_pane::{ASKS_AFTER, Pane, opens, replies, runs, takes};
use crate::branches::in_folder;
use crate::completion::{is_told, shown};
use crate::drive::{WINDOW, handed};
use crate::fakes::{hand_back_bytes, submit_bytes};

// How tall the strip is.
const STRIP: f32 = 46.0;

// At a prompt in `/work` on `main`, which the strip says.
fn at_work() -> Pane {
    let mut pane = Pane::started(Footer {
        show: true,
        muted: false,
    });
    pane.writes(&[in_folder("/work"), opens()].concat());
    pane.passes(ASKS_AFTER);
    assert_eq!(pane.sent(), [hand_back_bytes(1, None)]);
    pane.writes(&replies(1, None, "line="));
    let asked = pane.lookups.asked().pop().expect("the prompt's branch");
    let read = BranchRead {
        pane: asked.pane,
        told: BranchTold {
            prompt: asked.prompt,
            folder: asked.folder,
            branch: Some(b"main".to_vec().into()),
        },
    };
    assert!(pane.router.hear(News::Branch(read), handed(pane.now)));
    pane
}

// The strip's words, and where each starts.
fn strip(pane: &Pane) -> Vec<(String, Point)> {
    let list = pane.router.draw_list(handed(pane.now));
    let in_it = list
        .texts()
        .filter(|text| text.origin.y >= WINDOW.size.height - STRIP);
    in_it
        .map(|text| (text.content.clone(), text.origin))
        .collect()
}

// A left press on the button that says this. True when what is drawn changed.
fn presses(pane: &mut Pane, says: &str) -> bool {
    let (_, at) = strip(pane)
        .into_iter()
        .find(|(words, _)| words == says)
        .expect("a button that says it");
    pane.gives(Input::PointerMoved(Point::new(at.x + 1.0, at.y + 1.0)));
    pane.gives(Input::Button {
        button: Button::Left,
        press: Press::Pressed,
    })
}

fn asked(pane: &Pane) -> Vec<CompletionAsked> {
    pane.wanted.asked()
}

fn asked_once(pane: &Pane) -> CompletionAsked {
    let mut asked = asked(pane);
    assert_eq!(asked.len(), 1, "one question");
    asked.remove(0)
}

fn key(pane: &mut Pane, key: NamedKey) -> bool {
    pane.presses(named(key), Modifiers::default())
}

fn notice(pane: &Pane, words: &str) -> bool {
    let list = pane.router.draw_list(handed(pane.now));
    list.texts().any(|text| text.content == words)
}

#[test]
fn the_folder_types_cd_and_offers_the_folders_there_and_a_pick_goes_to_one() {
    let mut pane = at_work();
    assert_eq!(strip(&pane).len(), 2, "{:?}", strip(&pane));
    assert!(presses(&mut pane, "/work"));
    assert_eq!(shown(&pane), "cd |");
    let asked = asked_once(&pane);
    assert_eq!(asked.look, Look::Folder("/work".into()));
    assert_eq!(pane.menu(), None, "until the disk has said");
    assert!(is_told(&mut pane, &asked, &["src/", "notes.txt", "docs/"]));
    assert_eq!(
        pane.menu(),
        Some(vec!["*docs/".to_owned(), "src/".to_owned()]),
        "folders alone, as `cd` takes"
    );
    assert!(key(&mut pane, NamedKey::ArrowDown));
    pane.sent();
    assert!(key(&mut pane, NamedKey::Enter));
    assert_eq!(pane.menu(), None);
    assert_eq!(pane.sent(), [submit_bytes(2, b"cd src/", None)]);
}

// A Tab would put the one name in. A press is no pick.
#[test]
fn one_folder_alone_is_offered_in_a_menu_too() {
    let mut pane = at_work();
    presses(&mut pane, "/work");
    let asked = asked_once(&pane);
    assert!(is_told(&mut pane, &asked, &["src/"]));
    assert_eq!(pane.menu(), Some(vec!["*src/".to_owned()]));
    assert_eq!(shown(&pane), "cd |");
}

#[test]
fn what_is_typed_narrows_the_buttons_menu_and_a_press_on_a_row_goes_there() {
    let mut pane = at_work();
    presses(&mut pane, "/work");
    let asked = asked_once(&pane);
    is_told(&mut pane, &asked, &["src/", "docs/", "scripts/"]);
    pane.types("s");
    assert_eq!(
        pane.menu(),
        Some(vec!["*scripts/".to_owned(), "src/".to_owned()])
    );
    let card = pane.menu_card().expect("a menu");
    pane.sent();
    // Its second row: the card's rows are 30 points each, under 6.
    pane.gives(Input::PointerMoved(Point::new(
        card.origin.x + 20.0,
        card.origin.y + 6.0 + 45.0,
    )));
    assert!(pane.gives(Input::Button {
        button: Button::Left,
        press: Press::Pressed,
    }));
    assert_eq!(pane.sent(), [submit_bytes(2, b"cd src/", None)]);
}

#[test]
fn a_folder_with_none_in_it_is_said_and_the_line_goes_again() {
    let mut pane = at_work();
    presses(&mut pane, "/work");
    let asked = asked_once(&pane);
    assert!(is_told(&mut pane, &asked, &["notes.txt"]));
    assert_eq!(shown(&pane), "|");
    assert_eq!(pane.menu(), None);
    assert!(notice(&pane, "no folders here"));
    assert_eq!(pane.sent(), [[0_u8; 0]; 0]);
}

#[test]
fn an_escape_at_the_buttons_menu_takes_its_line_away() {
    let mut pane = at_work();
    presses(&mut pane, "/work");
    let asked = asked_once(&pane);
    is_told(&mut pane, &asked, &["src/", "docs/"]);
    pane.types("d");
    assert!(key(&mut pane, NamedKey::Escape));
    assert_eq!(pane.menu(), None);
    assert_eq!(shown(&pane), "|");
}

// A branch checked out changes the files: an Enter runs it, and no pick.
#[test]
fn the_branch_types_git_checkout_and_a_pick_is_put_on_the_line_and_not_run() {
    let mut pane = at_work();
    assert!(presses(&mut pane, "main"));
    assert_eq!(shown(&pane), "git checkout |");
    let asked = asked_once(&pane);
    assert_eq!(asked.look, Look::Branches("/work".into()));
    assert!(is_told(&mut pane, &asked, &["main", "fix/caret"]));
    assert_eq!(
        pane.menu(),
        Some(vec!["*main".to_owned(), "fix/caret".to_owned()])
    );
    key(&mut pane, NamedKey::ArrowDown);
    pane.sent();
    assert!(key(&mut pane, NamedKey::Enter));
    assert_eq!(shown(&pane), "git checkout fix/caret|");
    assert_eq!(pane.sent(), [[0_u8; 0]; 0], "nothing is run");
    assert!(pane.enters());
    assert_eq!(
        pane.sent(),
        [submit_bytes(2, b"git checkout fix/caret", None)]
    );
}

#[test]
fn branches_git_has_not_listed_are_said_and_the_line_goes_again() {
    let mut pane = at_work();
    presses(&mut pane, "main");
    let asked = asked_once(&pane);
    let none = News::Completion(flux_engine::CompletionFound { asked, found: None });
    assert!(pane.router.hear(none, handed(pane.now)));
    assert_eq!(shown(&pane), "|");
    assert!(notice(&pane, "git has not listed the branches here"));
}

// They are not the strip's to replace.
#[test]
fn a_line_with_words_of_its_own_is_left_as_it_is_and_that_is_said() {
    let mut pane = at_work();
    pane.types("make");
    assert!(presses(&mut pane, "/work"));
    assert_eq!(shown(&pane), "make|");
    assert_eq!(asked(&pane), []);
    assert!(notice(
        &pane,
        "the line has words: clear it to pick a folder"
    ));
    assert!(presses(&mut pane, "main"));
    assert!(notice(
        &pane,
        "the line has words: clear it to check out a branch"
    ));
}

// A second press, or one on the other button, is no line of a person's.
#[test]
fn a_line_a_button_typed_is_typed_over_by_the_next_press() {
    let mut pane = at_work();
    presses(&mut pane, "/work");
    let first = asked_once(&pane);
    is_told(&mut pane, &first, &["src/"]);
    assert!(presses(&mut pane, "main"));
    assert_eq!(pane.menu(), None, "a press on anything else closes it");
    assert_eq!(shown(&pane), "git checkout |");
    assert_eq!(asked_once(&pane).look, Look::Branches("/work".into()));
    presses(&mut pane, "/work");
    assert_eq!(shown(&pane), "cd |");
    let again = asked_once(&pane);
    assert!(is_told(&mut pane, &again, &["src/"]));
    assert_eq!(pane.menu(), Some(vec!["*src/".to_owned()]));
}

#[test]
fn while_a_program_has_the_keys_nothing_is_typed_and_that_is_said() {
    let mut pane = at_work();
    pane.types("vim");
    pane.enters();
    pane.writes(&[takes(2), runs()].concat());
    pane.sent();
    assert!(presses(&mut pane, "/work"));
    assert_eq!(asked(&pane), []);
    assert_eq!(pane.sent(), [[0_u8; 0]; 0], "the program is sent nothing");
    assert!(notice(
        &pane,
        "a program is running: pick a folder at the prompt"
    ));
}

// The line is a person's by then.
#[test]
fn an_answer_that_comes_after_more_is_typed_takes_nothing_away() {
    let mut pane = at_work();
    presses(&mut pane, "/work");
    let asked = asked_once(&pane);
    pane.types("x");
    assert!(!is_told(&mut pane, &asked, &["notes.txt"]));
    assert_eq!(shown(&pane), "cd x|");
    assert!(!notice(&pane, "no folders here"));
}
