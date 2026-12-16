//! The text area an accessibility client reads: nothing is built
//! before a client asks; after an edit, a program's output, a tab
//! switch or a focus change it is the pane in front's; and a flood of
//! output is read at most once in `OUTPUT_GAP`, its last state too;
//! and with `[accessibility] enabled = false` none of it.
//! No real adapter or window: the client is the handler the adapter
//! would call, and the loop's turn is `run_timers`.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use accesskit::{ActivationHandler, NodeId, Role};
use flux_testlog::{at, logged};
use winit::event::WindowEvent;
use winit::keyboard::NamedKey;

use crate::app::access::OUTPUT_GAP;
use crate::keys::Action;

use super::scratch::{SHIPPED_CONFIG, Scratch, shipped_config_with};
use super::test_app::{PROMPT, RUNNING, TestApp};

impl TestApp {
    /// An app at a prompt, its clock stopped, that a client has
    /// asked for the tree and been sent it.
    fn listened_to() -> Option<Self> {
        let mut t = Self::new()?;
        t.stop_clock();
        assert_eq!(t.client_asks(), 1);
        t.turn();
        Some(t)
    }

    /// A client asks for the tree, as the adapter does at its first
    /// look. The answer must be an empty text area with the focus.
    /// How many times the loop was woken for it.
    fn client_asks(&self) -> usize {
        let woken = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&woken);
        let wake = Arc::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
        });
        let first = self
            .app
            .access
            .activation(wake)
            .expect("accessibility is on as shipped")
            .request_initial_tree()
            .unwrap();
        let area = first.nodes.iter().find(|(id, _)| *id == first.focus);
        let area = &area.unwrap().1;
        assert_eq!(
            (area.role(), area.value()),
            (Role::MultilineTextInput, Some(""))
        );
        assert_ne!(first.focus, NodeId(0), "the focus is not the window");
        woken.load(Ordering::Relaxed)
    }

    /// One turn of the loop at the clock's now. When the timers ask
    /// to be woken next.
    fn turn(&mut self) -> Option<Instant> {
        let now = self.app.now();
        self.app.run_timers(now)
    }

    /// The text the client reads now.
    fn read(&self) -> String {
        self.app.access.value().unwrap()
    }
}

/// Until a client asks, no tree is built, whatever happens; once one
/// asks, the loop is woken and the text goes in that turn.
#[test]
fn nothing_is_built_before_a_client_asks() {
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    t.type_text("echo hi");
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.feed(1, b"output\r\n");
    t.act(Action::PrevTab);
    t.app.on_window_event(WindowEvent::Focused(true));
    t.app.clock_ahead += Duration::from_secs(1);
    t.turn();
    assert_eq!((t.app.access.trees(), t.app.access.value()), (0, None));

    assert_eq!(t.client_asks(), 1, "the loop is woken once");
    t.turn();
    assert_eq!(t.app.access.trees(), 1);
    assert_eq!(t.read(), "echo hi");
}

/// At the prompt the client reads the input box, edit by edit.
#[test]
fn the_input_box_is_read_after_an_edit() {
    let Some(mut t) = TestApp::listened_to() else {
        return;
    };
    assert_eq!(t.read(), "");
    t.type_text("say hello");
    t.turn();
    assert_eq!(t.read(), "say hello");
}

/// The caret counts characters: an emoji typed before it, two UTF-16
/// units, is one.
#[test]
fn an_emoji_typed_before_the_caret_counts_once() {
    let Some(mut t) = TestApp::listened_to() else {
        return;
    };
    t.type_text("😀ab");
    t.key(NamedKey::ArrowLeft);
    t.turn();
    assert_eq!(
        (t.read(), t.app.access.caret()),
        ("😀ab".into(), Some((0, 2)))
    );
}

/// When a program has the keys the client reads the screen, and
/// output it prints is read without a key pressed.
#[test]
fn a_programs_screen_is_read_after_its_output() {
    let Some(mut t) = TestApp::listened_to() else {
        return;
    };
    t.feed(0, RUNNING);
    t.turn();
    t.app.clock_ahead += OUTPUT_GAP;
    t.feed(0, b"\r\nWelcome\r\n> dictated words");
    t.turn();
    let read = t.read();
    assert!(
        read.starts_with("$\nWelcome\n> dictated words\n"),
        "{read:?}"
    );
    assert_eq!(read.trim_end(), "$\nWelcome\n> dictated words");
}

/// After a tab switch the client reads the tab in front.
#[test]
fn after_a_tab_switch_the_front_pane_is_read() {
    let Some(mut t) = TestApp::listened_to() else {
        return;
    };
    t.type_text("first");
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.type_text("second");
    t.turn();
    assert_eq!(t.read(), "second");
    t.act(Action::PrevTab);
    t.turn();
    assert_eq!(t.read(), "first");
}

