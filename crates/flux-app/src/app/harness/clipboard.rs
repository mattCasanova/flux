//! A program's requests of the clipboard (OSC 52): what is written,
//! what is refused, and what the log says of each. The clipboard
//! here is the test's own, which keeps every text put on it.

use flux_terminal::clipboard::MOST_BYTES;
use flux_testlog::logged;
use log::Level;

use super::scratch::{SHIPPED_CONFIG, Scratch};
use super::test_app::{PROMPT, TestApp};
use crate::keys::Action;
use crate::settings::{Change, Setting, Value};

/// `OSC 52 ; c ; body BEL`: put `body`, text in base64, on the
/// clipboard.
pub(super) fn osc52(body: &str) -> Vec<u8> {
    format!("\x1b]52;c;{body}\x07").into_bytes()
}

/// What the log says of the clipboard at info or louder, each line
/// with its level.
pub(super) fn said(log: &[(Level, String)]) -> Vec<(Level, String)> {
    log.iter()
        .filter(|(level, line)| *level <= Level::Info && line.contains("clipboard"))
        .cloned()
        .collect()
}

impl TestApp {
    /// An app with one tab at a prompt, whose config lets programs
    /// write the clipboard or not.
    fn with_clipboard_writes(allowed: bool) -> Option<Self> {
        let mut t = Self::bare_with(|config| config.terminal.osc52_write = allowed)?;
        t.app.new_tab();
        t.feed(0, PROMPT);
        Some(t)
    }

    pub(super) fn focused_pane_id(&self) -> u64 {
        self.app.term.mux.focused_pane().unwrap().id
    }
}

/// A write is carried out, to the clipboard or to a selection, ended
/// by a bell or by `ESC \`; the log has its size at info and never
/// its text.
#[test]
fn a_program_puts_text_on_the_clipboard_and_the_log_has_its_size_not_its_text() {
    let Some(mut t) = TestApp::new() else { return };
    assert!(t.app.prefs.config.terminal.osc52_write, "on as shipped");
    let id = t.focused_pane_id();
    let sent = t.written(0);
    let ((), log) = logged(|| {
        t.feed(0, &osc52("c2VjcmV0"));
        // (A window of time later: one just behind the first would
        // wait. See `clipboard_flood.rs`.)
        t.app.clock_ahead += flux_mux::CLIPBOARD_WINDOW;
        t.feed(0, b"\x1b]52;p;w6k=\x1b\\");
    });
    assert_eq!(t.copied(), ["secret", "é"]);
    let put = |bytes| {
        let line = format!("pane {id}: a program put {bytes} bytes on the clipboard (OSC 52)");
        (Level::Info, line)
    };
    assert_eq!(said(&log), [put(6), put(2)]);
    assert!(
        log.iter().all(|(_, line)| !line.contains("secret")),
        "{log:?}"
    );
    assert_eq!(t.written(0), sent, "nothing is said to the program");
}

/// What the log adds to the `count`th refusal of a kind in a pane.
fn counted(count: u64) -> String {
    format!("Refusal {count} of this kind in the pane; the first and every 1000th are logged")
}

/// With `[terminal] osc52_write = false` every write is refused,
/// readable or not, and the log says so once for each pane.
#[test]
fn with_writes_off_a_program_is_refused_and_the_log_says_so_once_a_pane() {
    let Some(mut t) = TestApp::with_clipboard_writes(false) else {
        return;
    };
    let refused = |id: u64| {
        let line = format!(
            "pane {id}: a program asked to write the clipboard (OSC 52) and was refused: `[terminal] osc52_write` is off. {}",
            counted(1)
        );
        (Level::Info, line)
    };
    let first = t.focused_pane_id();
    let ((), log) = logged(|| {
        t.feed(0, &osc52("c2VjcmV0"));
        t.feed(0, &osc52("c2VjcmV0"));
        t.feed(0, &osc52("not base64"));
        t.feed(0, &osc52("not base64"));
    });
    // A request that cannot be read is a fault in the program
    // whatever the setting: it has its own warning, once.
    let unreadable = (
        Level::Warn,
        format!(
            "pane {first}: a program asked to write the clipboard (OSC 52) and was refused: its text is not base64. {}",
            counted(1)
        ),
    );
    assert_eq!(said(&log), [refused(first), unreadable]);

    t.act(Action::NewTab);
    let second = t.focused_pane_id();
    assert_ne!(first, second);
    let ((), log) = logged(|| {
        t.feed(1, &osc52("c2VjcmV0"));
        t.feed(1, &osc52("c2VjcmV0"));
        t.feed(0, &osc52("c2VjcmV0"));
    });
    assert_eq!(said(&log), [refused(second)]);
    assert_eq!(t.copied(), [""; 0]);
}

/// The setting is taken as it changes, with no restart: switched on
/// the settings page (and written to the config file), and saved in
/// the config file by hand.
#[test]
fn the_setting_is_taken_at_once_from_the_settings_page_and_from_a_saved_config() {
    let scratch = Scratch::new("osc52");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let config = scratch.dir().join("config.toml");
    t.feed(0, &osc52("b25l"));
    t.app.apply_setting(&Change {
        setting: Setting::ClipboardWrite,
        value: Value::Bool(false),
    });
    let saved = std::fs::read_to_string(&config).unwrap();
    assert!(saved.contains("osc52_write = false"), "{saved}");
    t.feed(0, &osc52("dHdv"));
    assert_eq!(t.copied(), ["one"]);

    std::fs::write(&config, SHIPPED_CONFIG).unwrap();
    t.look();
    assert_eq!(t.notice_text(), "config applied");
    t.app.clock_ahead += flux_mux::CLIPBOARD_WINDOW;
    t.feed(0, &osc52("dGhyZWU="));
    assert_eq!(t.copied(), ["one", "three"]);
}

