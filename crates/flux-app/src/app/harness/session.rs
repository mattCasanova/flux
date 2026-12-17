//! The last session: saved as you go, brought back at launch, and
//! kept safe from crashes and other fluxes.

use crate::keys::Action;

use super::scratch::Scratch;
use super::shells::Refuse;
use super::test_app::TestApp;

impl TestApp {
    /// A Flux started with its session kept in `scratch`, up to and
    /// including its first frame: the call `initialize` makes once
    /// the renderer stands, then what a drawn frame does.
    pub(super) fn launch(scratch: &Scratch) -> Option<Self> {
        let mut t = Self::launch_undrawn(scratch)?;
        t.app.term.confirm_restore();
        Some(t)
    }

    /// As [`Self::launch`], stopping before the first frame.
    fn launch_undrawn(scratch: &Scratch) -> Option<Self> {
        let mut t = Self::bare()?;
        t.app.open_session(scratch.dir(), (80, 24)).unwrap();
        Some(t)
    }

    /// Let a second pass with nothing happening: a pending save of
    /// the session comes due and is written.
    pub(super) fn settle(&mut self) {
        let later = self.app.now() + crate::app::session::SAVE_DELAY;
        self.app.run_timers(later);
        assert!(self.app.term.session_save_due.is_none());
    }

    /// Quit: what the event loop's `exiting` does.
    pub(super) fn quit(mut self) {
        self.app.close_session();
    }

    /// Die without a goodbye. Nothing is saved; the kernel drops the
    /// lock, as it does for a killed process.
    pub(super) fn crash(self) {
        drop(self);
    }

    fn started(&self) -> Vec<Option<std::path::PathBuf>> {
        let count = self.shells.lock().unwrap().len();
        (0..count).map(|shell| self.started_in(shell)).collect()
    }
}

/// Three tabs, the middle one split and on screen, with a shell in
/// each of `a`, `b`, `c`, `c`.
fn busy_session(scratch: &Scratch) -> Option<(TestApp, [std::path::PathBuf; 3])> {
    let folders = [
        scratch.folder("a"),
        scratch.folder("b"),
        scratch.folder("c"),
    ];
    let [a, b, c] = &folders;
    let mut t = TestApp::launch(scratch)?;
    t.cd(0, a);
    t.act(Action::NewTab);
    t.cd(1, b);
    t.act(Action::SplitRight);
    t.cd(2, c);
    t.act(Action::NewTab);
    t.cd(3, c);
    t.act(Action::PrevTab);
    t.settle();
    Some((t, folders))
}

/// Quit with tabs and a split open; launch again; the same tabs and
/// splits are there, each shell started in the folder the old one
/// was in.
#[test]
fn the_last_session_comes_back_at_launch() {
    let scratch = Scratch::new("round-trip");
    let Some((t, [a, b, c])) = busy_session(&scratch) else {
        return;
    };
    let saved = t.app.term.mux.layout().unwrap();
    t.quit();
    assert!(scratch.has("last.toml"));

    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!((again.tabs(), again.current_tab()), (3, 1));
    assert_eq!(again.panes(), 2, "the split is back");
    assert_eq!(
        again.started(),
        [Some(a), Some(b), Some(c.clone()), Some(c)]
    );
    assert!(!again.notice(), "nothing to report");
    assert!(!scratch.has("last.toml.loading"), "loaded and done with");
    assert!(!scratch.has("last.toml.bad"));
    // The pane on screen has a real size and its shell was told it.
    assert!(again.focus_width() > 100.0);
    assert!(again.resize_count(2) > 0);
    // Before any new shell has said where it is, the picture is
    // already the one that was saved, folders and all.
    assert_eq!(again.app.term.mux.layout().unwrap(), saved);
}

/// The layout is saved as the tabs change and as shells change
/// folder, so a Flux that dies with no goodbye comes back as it was,
/// in the right folders, time after time.
#[test]
fn a_crash_does_not_cost_the_session_or_its_folders() {
    let scratch = Scratch::new("crash");
    let Some((mut t, [a, b, c])) = busy_session(&scratch) else {
        return;
    };
    // A `cd` and nothing else: no tab is touched afterwards.
    let moved_to = scratch.folder("d");
    t.cd(2, &moved_to);
    t.settle();
    t.crash();

    let again = TestApp::launch(&scratch).unwrap();
    assert!(
        again.app.term.session.is_some(),
        "the dead owner's claim is free"
    );
    assert_eq!((again.tabs(), again.current_tab()), (3, 1));
    let folders = [Some(a), Some(b), Some(moved_to), Some(c)];
    assert_eq!(again.started(), folders);
    // It dies again at once, before a single shell has reported.
    again.crash();
    assert_eq!(TestApp::launch(&scratch).unwrap().started(), folders);
}

/// A lock file left on disk by a Flux that is gone does not stand in
/// the way: only a live holder counts.
#[test]
fn a_lock_file_left_behind_is_no_claim() {
    let scratch = Scratch::new("stale-lock");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.crash();
    assert!(scratch.has("owner.lock"), "the file outlives its owner");

    let again = TestApp::launch(&scratch).unwrap();
    assert!(again.app.term.session.is_some());
    assert_eq!(again.tabs(), 3);
    assert!(!again.notice());
}

