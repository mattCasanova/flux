//! What a block offers and what each part of it copies, read by the
//! one reader; and the copies of today, read by it too. Each test
//! names the wrong build it fails on.

use std::path::PathBuf;

use super::block_ids::block_on;
use super::rerun::{prompt, ran};
use super::*;

/// The shell says it is in `folder`.
fn in_folder(state: &mut TerminalState, folder: &str) {
    state.feed(format!("\x1b]7;file://host{folder}\x1b\\").as_bytes());
}

/// Each part of block `id` as copied, and what it offers.
fn parts(state: &TerminalState, id: BlockId) -> [Option<BlockText>; 3] {
    [BlockPart::Command, BlockPart::Output, BlockPart::Both].map(|part| state.block_text(id, part))
}

fn whole(text: &str) -> BlockText {
    BlockText {
        text: text.into(),
        partial: false,
    }
}

fn offers(command: bool, output: bool, folder: Option<&str>, rerun: bool) -> Offers {
    Offers {
        command,
        output,
        folder: folder.map(PathBuf::from),
        rerun,
    }
}

/// A block that kept its line copies that line as it was sent, not
/// the echo read back (two lines, which the header reads as one),
/// then its output; it offers its folder and a run again. Wrong
/// build: the command read from the grid gives "echo one echo two".
#[test]
fn a_kept_line_is_copied_as_sent_with_its_output() {
    let mut state = TerminalState::new(40, 24, 100, ResolvedTheme::default());
    in_folder(&mut state, "/a");
    ran(&mut state, "echo one\necho two", &["one", "two"]);
    prompt(&mut state);
    let id = block_on(&mut state, "$ echo one");
    assert_eq!(
        (parts(&state, id), state.block_offers(id)),
        (
            [
                Some(whole("echo one\necho two")),
                Some(whole("one\ntwo")),
                Some(whole("echo one\necho two\none\ntwo"))
            ],
            Some(offers(true, true, Some("/a"), true))
        )
    );
}

/// A command of 120 characters in 40 columns wraps on the screen and
/// is one line in the copy, kept or read from the header. Wrong
/// build: a line break or a space at each wrap.
#[test]
fn a_wrapped_command_is_one_line() {
    let line = format!("echo {}", "w".repeat(115));
    let mut state = TerminalState::new(40, 24, 100, ResolvedTheme::default());
    ran(&mut state, &line, &[]);
    cycle(&mut state, "$ ", &line, &[], 0);
    prompt(&mut state);
    let grid = state.grid_snapshot();
    let headers: Vec<usize> = (0..grid.rows)
        .filter(|&row| TerminalState::grid_row_text(&grid, row).starts_with("$ echo"))
        .collect();
    let copied: Vec<Option<BlockText>> = headers
        .iter()
        .map(|&row| state.block_at_row(row))
        .map(|id| state.block_text(id?, BlockPart::Command))
        .collect();
    assert_eq!(copied, [Some(whole(&line)), Some(whole(&line))]);
}

/// A block with no output: no output to copy, and `Copy` is its
/// command alone, with no line break after it. A block that kept
/// nothing copies its command as the header shows it and offers no
/// folder and no run again. Wrong builds: an empty output offered; a
/// line break after a command with nothing under it; no command
/// without a kept line.
#[test]
fn a_block_without_output_or_without_a_line_offers_what_it_has() {
    let mut state = TerminalState::new(40, 24, 100, ResolvedTheme::default());
    in_folder(&mut state, "/a");
    ran(&mut state, "true", &[]);
    cycle(&mut state, "$ ", "ls -l", &["total 0"], 0);
    prompt(&mut state);
    let silent = block_on(&mut state, "$ true");
    let unkept = block_on(&mut state, "$ ls -l");
    assert_eq!(
        (parts(&state, silent), state.block_offers(silent)),
        (
            [Some(whole("true")), None, Some(whole("true"))],
            Some(offers(true, false, Some("/a"), true))
        )
    );
    assert_eq!(
        (parts(&state, unkept), state.block_offers(unkept)),
        (
            [
                Some(whole("ls -l")),
                Some(whole("total 0")),
                Some(whole("ls -l\ntotal 0"))
            ],
            Some(offers(true, true, None, false))
        )
    );
}

/// A block still running copies its output to the cursor's row.
/// Wrong build: a running block's output ends at its first row, or
/// is taken as none.
#[test]
fn a_running_block_copies_its_output_to_the_cursor() {
    let mut state = TerminalState::new(40, 24, 100, ResolvedTheme::default());
    prompt(&mut state);
    state.submitted("make");
    state.feed(b"make\r\n");
    state.feed(C);
    state.feed(b"building\r\nhalf");
    let id = block_on(&mut state, "$ make");
    assert_eq!(
        parts(&state, id),
        [
            Some(whole("make")),
            Some(whole("building\nhalf")),
            Some(whole("make\nbuilding\nhalf"))
        ]
    );
}