/// The window coming back into focus has the text read again, even
/// where nothing else said it changed.
#[test]
fn a_window_focus_has_the_text_read_again() {
    let Some(mut t) = TestApp::listened_to() else {
        return;
    };
    t.app.term.input_mut().unwrap().insert_str("unseen");
    t.turn();
    assert_eq!(t.read(), "", "nothing said it changed");
    t.app.on_window_event(WindowEvent::Focused(true));
    t.turn();
    assert_eq!(t.read(), "unseen");
}

/// The same text is not sent twice, though something said it might
/// have changed; but a client that asks again is sent it again.
#[test]
fn the_same_text_is_sent_once_unless_the_client_asks_again() {
    let Some(mut t) = TestApp::listened_to() else {
        return;
    };
    t.type_text("abc");
    t.turn();
    let trees = t.app.access.trees();
    t.app.on_window_event(WindowEvent::Focused(true));
    t.turn();
    assert_eq!(
        t.app.access.trees(),
        trees,
        "the same text is not sent twice"
    );
    t.client_asks();
    t.turn();
    assert_eq!((t.app.access.trees(), t.read()), (trees + 1, "abc".into()));
}

/// Output that floods for 700 ms of the test clock is sent at
/// most once in each `OUTPUT_GAP`. What came after the last send is
/// held back, the loop is asked to wake when it is due, and it is
/// sent then. The window is covered, so that the sidebar's frames do
/// not wake the loop sooner.
#[test]
fn a_flood_is_sent_at_most_once_a_gap_and_its_last_state_is_sent() {
    let Some(mut t) = TestApp::listened_to() else {
        return;
    };
    t.feed(0, RUNNING);
    t.turn();
    t.app.on_window_event(WindowEvent::Occluded(true));
    let mut sent = Vec::new();
    for i in 0..100 {
        t.feed(0, format!("line {i}\r\n").as_bytes());
        t.app.clock_ahead += Duration::from_millis(7);
        let trees = t.app.access.trees();
        t.turn();
        if t.app.access.trees() > trees {
            sent.push(t.app.now());
        }
    }
    assert!(sent.len() >= 5, "sent {} times in 700 ms", sent.len());
    for pair in sent.windows(2) {
        assert!(
            pair[1] - pair[0] >= OUTPUT_GAP,
            "sent {:?} apart",
            pair[1] - pair[0]
        );
    }
    assert!(!t.read().contains("line 99"), "the last is held back");
    let due = *sent.last().unwrap() + OUTPUT_GAP;
    assert_eq!(t.turn(), Some(due), "the loop wakes when it is due");
    t.app.clock_ahead += due - t.app.now();
    t.turn();
    assert!(t.read().contains("line 99\n"), "{:?}", t.read());
}

/// With `[accessibility] enabled = false` there is nothing for an
/// adapter to answer a client with, so none is made, and whatever
/// happens no tree is built. As shipped it is on.
#[test]
fn with_accessibility_off_nothing_is_attached_or_built() {
    let Some(on) = TestApp::bare() else { return };
    assert!(on.app.access.enabled());
    let Some(mut t) = TestApp::bare_with(|config| config.accessibility.enabled = false) else {
        return;
    };
    assert!(!t.app.access.enabled());
    t.app.new_tab();
    t.feed(0, PROMPT);
    t.stop_clock();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    assert!(
        t.app.access.activation(wake).is_none(),
        "no client can be answered"
    );
    t.type_text("echo hi");
    t.feed(0, RUNNING);
    t.feed(0, b"output\r\n");
    t.app.on_window_event(WindowEvent::Focused(true));
    t.app.clock_ahead += Duration::from_secs(1);
    t.turn();
    assert_eq!((t.app.access.trees(), t.app.access.value()), (0, None));
}

/// Turned off in a config saved while Flux runs, it stays on until
/// the next launch, and the log and the notice say so; turned back,
/// the log says it is as this run has it.
#[test]
fn turning_accessibility_off_waits_for_the_next_launch_and_says_so() {
    let scratch = Scratch::new("access-off");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let on = "Flux you start.\nenabled = true";
    let off = shipped_config_with(on, &on.replace("true", "false"));
    std::fs::write(scratch.dir().join("config.toml"), off).unwrap();
    let ((), log) = logged(|| t.look());
    assert!(
        t.app.prefs.config.accessibility.enabled,
        "not until the next launch"
    );
    assert!(t.app.access.enabled());
    assert_eq!(
        at(&log, log::Level::Info),
        [
            "config: [accessibility] enabled = false takes effect at the next launch; this run keeps enabled = true"
        ]
    );
    assert_eq!(
        t.notice_text(),
        "config saved — some changes take effect at the next launch"
    );

    std::fs::write(scratch.dir().join("config.toml"), SHIPPED_CONFIG).unwrap();
    let ((), log) = logged(|| t.look());
    assert_eq!(
        at(&log, log::Level::Info),
        ["config: [accessibility] enabled = true again, as this run has it"]
    );
}