/// Closing the last tab ends the session: nothing is left to restore.
#[test]
fn closing_everything_leaves_no_session_behind() {
    let scratch = Scratch::new("empty");
    let Some(mut t) = TestApp::launch(&scratch) else {
        return;
    };
    t.act(Action::NewTab);
    assert!(scratch.has("last.toml"));
    t.act(Action::CloseTab);
    t.act(Action::CloseTab);
    assert_eq!(t.app.term.mux.tabs.len(), 0);
    t.quit();
    assert!(!scratch.has("last.toml"));

    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!(again.tabs(), 1, "a plain first tab");
    assert!(!again.notice());
}

/// Closing a tab that is not on screen is saved too.
#[test]
fn closing_a_background_tab_is_saved() {
    let scratch = Scratch::new("background");
    let Some((mut t, _)) = busy_session(&scratch) else {
        return;
    };
    let (x, y) = t.sidebar_close(2);
    t.click(x, y);
    assert_eq!(t.tabs(), 2);
    t.settle();
    t.crash();
    assert_eq!(TestApp::launch(&scratch).unwrap().tabs(), 2);
}

/// A second Flux started beside the first says it keeps no session,
/// opens no copy of the first one's tabs, and never touches the
/// saved layout: not while the first runs, not after it has quit,
/// and not when its own last tab closes.
#[test]
fn a_second_flux_never_touches_the_firsts_session() {
    let scratch = Scratch::new("second");
    let Some((first, _)) = busy_session(&scratch) else {
        return;
    };

    let mut second = TestApp::launch(&scratch).unwrap();
    second.stop_clock();
    assert!(second.app.term.session.is_none(), "the first one owns it");
    assert_eq!(second.tabs(), 1, "a plain tab, not a copy of the first");
    assert_eq!(
        second.notice_text(),
        "another Flux is running — this window's tabs will not be kept"
    );
    second.act(Action::NewTab);
    second.settle();

    first.quit();
    let saved = scratch.saved();
    // The session is free now, and the second still leaves it be.
    second.act(Action::NewTab);
    second.settle();
    assert!(second.app.term.session.is_none());
    assert_eq!(scratch.saved(), saved);
    for _ in 0..3 {
        second.act(Action::CloseTab);
    }
    assert_eq!(second.app.term.mux.tabs.len(), 0);
    second.quit();
    assert_eq!(scratch.saved(), saved);

    assert_eq!(
        TestApp::launch(&scratch).unwrap().tabs(),
        3,
        "the first's tabs"
    );
}

/// A change is written within a second, not at once: a program that
/// reports a new folder in a loop cannot make Flux flush the disk
/// without pause.
#[test]
fn saves_wait_a_moment_and_ride_together() {
    let scratch = Scratch::new("delay");
    let Some((mut t, [a, b, _])) = busy_session(&scratch) else {
        return;
    };
    let saved = scratch.saved();
    let now = t.app.now();
    for _ in 0..50 {
        t.cd(1, &a);
        t.cd(1, &b);
    }
    t.cd(1, &a);
    assert_eq!(scratch.saved(), saved, "nothing written yet");
    let due = t.app.term.session_save_due.expect("a save is pending");
    assert!(due <= t.app.now() + crate::app::session::SAVE_DELAY);
    // The loop is told to wake for it, and not before.
    assert_eq!(t.app.run_timers(now), Some(due));
    assert_eq!(scratch.saved(), saved);

    assert_eq!(t.app.run_timers(due), None);
    assert_ne!(scratch.saved(), saved, "written once it was due");
}

/// `[session] restore = false`: nothing is restored, and nothing is
/// kept on disk to come back months later.
#[test]
fn restore_can_be_switched_off() {
    let scratch = Scratch::new("off");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.quit();
    std::fs::write(scratch.dir().join("last.toml.bad"), "old").unwrap();

    let mut off = TestApp::bare().unwrap();
    off.app.prefs.config.session.restore = false;
    off.app.open_session(scratch.dir(), (80, 24)).unwrap();
    assert_eq!(off.tabs(), 1, "a plain first tab");
    assert!(!scratch.has("last.toml"), "the old layout is not kept");
    assert!(!scratch.has("last.toml.bad"), "nor an older bad one");
    off.act(Action::NewTab);
    off.quit();
    assert!(!scratch.has("last.toml"));
}

/// A file that is not a layout: say so, start fresh, and keep the
/// file aside for a look.
#[test]
fn a_broken_session_file_is_reported_and_set_aside() {
    let scratch = Scratch::new("broken");
    std::fs::write(scratch.file(), "version = 1\ncurrent_tab = 7\ntabs = []\n").unwrap();
    let Some(t) = TestApp::launch(&scratch) else {
        return;
    };
    assert_eq!(t.tabs(), 1, "a plain first tab");
    assert_eq!(
        t.notice_text(),
        "last session not restored (kept as last.toml.bad): the layout has no tabs"
    );
    assert!(scratch.has("last.toml.bad"));
    assert!(!scratch.has("last.toml.loading"));
    // The plain tab is the session now.
    assert!(scratch.has("last.toml"));
}

