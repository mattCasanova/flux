use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use flux_mux::Layout;
use flux_session::{NotSaved, NotStarted, Saver, Session};

use crate::constants::SESSION_FOLDER;
use crate::inbox::Messenger;
use crate::kept_tabs::{KeptTabs, TabsNews};
use crate::news::News;

// What a start found of the tabs Flux closed with.
#[derive(Debug)]
pub(crate) struct SessionFound {
    // None where this Flux keeps none: another Flux holds the session, or
    // its folder cannot be used.
    session: Option<Session>,
    // The tabs to open with, where there are any to come back to.
    pub(crate) tabs: Option<Layout>,
    // What a person is to be told of it, which the log has already.
    said: Option<TabsNews>,
}

impl SessionFound {
    const fn none(said: Option<TabsNews>) -> Self {
        Self {
            session: None,
            tabs: None,
            said,
        }
    }

    // The tabs are saved from here on by a thread of their own, which
    // tells the engine of a save that failed. So is what the start found
    // amiss told, to be said in the window that is then open.
    pub(crate) fn kept(self, messenger: &Messenger) -> KeptTabs {
        if let Some(said) = self.said {
            messenger.tell(News::Tabs(said));
        }
        let restored = self.tabs.is_some();
        let Some(session) = self.session else {
            return KeptTabs::none();
        };
        let (failing, its_own) = (AtomicBool::new(false), messenger.clone());
        let messenger = messenger.clone();
        let report = move |saved: Result<(), NotSaved>| {
            if let Some(news) = said_of(&failing, saved) {
                messenger.tell(News::Tabs(news));
            }
        };
        match Saver::start(session, report) {
            Ok(saver) => KeptTabs::new(Box::new(saver), restored),
            Err(not_started) => {
                not_kept(&not_started, &its_own);
                KeptTabs::none()
            }
        }
    }
}

// The thread that saves did not start, so this Flux keeps none, and
// says so. The tabs it took go back under their name first: left aside,
// the next start would take them for tabs Flux died loading.
fn not_kept(not_started: &NotStarted, messenger: &Messenger) {
    log::error!(
        "the tabs will not be kept: {}",
        flux_log::chain(not_started)
    );
    if let Some(session) = &not_started.session {
        session.survived();
    }
    messenger.tell(News::Tabs(TabsNews::NotSaved));
}

// The old Flux's: a save that fails is in the log each time, and said on
// screen once, until one works. The tabs last saved stay on disk: tabs a
// little old are better than none, as long as the person knows.
fn said_of(failing: &AtomicBool, saved: Result<(), NotSaved>) -> Option<TabsNews> {
    let Err(error) = saved else {
        failing.store(false, Ordering::Relaxed);
        return None;
    };
    log::error!("{}", flux_log::chain(&error));
    (!failing.swap(true, Ordering::Relaxed)).then_some(TabsNews::NotSaved)
}

