use flux_paneframe::{BlockId, BlockOffers, BlockPart};
use flux_terminal::Terminal;

use crate::helpers::setup;
use crate::marks::{nonce, ours};
use crate::strips::{PANE, STRIP, feed, frame, heights, prompt};

fn at_a_prompt() -> Terminal {
    let mut terminal = Terminal::in_pane(PANE, heights(0.0, STRIP), setup().with_nonce(nonce()));
    feed(&mut terminal, &prompt());
    terminal
}

fn starts(line: &str) -> String {
    ours("C", &format!("line={line};"))
}

// The block of each header in view, top first.
fn headed(terminal: &mut Terminal) -> Vec<BlockId> {
    let frame = frame(terminal);
    let strips = frame.strips().iter();
    strips.map(|strip| strip.heads.prompt.block).collect()
}

fn text(terminal: &Terminal, block: BlockId, part: BlockPart) -> Option<String> {
    terminal.block_text(block, part).map(|read| read.text)
}

#[test]
fn a_block_s_parts_are_read_by_the_name_its_header_has() {
    let mut terminal = at_a_prompt();
    feed(
        &mut terminal,
        &["ls\r\n", &starts("ls -a"), "a\r\n"].concat(),
    );
    let ls = headed(&mut terminal)[0];
    feed(
        &mut terminal,
        &["b\r\n", &ours("D;0", ""), &prompt()].concat(),
    );
    let waits = *headed(&mut terminal).last().expect("a prompt is in view");
    assert_ne!(ls, waits);
    assert_eq!(
        terminal.block_offers(ls),
        Some(BlockOffers {
            command: true,
            output: true
        })
    );
    let read = |part| text(&terminal, ls, part);
    assert_eq!(read(BlockPart::Command).as_deref(), Some("ls -a"));
    assert_eq!(read(BlockPart::Output).as_deref(), Some("a\nb"));
    assert_eq!(read(BlockPart::Both).as_deref(), Some("ls -a\na\nb"));
    assert_eq!(
        terminal.block_offers(waits),
        Some(BlockOffers {
            command: false,
            output: false
        }),
        "nothing ran at the one that waits"
    );
}

#[test]
fn what_a_command_that_runs_has_written_is_read_off_the_screen() {
    let mut terminal = at_a_prompt();
    feed(
        &mut terminal,
        &["make\r\n", &starts("make"), "cc a.c"].concat(),
    );
    let blocks = headed(&mut terminal);
    let [runs] = blocks[..] else {
        panic!("one prompt is in view: {blocks:?}");
    };
    assert_eq!(
        text(&terminal, runs, BlockPart::Output).as_deref(),
        Some("cc a.c")
    );
    feed(&mut terminal, "\r\nld");
    assert_eq!(
        text(&terminal, runs, BlockPart::Output).as_deref(),
        Some("cc a.c\nld"),
        "and what it wrote since"
    );
}

// The main screen's rows are out of reach behind it.
#[test]
fn no_block_is_read_behind_the_alternate_screen() {
    let mut terminal = at_a_prompt();
    feed(&mut terminal, &["vi\r\n", &starts("vi"), "x"].concat());
    let blocks = headed(&mut terminal);
    let [runs] = blocks[..] else {
        panic!("one prompt is in view: {blocks:?}");
    };
    assert!(terminal.block_offers(runs).is_some());
    feed(&mut terminal, "\x1b[?1049h");
    assert_eq!(terminal.block_offers(runs), None);
    assert_eq!(terminal.block_text(runs, BlockPart::Both), None);
    feed(&mut terminal, "\x1b[?1049l");
    assert_eq!(
        text(&terminal, runs, BlockPart::Both).as_deref(),
        Some("vi\nx")
    );
}
