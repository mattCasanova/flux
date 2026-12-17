//! "Re-run block": what it puts in the box, what it sends (nothing),
//! what one undo gives back, and what it says when it has no line.
//! Each test names the wrong build it fails on.

use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::PopupState;
use crate::keys::Action;

use super::shared::{fill_scrollback, offset, split_app};
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// `line` typed into the box of the focused pane (Shift+Enter
/// between its lines) and submitted.
pub(super) fn submit(t: &mut TestApp, line: &str) {
    for (index, part) in line.split('\n').enumerate() {
        if index > 0 {
            t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
        }
        t.type_text(part);
    }
    t.key(NamedKey::Enter);
}

/// Shell `index` echoes `line`, runs it, and draws a new prompt.
pub(super) fn shell_runs(t: &mut TestApp, index: usize, line: &str) {
    t.feed(
        index,
        format!("{}\r\n", line.replace('\n', "\r\n")).as_bytes(),
    );
    t.feed(index, RUNNING);
    t.feed(index, b"done\r\n");
    t.feed(index, &finished(0));
    t.feed(index, PROMPT);
}

/// `line` submitted in the focused pane, whose shell is `index`,
/// and run there.
pub(super) fn run(t: &mut TestApp, index: usize, line: &str) {
    submit(t, line);
    shell_runs(t, index, line);
}

/// `echo one` run, the scrollback filled under it, and its block
/// picked out two steps up: the view is up in the history.
pub(super) fn echo_one_up_in_the_history(t: &mut TestApp) {
    run(t, 0, "echo one");
    fill_scrollback(t, 0);
    t.act(Action::PrevBlock);
    t.act(Action::PrevBlock);
    assert!(offset(t) > 0, "the block is up in the history");
}

/// The line comes back whole, cursor at its end, and nothing goes
/// to the shell until Enter; Enter then sends it as it was sent the
/// first time, a line of two lines as one paste and one `\r`. Wrong
/// builds: sending the line; reading the echo ("echo a echo b").
#[test]
fn the_line_goes_back_in_the_box_and_only_enter_sends_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, b"\x1b[?2004h");
    for (line, sent) in [
        ("echo one", "echo one\r"),
        ("echo a\necho b", "\x1b[200~echo a\necho b\x1b[201~\r"),
    ] {
        run(&mut t, 0, line);
        let before = t.written(0);
        assert!(before.ends_with(sent), "{before:?}");
        t.act(Action::RerunBlock);
        assert_eq!((t.input(), t.cursor()), (line.to_string(), line.len()));
        assert_eq!(t.written(0), before, "nothing went to the shell");
        t.key(NamedKey::Enter);
        assert_eq!(t.written(0), format!("{before}{sent}"));
        shell_runs(&mut t, 0, line);
    }
}

/// A draft in the box, Re-run, one undo: the draft. So too when the
/// box stood on a past command, by a walk back through the history
/// or by a search of it (the draft is where the search starts).
/// Wrong build: no `cancel_history_recall` (the undo gives the past
/// command, "echo one").
#[test]
fn one_undo_gives_back_the_draft() {
    type Stand = fn(&mut TestApp);
    let Some(mut t) = TestApp::new() else { return };
    run(&mut t, 0, "echo one");
    run(&mut t, 0, "echo two");
    t.type_text("echo");
    let ways: [(&str, Stand); 3] = [
        ("as typed", |_| {}),
        ("walked back to", |t| {
            t.key(NamedKey::ArrowUp);
            t.key(NamedKey::ArrowUp);
        }),
        ("searched for", |t| {
            t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
            t.type_text(" one");
        }),
    ];
    for (way, stand) in ways {
        stand(&mut t);
        if way != "as typed" {
            assert_eq!(t.input(), "echo one", "{way}");
        }
        t.act(Action::RerunBlock);
        assert_eq!(t.input(), "echo two", "{way}");
        t.act(Action::Undo);
        assert_eq!(t.input(), "echo", "{way}");
    }
}

/// Each pane puts back its own block's line, in its own box. Wrong
/// build: the line or the box of another pane.
#[test]
fn each_pane_puts_back_its_own_line() {
    let Some(mut t) = split_app() else { return };
    run(&mut t, 1, "echo right");
    t.act(Action::FocusPaneLeft);
    run(&mut t, 0, "echo left");
    t.act(Action::RerunBlock);
    assert_eq!(t.input(), "echo left");
    t.act(Action::FocusPaneRight);
    assert_eq!(t.input(), "", "the other box is left alone");
    t.act(Action::RerunBlock);
    assert_eq!(t.input(), "echo right");
}