// Asked once the window and the renderer stand, as the old Flux asked:
// taking the tabs moves their file aside until a frame is drawn of them,
// and a Flux that never opened must leave them as they were. `state` is
// Flux's state folder.
pub(crate) fn found(restore: bool, state: &Path) -> SessionFound {
    let session = match Session::claim(state, &state.join(SESSION_FOLDER)) {
        Ok(Some(session)) => session,
        Ok(None) => {
            if restore {
                log::info!("another Flux owns the saved session: this one keeps no tabs");
            }
            return SessionFound::none(restore.then_some(TabsNews::HeldByAnother));
        }
        Err(error) => {
            log::error!("the tabs will not be kept: {}", flux_log::chain(&error));
            return SessionFound::none(restore.then_some(TabsNews::NoFolder));
        }
    };
    if !restore {
        // Off: nothing that lists a person's folders is left on disk.
        // The session is held all the same: tabs are kept from the
        // moment the settings page turns it on.
        session.forget_all();
        return SessionFound {
            session: Some(session),
            tabs: None,
            said: None,
        };
    }
    let (tabs, said) = match session.take() {
        Ok(tabs) => (tabs, None),
        Err(error) => {
            log::error!("Flux opens one new tab: {}", flux_log::chain(&error));
            (None, Some(TabsNews::NotRestored))
        }
    };
    SessionFound {
        session: Some(session),
        tabs,
        said,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicBool;

    use flux_mux::{BadLayout, Layout, NodeLayout, TabLayout};
    use flux_session::{NotSaved, NotStarted, Session, Unwritten};
    use flux_testdir::Scratch;
    use flux_testlog::{at, logged};
    use log::Level;

    use super::{found, not_kept, said_of};
    use crate::constants::SESSION_FOLDER;
    use crate::inbox::Inbox;
    use crate::kept_tabs::TabsNews;
    use crate::news::News;
    use crate::wake::Wake;

    fn told(found: super::SessionFound) -> Vec<TabsNews> {
        let (inbox, messenger) = Inbox::new(Wake::new(|| {}));
        let _kept = found.kept(&messenger);
        let news = inbox.take().into_iter();
        news.map(|news| match news {
            News::Tabs(tabs) => tabs,
            other => panic!("told of {}", other.kind()),
        })
        .collect()
    }

    fn not_saved() -> Result<(), NotSaved> {
        Err(NotSaved::Unwritten(Unwritten::Bad(BadLayout::NoTabs)))
    }

    #[test]
    fn a_save_that_fails_is_in_the_log_each_time_and_said_once_until_one_works() {
        let failing = AtomicBool::new(false);
        let (said, lines) = logged(|| {
            [not_saved(), not_saved(), Ok(()), Ok(()), not_saved()]
                .map(|saved| said_of(&failing, saved))
        });
        let once = Some(TabsNews::NotSaved);
        assert_eq!(said, [once, None, None, None, once]);
        assert_eq!(
            at(&lines, Level::Error),
            ["the layout could not be written down: \
                 it holds tabs that could not be built again: it has no tabs"; 3]
        );
    }

    fn one_tab() -> Layout {
        Layout {
            current: 0,
            tabs: vec![TabLayout {
                focus: 0,
                root: NodeLayout::Pane {
                    folder: Some(PathBuf::from("/work")),
                },
            }],
        }
    }

    fn saved_in(state: &Path) {
        let session = Session::claim(state, &state.join(SESSION_FOLDER))
            .unwrap_or_else(|error| panic!("{error}"))
            .unwrap_or_else(|| panic!("no other holds it"));
        session
            .save(&one_tab())
            .unwrap_or_else(|error| panic!("{error}"));
    }

    fn there(state: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(state.join(SESSION_FOLDER))
            .unwrap_or_else(|error| panic!("{error}"))
            .map(|entry| entry.unwrap_or_else(|error| panic!("{error}")).file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_tabs_flux_closed_with_are_found_and_with_none_saved_none() {
        let state = Scratch::for_this_test(&[]);
        let new = found(true, state.path());
        assert_eq!(new.tabs, None);
        assert!(new.session.is_some(), "it is this Flux's to keep");
        drop(new);
        saved_in(state.path());
        let again = found(true, state.path());
        assert_eq!(again.tabs, Some(one_tab()));
        assert_eq!(there(state.path()), ["last.toml.loading", "owner.lock"]);
        assert_eq!(told(again), [], "nothing is amiss");
    }

    #[test]
    fn a_flux_beside_the_one_that_holds_the_session_keeps_none_and_takes_none() {
        let state = Scratch::for_this_test(&[]);
        saved_in(state.path());
        let first = found(true, state.path());
        let (second, said) = logged(|| found(true, state.path()));
        assert_eq!(second.tabs, None);
        assert!(second.session.is_none());
        assert_eq!(
            at(&said, Level::Info),
            ["another Flux owns the saved session: this one keeps no tabs"]
        );
        assert_eq!(first.tabs, Some(one_tab()));
        assert_eq!(told(second), [TabsNews::HeldByAnother]);
        let (quiet, lines) = logged(|| found(false, state.path()));
        assert_eq!(lines, [], "one that would keep none says nothing of it");
        assert_eq!(told(quiet), []);
    }

    #[test]
    fn with_restore_off_no_tabs_are_found_and_none_are_left_on_disk() {
        let state = Scratch::for_this_test(&[]);
        saved_in(state.path());
        let (off, said) = logged(|| found(false, state.path()));
        assert_eq!(off.tabs, None);
        assert!(off.session.is_some(), "held, for when it is turned on");
        assert_eq!(there(state.path()), ["owner.lock"]);
        assert_eq!(said, [], "it is what was asked for");
        assert_eq!(told(off), []);
    }

    #[test]
    fn tabs_that_cannot_be_read_are_set_aside_and_flux_keeps_the_new_ones() {
        let state = Scratch::for_this_test(&[]);
        saved_in(state.path());
        let last = state.path().join(SESSION_FOLDER).join("last.toml");
        std::fs::write(&last, "[[oops\n").unwrap_or_else(|error| panic!("{error}"));
        let (bad, said) = logged(|| found(true, state.path()));
        assert_eq!(bad.tabs, None);
        assert!(bad.session.is_some());
        assert_eq!(
            at(&said, Level::Error),
            [
                "Flux opens one new tab: the saved layout could not be used: it is not TOML, at line 1"
            ]
        );
        assert_eq!(there(state.path()), ["last.toml.bad", "owner.lock"]);
        assert_eq!(told(bad), [TabsNews::NotRestored]);
    }

    #[test]
    fn a_state_folder_that_cannot_be_used_costs_the_tabs_and_no_more() {
        let state = Scratch::for_this_test(&[]);
        let a_file = state.path().join("a-file");
        std::fs::write(&a_file, "").unwrap_or_else(|error| panic!("{error}"));
        let (none, said) = logged(|| found(true, &a_file));
        assert_eq!(none.tabs, None);
        assert!(none.session.is_none());
        let errors = at(&said, Level::Error);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].starts_with("the tabs will not be kept: "),
            "{errors:?}"
        );
        assert_eq!(told(none), [TabsNews::NoFolder]);
    }

    // Left aside, the next start would take them for tabs Flux died
    // loading, and set them aside for good.
    #[test]
    fn with_no_thread_to_save_them_the_tabs_taken_are_put_back_and_flux_says_it_keeps_none() {
        let state = Scratch::for_this_test(&[]);
        saved_in(state.path());
        let taken = found(true, state.path());
        assert_eq!(there(state.path()), ["last.toml.loading", "owner.lock"]);
        let not_started = NotStarted {
            session: taken.session,
            cause: std::io::Error::other("no more threads"),
        };
        let (inbox, messenger) = Inbox::new(Wake::new(|| {}));
        let ((), said) = logged(|| not_kept(&not_started, &messenger));
        assert_eq!(
            at(&said, Level::Error),
            [
                "the tabs will not be kept: the thread that saves the layout did not start: no more threads"
            ]
        );
        assert_eq!(there(state.path()), ["last.toml", "owner.lock"]);
        let news = inbox.take();
        assert!(
            matches!(news.as_slice(), [News::Tabs(TabsNews::NotSaved)]),
            "told of {} things",
            news.len()
        );
        drop(not_started);
        let next = found(true, state.path());
        assert_eq!(next.tabs, Some(one_tab()), "and the next start opens them");
    }
}
