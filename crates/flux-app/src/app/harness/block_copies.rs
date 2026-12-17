//! What the rows of a block's menu copy and put back: always THAT
//! block's, whatever block is picked out or finished since; what is
//! said about a copy; the branch as the row showed it. Each test names
//! the wrong build it fails on.

use winit::keyboard::NamedKey;

use crate::keys::Action;

use super::block_menu::{ran, repo};
use super::rerun::submit;
use super::scratch::Scratch;
use super::test_app::{RUNNING, TestApp};

/// What the block's menu copies, row by row, for the block of `line`.
fn copies(t: &mut TestApp, line: &str, labels: &[&str]) -> Vec<String> {
    let before = t.copied().len();
    for label in labels {
        t.press_dots(line);
        t.pick(label);
    }
    t.copied()[before..].to_vec()
}

/// Each row copies its own part of the block it was opened on, the
/// clipboard compared whole: with a newer block picked out, and with a
/// running block picked out. Nothing goes to the shell, and the block
/// picked out stays picked out. Wrong builds: copying the newest
/// block, or the one picked out; the echo in place of the kept line;
/// the folder the shell is in now.
#[test]
fn each_row_copies_its_part_of_the_block_it_was_opened_on() {
    let Some(mut t) = TestApp::new() else { return };
    let scratch = Scratch::new("block-copies");
    let work = repo(&scratch, "work", "topic");
    t.cd(0, &work);
    ran(&mut t, 0, "echo one  two", &["one two", "1"]);
    t.cd(0, &scratch.folder("elsewhere"));
    ran(&mut t, 0, "echo three", &["three"]);
    t.act(Action::PrevBlock);
    let picked = t.app.term.terminal().unwrap().selected_block_text();
    assert!(picked.as_deref().is_some_and(|text| text.contains("three")));
    let written = t.written(0);
    let labels = [
        "Copy",
        "Copy command",
        "Copy output",
        "Copy folder",
        "Copy git branch",
    ];
    let wanted = [
        "echo one  two\none two\n1",
        "echo one  two",
        "one two\n1",
        work.to_str().unwrap(),
        "topic",
    ]
    .map(String::from);
    assert_eq!(copies(&mut t, "echo one  two", &labels), wanted);
    let still = t.app.term.terminal().unwrap().selected_block_text();
    assert_eq!((still, t.written(0)), (picked, written));

    t.key(NamedKey::Escape);
    submit(&mut t, "make");
    t.feed(0, b"make\r\n");
    t.feed(0, RUNNING);
    t.feed(0, b"building\r\n");
    t.past_a_double_click();
    let row = t.row_of("building");
    let (x, y) = t.cell_center(row, 3);
    t.click(x, y);
    let running = t.app.term.terminal().unwrap().selected_block_text();
    assert!(
        running
            .as_deref()
            .is_some_and(|text| text.contains("building")),
        "{running:?}"
    );
    assert_eq!(copies(&mut t, "echo one  two", &labels), wanted);
    assert_eq!(copies(&mut t, "make", &["Copy output"]), ["building"]);
}

/// `Run again` puts that block's line in the box, as a double-click on
/// its header does, with a newer block picked out, and sends nothing;
/// with a command running it fills nothing and says what re-run says.
/// Wrong builds: the newest block's line, or the one picked out; the
/// line sent to the shell; the box filled under a running command.
#[test]
fn run_again_puts_that_blocks_line_in_the_box() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one"]);
    ran(&mut t, 0, "echo two", &["two"]);
    t.act(Action::PrevBlock);
    let written = t.written(0);
    t.press_dots("echo one");
    t.pick("Run again");
    assert_eq!((t.input(), t.written(0)), ("echo one".into(), written));

    t.key(NamedKey::Escape);
    t.chord(
        winit::keyboard::ModifiersState::CONTROL,
        winit::keyboard::Key::Character("c".into()),
    );
    submit(&mut t, "sleep 9");
    t.feed(0, b"sleep 9\r\n");
    t.feed(0, RUNNING);
    let written = t.written(0);
    t.press_dots("echo one");
    t.pick("Run again");
    assert_eq!(
        (t.input(), t.notice_text(), t.written(0)),
        (String::new(), "a command is running".into(), written)
    );
}

/// A copy of a block whose first rows have left the scrollback copies
/// the rest and says so; a whole copy says nothing. Wrong builds: no
/// word of the rows lost; a notice for every copy.
#[test]
fn a_copy_that_lost_its_start_says_so_and_a_whole_one_says_nothing() {
    let Some(mut t) = TestApp::bare_with(|config| config.scrollback.lines = 5) else {
        return;
    };
    t.app.new_tab();
    t.feed(0, super::test_app::PROMPT);
    let output: Vec<String> = (1..=80).map(|i| i.to_string()).collect();
    let output: Vec<&str> = output.iter().map(String::as_str).collect();
    ran(&mut t, 0, "seq 80", &output);
    ran(&mut t, 0, "echo hi", &["hi"]);
    t.press_dots("echo hi");
    t.pick("Copy");
    let whole = (t.copied(), t.notice());

    let (x, y) = t.cell_center(0, 1);
    t.right_click(x, y);
    t.pick("Copy output");
    let copied = t.copied();
    let last = copied.last().unwrap();
    assert_eq!(whole, (vec!["echo hi\nhi".to_string()], false));
    assert!(
        last.ends_with("\n79\n80") && !last.starts_with("1\n"),
        "{last:?}"
    );
    assert_eq!(t.notice_text(), "the start of this block is no longer kept");
}

/// The branch is read once, when the menu opens: with `HEAD` changed
/// before the pick, the pick copies the name the row showed. Wrong
/// build: the branch read again at the pick.
#[test]
fn the_branch_copied_is_the_one_the_row_showed() {
    let Some(mut t) = TestApp::new() else { return };
    let scratch = Scratch::new("block-branch");
    let work = repo(&scratch, "work", "topic");
    t.cd(0, &work);
    ran(&mut t, 0, "ls", &["a"]);
    t.press_dots("ls");
    let shown = t.menu_rows();
    std::fs::write(work.join(".git").join("HEAD"), "ref: refs/heads/other\n").unwrap();
    t.pick("Copy git branch");
    assert!(shown.contains(&("Copy git branch".into(), "topic".into())));
    assert_eq!(t.copied(), ["topic"]);
}