/// A layout Flux died loading, before it had drawn a frame with it,
/// is not tried a second time. One it did draw is.
#[test]
fn a_layout_flux_died_loading_is_met_only_once() {
    let scratch = Scratch::new("loading");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.quit();

    // Restored, shells started, layout saved again; then it dies
    // before the first frame.
    let dying = TestApp::launch_undrawn(&scratch).unwrap();
    assert_eq!(dying.tabs(), 3);
    assert!(scratch.has("last.toml.loading"), "the mark is still up");
    dying.crash();

    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!(again.tabs(), 1, "not tried again");
    assert_eq!(
        again.notice_text(),
        "last session not restored (kept as last.toml.bad): \
         Flux stopped while loading it last time"
    );
    assert!(scratch.has("last.toml.bad"));
    assert!(!scratch.has("last.toml.loading"));
    again.crash();
    assert_eq!(TestApp::launch(&scratch).unwrap().tabs(), 1);
}

/// A clean quit proves Flux survived the tabs it restored, drawn
/// frame or not: the mark comes down and the session comes back.
#[test]
fn a_clean_quit_before_the_first_frame_keeps_the_session() {
    let scratch = Scratch::new("undrawn-quit");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.quit();

    let undrawn = TestApp::launch_undrawn(&scratch).unwrap();
    assert!(scratch.has("last.toml.loading"));
    undrawn.quit();
    assert!(!scratch.has("last.toml.loading"));

    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!(again.tabs(), 3);
    assert!(!again.notice());
}

/// A folder deleted since the save, and one that refuses the shell,
/// each cost that pane its folder, not the session.
#[test]
fn folders_that_cannot_be_used_do_not_cost_the_session() {
    let scratch = Scratch::new("gone");
    let Some((t, [a, b, c])) = busy_session(&scratch) else {
        return;
    };
    t.quit();
    std::fs::remove_dir_all(&a).unwrap();

    let mut again = TestApp::bare().unwrap();
    *again.refuse.lock().unwrap() = Refuse::Folder(b);
    again.app.open_session(scratch.dir(), (80, 24)).unwrap();
    assert_eq!(again.tabs(), 3);
    assert_eq!(again.started(), [None, None, Some(c.clone()), Some(c)]);
    assert_eq!(
        again.notice_text(),
        "session restored — 2 folders could not be used; those panes opened in the default folder"
    );
}

/// If no shell will start, the session is not half-restored: the
/// failure is reported, and the layout is kept aside, not lost.
#[test]
fn a_restore_that_cannot_start_its_shells_is_reported() {
    let scratch = Scratch::new("refused");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.quit();

    let mut again = TestApp::bare().unwrap();
    *again.refuse.lock().unwrap() = Refuse::Everything;
    let opened = again.app.open_session(scratch.dir(), (80, 24));
    assert!(opened.is_err(), "not even a plain tab could open");
    assert_eq!(again.app.term.mux.tabs.len(), 0);
    again.app.refresh_notice();
    assert_eq!(
        again.notice_text(),
        "last session not restored (kept as last.toml.bad): no shells today"
    );
    // What `exiting` does after a failed launch.
    again.quit();
    assert!(
        scratch.has("last.toml.bad"),
        "the layout is kept for a look"
    );
}

/// A Flux that never got as far as opening a session (its window or
/// renderer failed) leaves the saved one exactly as it was.
#[test]
fn a_launch_that_fails_early_leaves_the_session_alone() {
    let scratch = Scratch::new("early");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.quit();
    let saved = scratch.saved();

    let failed = TestApp::bare().unwrap();
    failed.quit();
    assert_eq!(scratch.saved(), saved);
}

/// A save that fails says so once, and leaves the last good layout
/// where it was.
#[test]
fn a_failed_save_is_said_once_and_keeps_the_last_good_layout() {
    let scratch = Scratch::new("save-fails");
    let Some((mut t, _)) = busy_session(&scratch) else {
        return;
    };
    t.stop_clock();
    let saved = scratch.saved();
    // A folder where the partial file must go: the write fails.
    std::fs::create_dir(scratch.dir().join("last.toml.partial")).unwrap();

    t.act(Action::NewTab);
    t.settle();
    assert_eq!(t.notice_text(), "could not save the session — see the log");
    assert_eq!(scratch.saved(), saved);
    t.app.notices.drop_passing();
    t.app.refresh_notice();
    t.act(Action::NewTab);
    t.settle();
    assert!(!t.notice(), "said once, not at every change");

    // Saving works again: the layout catches up.
    std::fs::remove_dir(scratch.dir().join("last.toml.partial")).unwrap();
    t.act(Action::NewTab);
    t.settle();
    assert_ne!(scratch.saved(), saved);
}