/// A read is refused whatever the setting: the log says so, nothing
/// is sent back to the program, and the clipboard is as it was.
#[test]
fn a_read_is_refused_whatever_the_setting_and_nothing_is_sent_back() {
    for allowed in [true, false] {
        let Some(mut t) = TestApp::with_clipboard_writes(allowed) else {
            return;
        };
        t.app.desktop.set_clipboard_text("mine".into());
        let id = t.focused_pane_id();
        let sent = t.written(0);
        let ((), log) = logged(|| {
            t.feed(0, &osc52("?"));
            t.feed(0, b"\x1b]52;s;?\x1b\\");
        });
        let refused = (
            Level::Info,
            format!(
                "pane {id}: a program asked to read the clipboard (OSC 52) and was refused: Flux hands the clipboard to no program. {}",
                counted(1)
            ),
        );
        assert_eq!(said(&log), [refused], "{allowed}");
        assert_eq!(t.written(0), sent, "{allowed}");
        assert_eq!(t.copied(), ["mine"], "{allowed}");
        assert!(
            log.iter().all(|(_, line)| !line.contains("mine")),
            "{log:?}"
        );
    }
}

/// The most text a write may carry is taken; one byte more is
/// refused, and so is text that is not base64 or not UTF-8. Each
/// refusal is a warning that says why.
#[test]
fn text_over_the_cap_or_unreadable_is_refused_with_a_warning() {
    let Some(mut t) = TestApp::new() else { return };
    let id = t.focused_pane_id();
    let request = |bytes: usize| {
        let tail = ["", "QQ==", "QUE="][bytes % 3];
        osc52(&format!("{}{tail}", "QUFB".repeat(bytes / 3)))
    };
    let ((), log) = logged(|| {
        t.feed(0, &request(MOST_BYTES));
        t.feed(0, &request(MOST_BYTES + 1));
        t.feed(0, &osc52("not base64"));
        t.feed(0, &osc52("/w=="));
        t.feed(0, b"\x1b]52;q;QQ==\x07");
    });
    let copied = t.copied();
    assert_eq!(copied.len(), 1, "only the first was taken");
    assert!(copied[0] == "A".repeat(MOST_BYTES), "not the text sent");
    let refused = |why: &str| {
        let line = format!(
            "pane {id}: a program asked to write the clipboard (OSC 52) and was refused: {why}. {}",
            counted(1)
        );
        (Level::Warn, line)
    };
    assert_eq!(
        said(&log),
        [
            (
                Level::Info,
                format!("pane {id}: a program put 1048576 bytes on the clipboard (OSC 52)")
            ),
            (
                Level::Warn,
                format!(
                    "pane {id}: a program asked to put 1048577 bytes on the clipboard (OSC 52) and was refused: the most is 1048576. {}",
                    counted(1)
                )
            ),
            // The first that could not be read is said, with its
            // reason; the two after it are counted.
            refused("its text is not base64"),
        ]
    );
}

/// A program that asks ten thousand times in one batch of output
/// costs one write to the clipboard and a line or two of log, not
/// ten thousand of each: the last write is the one carried out, and
/// of the reads refused the first and each thousandth are said.
#[test]
fn ten_thousand_requests_in_one_batch_cost_one_write_and_a_few_lines() {
    let Some(mut t) = TestApp::new() else { return };
    let id = t.focused_pane_id();
    let mut writes = osc52("Zmlyc3Q=").repeat(9_999);
    writes.extend(osc52("bGFzdA=="));
    let ((), log) = logged(|| t.feed(0, &writes));
    assert_eq!(t.copied(), ["last"]);
    assert_eq!(
        said(&log),
        [(
            Level::Info,
            format!(
                "pane {id}: a program put 4 bytes on the clipboard (OSC 52): the last of 10000 writes, in place of the 9999 before it"
            )
        )]
    );

    let ((), log) = logged(|| t.feed(0, &osc52("?").repeat(10_000)));
    let lines = said(&log);
    let counts: Vec<u64> = (0..=10).map(|n| (n * 1000).max(1)).collect();
    assert_eq!(lines.len(), counts.len(), "{lines:?}");
    for ((level, line), count) in lines.iter().zip(counts) {
        assert_eq!(*level, Level::Info);
        assert!(line.ends_with(&counted(count)), "{line}");
    }
    assert_eq!(t.copied(), ["last"], "no read touched the clipboard");
}

/// A clipboard that takes nothing.
struct Refusing;

impl crate::app::desktop::Board for Refusing {
    fn set_text(&mut self, _: String) -> bool {
        false
    }

    fn text(&mut self) -> Option<String> {
        None
    }
}

/// A write the system's clipboard did not take is not said to be on
/// it: the log has a warning in place of the line that counts its
/// bytes.
#[test]
fn a_write_the_clipboard_did_not_take_is_not_logged_as_made() {
    let Some(mut t) = TestApp::new() else { return };
    let id = t.focused_pane_id();
    t.app.desktop.stand_in_clipboard(Box::new(Refusing));
    let ((), log) = logged(|| t.feed(0, &osc52("c2VjcmV0")));
    assert_eq!(
        said(&log),
        [(
            Level::Warn,
            format!(
                "pane {id}: a program asked to put 6 bytes on the clipboard (OSC 52), and the clipboard did not take them"
            )
        )]
    );
}