/// A wide character is copied once, a combining accent stays with
/// its letter, blanks at a line's end are dropped. Wrong builds: a
/// blank after each wide character; the accent lost.
#[test]
fn a_wide_character_is_copied_once_and_an_accent_kept() {
    let mut state = TerminalState::new(40, 24, 100, ResolvedTheme::default());
    ran(
        &mut state,
        "cat menu",
        &["日本語 ok", "cafe\u{301}   ", "x"],
    );
    prompt(&mut state);
    let id = block_on(&mut state, "$ cat menu");
    assert_eq!(
        state.block_text(id, BlockPart::Output),
        Some(whole("日本語 ok\ncafe\u{301}\nx"))
    );
}

/// The block whose first rows left the scrollback copies what is
/// left, said to be in part; a block that kept nothing and lost its
/// header has no command, and `Copy` is the output alone. Wrong
/// build: a part copied as if whole.
#[test]
fn a_block_that_lost_its_first_rows_copies_the_rest_in_part() {
    let mut state = TerminalState::new(40, 6, 10, ResolvedTheme::default());
    let rows: Vec<String> = (1..=40).map(|i| i.to_string()).collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    state.feed(b"seq 40\r\n");
    state.feed(C);
    state.feed(b"0\r\n");
    let id = block_on(&mut state, "$ seq 40");
    for row in &rows {
        state.feed(format!("{row}\r\n").as_bytes());
    }
    state.feed(&d(0));
    let output = state.block_text(id, BlockPart::Output).expect("output");
    let both = state.block_text(id, BlockPart::Both).expect("both");
    assert_eq!(
        (
            state.block_text(id, BlockPart::Command),
            output.partial,
            both == output,
            output.text.ends_with("39\n40")
        ),
        (None, true, true, true)
    );
}

/// A block with no output, after a change of width that found the
/// blocks again, still offers no output. Wrong build: the next
/// prompt's row read as its output.
#[test]
fn a_block_without_output_offers_none_after_a_width_change() {
    let mut state = TerminalState::new(40, 24, 100, ResolvedTheme::default());
    ran(&mut state, "true", &[]);
    prompt(&mut state);
    assert!(state.resize(30, 24));
    let id = block_on(&mut state, "$ true");
    assert_eq!(
        state.block_offers(id),
        Some(offers(true, false, None, true))
    );
}

/// After `cd`, the older block offers the folder it ran in, and the
/// newer the new one. Wrong build: the folder the shell is in now.
#[test]
fn each_block_offers_the_folder_it_ran_in() {
    let mut state = TerminalState::new(40, 24, 100, ResolvedTheme::default());
    in_folder(&mut state, "/a");
    ran(&mut state, "cd /b", &[]);
    in_folder(&mut state, "/b");
    ran(&mut state, "pwd", &["/b"]);
    prompt(&mut state);
    let folders: Vec<Option<PathBuf>> = ["$ cd /b", "$ pwd"]
        .map(|first| block_on(&mut state, first))
        .into_iter()
        .map(|id| state.block_offers(id).and_then(|offers| offers.folder))
        .collect();
    assert_eq!(folders, [Some("/a".into()), Some("/b".into())]);
}

/// The copies of today, of the block picked out (Cmd+C) and of the
/// newest (Cmd+Shift+C), and the header that sticks to the top, read
/// a wide character once and keep an accent. Wrong build: each cell's
/// character alone, a wide one's spacer and all.
#[test]
fn today_s_copies_and_the_header_read_a_wide_character_once() {
    let mut state = TerminalState::new(40, 6, 100, ResolvedTheme::default());
    let rows: Vec<String> = (0..10).map(|i| format!("日本 e\u{301} {i}")).collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    ran(&mut state, "echo 日本", &rows);
    prompt(&mut state);
    let sticky = state.grid_snapshot().sticky_header.map(|bar| bar.command);
    assert!(state.select_block_step(-1));
    let picked = state.selected_block_text().expect("the block picked out");
    let newest = state.last_block_output().expect("the newest output");
    assert_eq!(
        (picked.lines().last(), newest.lines().next(), sticky),
        (
            Some("日本 e\u{301} 9"),
            Some("日本 e\u{301} 0"),
            Some("echo 日本".into())
        )
    );
}