/// With no line to put back the box keeps its draft, a notice says
/// why, and Enter sends the draft: no block yet, a command Flux sent
/// no line for, a line too long to keep. Wrong builds: emptying the
/// box; one reason's words for another.
#[test]
fn with_no_line_the_draft_stays_and_a_notice_says_why() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("draft");
    t.act(Action::RerunBlock);
    assert_eq!(
        (t.input(), t.notice_text()),
        ("draft".into(), "no block to run again".into())
    );

    shell_runs(&mut t, 0, "make");
    t.act(Action::RerunBlock);
    assert_eq!(
        (t.input(), t.notice_text()),
        ("draft".into(), "Flux kept no line for that command".into())
    );
    let before = t.written(0);
    t.key(NamedKey::Enter);
    assert_eq!(t.written(0), format!("{before}draft\r"));
    shell_runs(&mut t, 0, "draft");

    let long = format!("echo {}", "x".repeat(64 * 1024));
    t.copied.lock().unwrap().push(long.clone());
    t.act(Action::Paste);
    t.key(NamedKey::Enter);
    shell_runs(&mut t, 0, &long);
    t.type_text("draft");
    t.act(Action::RerunBlock);
    assert_eq!(
        (t.input(), t.notice_text()),
        ("draft".into(), "that command is too long to keep".into())
    );
}

/// A line that ran in another folder says where, and sends nothing:
/// the last two names of a longer path, a short one whole, either
/// cut in the middle when long, with no control character (a folder
/// the shell said with `%0A` in it). The same folder, a trailing
/// slash apart, says nothing. Wrong builds: comparing the paths as
/// text; no notice; the whole long path; long names left whole; the
/// newline left in.
#[test]
fn a_line_from_another_folder_says_where_it_ran() {
    let (a, b) = ("a".repeat(100), "b".repeat(100));
    let long = format!("/flux-test/{a}/{b}");
    let cut = format!("ran in …/{}…{}", "a".repeat(22), "b".repeat(24));
    let cases = [
        // (where it ran, where the shell is now, what is said)
        ("/flux-test/a/b/c", "/flux-test/x", Some("ran in …/b/c")),
        ("/flux-test/a", "/flux-test/x", Some("ran in /flux-test/a")),
        (&long, "/flux-test/x", Some(&cut)),
        ("/flux-test/a%0Ab/c", "/flux-test/x", Some("ran in …/ab/c")),
        ("/flux-test/a/b", "/flux-test/a/b/", None),
        ("/flux-test/a/b", "/flux-test/a/b", None),
    ];
    for (then, now, said) in cases {
        let Some(mut t) = TestApp::new() else { return };
        t.cd(0, std::path::Path::new(then));
        run(&mut t, 0, "ls");
        t.cd(0, std::path::Path::new(now));
        let before = t.written(0);
        t.act(Action::RerunBlock);
        assert_eq!(t.input(), "ls");
        let shown = t.notice().then(|| t.notice_text());
        assert_eq!(shown.as_deref(), said, "{then} then, {now} now");
        assert_eq!(t.written(0), before);
    }
}

/// The block picked out stays picked, and the view goes to the
/// prompt. Wrong builds: letting go of the block; leaving the view
/// up in the history.
#[test]
fn the_block_stays_picked_and_the_view_goes_to_the_prompt() {
    let Some(mut t) = TestApp::new() else { return };
    echo_one_up_in_the_history(&mut t);
    t.act(Action::RerunBlock);
    assert_eq!(t.input(), "echo one");
    let picked = t.app.term.terminal().unwrap().selected_block_text();
    assert!(picked.is_some_and(|text| text.contains("echo one")));
    assert_eq!(offset(&t), 0);
}

/// An open completion menu is filtered by the line put back. Wrong
/// build: the box filled with no refilter (both names still offered).
#[test]
fn an_open_completion_menu_is_filtered_by_the_line_put_back() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = std::env::temp_dir().join(format!("flux-rerun-{}", std::process::id()));
    for name in ["alpha", "albatross"] {
        std::fs::create_dir_all(dir.join(name)).unwrap();
    }
    t.cd(0, &dir);
    run(&mut t, 0, "cd alb");
    t.type_text("cd al");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    t.act(Action::RerunBlock);
    assert_eq!(t.input(), "cd alb");
    let offered: Vec<String> = t
        .app
        .typing
        .autocomplete
        .visible_candidates()
        .iter()
        .map(|candidate| candidate.name.clone())
        .collect();
    assert_eq!(offered, ["albatross"]);
    std::fs::remove_dir_all(&dir).unwrap();
}
