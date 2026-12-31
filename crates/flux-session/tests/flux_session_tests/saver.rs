use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use flux_mux::Layout;
use flux_session::{NotSaved, Saver, Session, to_text};
use flux_testdir::Scratch;

use crate::given::{HOME, one_tab, pane, three_tabs};

// Long past any save here, and only waited out by a test that fails.
const LONG: Duration = Duration::from_secs(20);

fn last(state: &Scratch) -> PathBuf {
    state.path().join("session").join("last.toml")
}

fn on_disk(state: &Scratch) -> Option<String> {
    std::fs::read_to_string(last(state)).ok()
}

fn started(state: &Scratch) -> (Saver, Receiver<Result<(), NotSaved>>) {
    let session = Session::claim(state.path(), &state.path().join("session"))
        .unwrap_or_else(|error| panic!("{error}"))
        .unwrap_or_else(|| panic!("no other holds it"));
    let (told, reports) = channel();
    let saver = Saver::start(session, move |saved| {
        // A test that has stopped listening has made its point.
        let _gone = told.send(saved);
    })
    .unwrap_or_else(|error| panic!("{error}"));
    (saver, reports)
}

#[test]
fn a_layout_handed_over_is_on_disk_when_the_report_comes() {
    let state = Scratch::for_this_test(&[]);
    let (saver, reports) = started(&state);
    assert!(saver.save(three_tabs()));
    let report = reports
        .recv_timeout(LONG)
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(report.is_ok(), "{report:?}");
    assert_eq!(on_disk(&state), to_text(&three_tabs()).ok());
}

#[test]
fn the_last_of_many_is_what_is_on_disk_once_the_saver_is_gone() {
    let state = Scratch::for_this_test(&[]);
    let (saver, _reports) = started(&state);
    for _ in 0_u8..50 {
        assert!(saver.save(three_tabs()));
        assert!(saver.save(one_tab(pane(HOME))));
    }
    drop(saver);
    assert_eq!(on_disk(&state), to_text(&one_tab(pane(HOME))).ok());
}

#[test]
fn the_claim_is_given_up_only_when_the_saver_is_gone() {
    let state = Scratch::for_this_test(&[]);
    let folder = state.path().join("session");
    let (saver, _reports) = started(&state);
    let claim = || Session::claim(state.path(), &folder).unwrap_or_else(|error| panic!("{error}"));
    assert!(claim().is_none(), "the saver's thread holds it");
    drop(saver);
    assert!(claim().is_some());
}

#[test]
fn forgetting_after_a_save_leaves_no_layout() {
    let state = Scratch::for_this_test(&[]);
    let (saver, _reports) = started(&state);
    assert!(saver.save(three_tabs()));
    assert!(saver.forget());
    drop(saver);
    assert_eq!(on_disk(&state), None);
}

#[test]
fn word_that_flux_survived_removes_the_mark_and_keeps_the_save_beside_it() {
    let state = Scratch::for_this_test(&[]);
    let loading = state.path().join("session").join("last.toml.loading");
    let (saver, _reports) = started(&state);
    std::fs::write(&loading, "a layout").unwrap_or_else(|error| panic!("{error}"));
    assert!(saver.save(three_tabs()));
    assert!(saver.survived());
    drop(saver);
    assert!(!loading.exists());
    assert_eq!(on_disk(&state), to_text(&three_tabs()).ok());
}

#[test]
fn a_layout_that_cannot_be_written_is_reported_and_the_one_on_disk_stays() {
    let state = Scratch::for_this_test(&[]);
    let (saver, reports) = started(&state);
    assert!(saver.save(three_tabs()));
    let first = reports
        .recv_timeout(LONG)
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(first.is_ok(), "{first:?}");
    assert!(!saver.unsaved());
    let no_tabs = Layout {
        current: 0,
        tabs: Vec::new(),
    };
    assert!(saver.save(no_tabs));
    let second = reports
        .recv_timeout(LONG)
        .unwrap_or_else(|error| panic!("{error}"));
    let refused = second.expect_err("no tabs");
    assert_eq!(refused.to_string(), "the layout could not be written down");
    assert_eq!(on_disk(&state), to_text(&three_tabs()).ok());
    assert!(saver.unsaved(), "for whoever handed it over to try again");
    assert!(!saver.unsaved(), "said once");
}
