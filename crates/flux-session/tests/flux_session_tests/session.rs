use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use flux_session::{NotRestored, Session, Unread, to_text};
use flux_testdir::Scratch;
use flux_testlog::{at, logged};
use log::Level;

use crate::given::{HOME, one_tab, pane, three_tabs};

fn folder(state: &Scratch) -> PathBuf {
    state.path().join("session")
}

fn claim(state: &Scratch) -> Option<Session> {
    Session::claim(state.path(), &folder(state)).unwrap_or_else(|error| panic!("{error}"))
}

fn claimed(state: &Scratch) -> Session {
    claim(state).unwrap_or_else(|| panic!("no other holds it"))
}

fn there(state: &Scratch) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder(state))
        .unwrap_or_else(|error| panic!("{error}"))
        .map(|entry| entry.unwrap_or_else(|error| panic!("{error}")).file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn mode(path: &Path) -> u32 {
    let about = std::fs::metadata(path).unwrap_or_else(|error| panic!("{error}"));
    about.permissions().mode() & 0o777
}

fn put(state: &Scratch, name: &str, text: &str) {
    std::fs::write(folder(state).join(name), text).unwrap_or_else(|error| panic!("{error}"));
}

fn text_of_three() -> String {
    to_text(&three_tabs()).unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn the_first_to_claim_owns_the_session_until_it_is_gone() {
    let state = Scratch::for_this_test(&[]);
    let first = claimed(&state);
    assert!(claim(&state).is_none(), "another holds it");
    assert!(claim(&state).is_none(), "and still does");
    drop(first);
    let second = claimed(&state);
    assert!(claim(&state).is_none());
    drop(second);
}

#[test]
fn its_folder_and_its_files_are_the_persons_alone() {
    let state = Scratch::for_this_test(&[]);
    let session = claimed(&state);
    session
        .save(&three_tabs())
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(mode(&folder(&state)), 0o700);
    assert_eq!(mode(&folder(&state).join("owner.lock")), 0o600);
    assert_eq!(mode(&folder(&state).join("last.toml")), 0o600);
    assert_eq!(there(&state), ["last.toml", "owner.lock"]);
}

#[test]
fn with_nothing_saved_there_is_nothing_to_take() {
    let state = Scratch::for_this_test(&[]);
    let session = claimed(&state);
    assert!(matches!(session.take(), Ok(None)));
    assert_eq!(there(&state), ["owner.lock"]);
}

#[test]
fn what_was_saved_is_taken_by_the_next_flux_and_is_aside_until_it_survived() {
    let state = Scratch::for_this_test(&[]);
    let first = claimed(&state);
    first
        .save(&three_tabs())
        .unwrap_or_else(|error| panic!("{error}"));
    drop(first);
    let second = claimed(&state);
    let taken = second.take().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(taken, Some(three_tabs()));
    assert_eq!(there(&state), ["last.toml.loading", "owner.lock"]);
    // The first save puts it back under its name.
    second
        .save(&three_tabs())
        .unwrap_or_else(|error| panic!("{error}"));
    second.survived();
    assert_eq!(there(&state), ["last.toml", "owner.lock"]);
}

#[test]
fn a_later_save_takes_the_place_of_the_one_before() {
    let state = Scratch::for_this_test(&[]);
    let session = claimed(&state);
    for layout in [three_tabs(), one_tab(pane(HOME)), three_tabs()] {
        session
            .save(&layout)
            .unwrap_or_else(|error| panic!("{error}"));
        let on_disk = std::fs::read_to_string(folder(&state).join("last.toml"))
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(Ok(on_disk), to_text(&layout));
    }
    assert_eq!(
        there(&state),
        ["last.toml", "owner.lock"],
        "no half is left"
    );
}

#[test]
fn a_layout_flux_died_loading_is_set_aside_and_met_only_once() {
    let state = Scratch::for_this_test(&[]);
    let session = claimed(&state);
    put(&state, "last.toml.loading", &text_of_three());
    // What the run that died may have saved of it.
    put(&state, "last.toml", &text_of_three());
    put(&state, "last.toml.bad", "an older one");
    let taken = session.take();
    assert!(matches!(taken, Err(NotRestored::DiedLoading)), "{taken:?}");
    assert_eq!(there(&state), ["last.toml.bad", "owner.lock"]);
    let kept = std::fs::read_to_string(folder(&state).join("last.toml.bad"));
    assert_eq!(kept.ok(), Some(text_of_three()), "in place of the older");
    assert!(matches!(session.take(), Ok(None)), "the next start is new");
}

#[test]
fn a_file_that_cannot_be_used_is_set_aside_and_the_reason_holds_nothing_of_it() {
    let state = Scratch::for_this_test(&[]);
    let session = claimed(&state);
    let cases = [
        (
            "folder = \"/secret/place\"\n[[oops\n",
            "it is not TOML, at line 2",
        ),
        (
            "version = 9\ncurrent_tab = 0\ntabs = []\n",
            "it is version 9, and this Flux reads version 1",
        ),
    ];
    for (text, why) in cases {
        put(&state, "last.toml", text);
        let (taken, said) = logged(|| session.take());
        let refused = taken.expect_err("no layout");
        assert_eq!(refused.to_string(), "the saved layout could not be used");
        let chain = std::error::Error::source(&refused).map(ToString::to_string);
        assert_eq!(chain.as_deref(), Some(why));
        assert_eq!(there(&state), ["last.toml.bad", "owner.lock"]);
        let kept = std::fs::read_to_string(folder(&state).join("last.toml.bad"));
        assert_eq!(kept.ok().as_deref(), Some(text));
        assert!(at(&said, Level::Error).is_empty(), "{said:?}");
    }
}

#[test]
fn a_huge_file_and_one_that_is_no_file_are_not_opened() {
    let state = Scratch::for_this_test(&[]);
    let session = claimed(&state);
    put(&state, "last.toml", &"# a comment\n".repeat(100_000));
    let huge = session.take();
    assert!(
        matches!(
            huge,
            Err(NotRestored::Unread(Unread::TooLong { bytes: 1_200_000 }))
        ),
        "{huge:?}"
    );
    std::fs::remove_file(folder(&state).join("last.toml.bad"))
        .unwrap_or_else(|error| panic!("{error}"));
    std::fs::create_dir_all(folder(&state).join("last.toml"))
        .unwrap_or_else(|error| panic!("{error}"));
    let no_file = session.take();
    assert!(
        matches!(no_file, Err(NotRestored::NotAFile(_))),
        "{no_file:?}"
    );
}

#[test]
fn forgetting_removes_the_layout_and_forgetting_all_what_was_set_aside_too() {
    let state = Scratch::for_this_test(&[]);
    let session = claimed(&state);
    session
        .save(&three_tabs())
        .unwrap_or_else(|error| panic!("{error}"));
    session.forget();
    assert_eq!(there(&state), ["owner.lock"]);
    let (_twice, said) = logged(|| session.forget());
    assert!(said.is_empty(), "nothing to remove is no error: {said:?}");
    for name in ["last.toml", "last.toml.loading", "last.toml.bad"] {
        put(&state, name, &text_of_three());
    }
    session.forget_all();
    assert_eq!(there(&state), ["owner.lock"]);
}

fn folder_with_something_in_it(state: &Scratch, name: &str) {
    let inside = folder(state).join(name).join("kept");
    std::fs::create_dir_all(&inside).unwrap_or_else(|error| panic!("{error}"));
}

// At no moment does no file hold the tabs: a kill between a removal and
// a write would leave none.
#[test]
fn flux_that_survived_puts_the_layout_it_took_back_under_its_name() {
    let state = Scratch::for_this_test(&[]);
    let session = claimed(&state);
    session
        .save(&three_tabs())
        .unwrap_or_else(|error| panic!("{error}"));
    let taken = session.take().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(taken, Some(three_tabs()));
    session.survived();
    assert_eq!(there(&state), ["last.toml", "owner.lock"]);
    let back = std::fs::read_to_string(folder(&state).join("last.toml"));
    assert_eq!(back.ok(), Some(text_of_three()));
    let (_twice, said) = logged(|| session.survived());
    assert_eq!(said, [], "with no mark there is nothing to do");
    let again = session.take().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(again, Some(three_tabs()));
}

#[test]
fn a_save_made_before_flux_survived_is_the_layout_and_the_mark_is_removed() {
    let state = Scratch::for_this_test(&[]);
    let session = claimed(&state);
    put(&state, "last.toml", &text_of_three());
    let _taken = session.take().unwrap_or_else(|error| panic!("{error}"));
    let newer = one_tab(pane(HOME));
    session
        .save(&newer)
        .unwrap_or_else(|error| panic!("{error}"));
    session.survived();
    assert_eq!(there(&state), ["last.toml", "owner.lock"]);
    let kept = std::fs::read_to_string(folder(&state).join("last.toml"));
    assert_eq!(kept.ok(), to_text(&newer).ok());
}

// A folder moved aside to be loaded could not be removed again as a file
// is, and every start after would meet it as a layout Flux died loading.
#[test]
fn a_folder_under_the_layouts_name_is_set_aside_over_an_older_one_and_is_met_once() {
    let state = Scratch::for_this_test(&[]);
    let session = claimed(&state);
    folder_with_something_in_it(&state, "last.toml");
    put(&state, "last.toml.bad", "an older one");
    let taken = session.take();
    assert!(matches!(taken, Err(NotRestored::NotAFile(_))), "{taken:?}");
    assert_eq!(there(&state), ["last.toml.bad", "owner.lock"]);
    assert!(folder(&state).join("last.toml.bad").join("kept").is_dir());
    assert!(matches!(session.take(), Ok(None)), "the next start is new");
    session
        .save(&three_tabs())
        .unwrap_or_else(|error| panic!("{error}"));
    let saved = session.take().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(saved, Some(three_tabs()));
}

// Not a mark Flux made: it holds something, and so does what is in the
// way of setting it aside. Neither is Flux's to empty.
#[test]
fn a_mark_that_can_be_neither_moved_nor_removed_costs_no_layout_this_run_saves() {
    let state = Scratch::for_this_test(&[]);
    let session = claimed(&state);
    put(&state, "last.toml", &text_of_three());
    folder_with_something_in_it(&state, "last.toml.loading");
    folder_with_something_in_it(&state, "last.toml.bad");
    let (taken, said) = logged(|| session.take());
    let in_the_way = taken.expect_err("no layout");
    assert!(
        matches!(in_the_way, NotRestored::InTheWay(_)),
        "{in_the_way:?}"
    );
    assert!(
        in_the_way
            .to_string()
            .ends_with("last.toml.loading is in the way, and could not be moved or removed"),
        "{in_the_way}"
    );
    assert!(
        !at(&said, Level::Error).is_empty(),
        "the log says what stays"
    );
    assert_eq!(
        there(&state),
        [
            "last.toml",
            "last.toml.bad",
            "last.toml.loading",
            "owner.lock"
        ]
    );
    let kept = std::fs::read_to_string(folder(&state).join("last.toml"));
    assert_eq!(kept.ok(), Some(text_of_three()));
}
