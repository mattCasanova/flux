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
