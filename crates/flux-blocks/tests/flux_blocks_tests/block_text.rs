use flux_blocks::{
    BlockId, BlockOffers, BlockPart, BlockText, CommandLine, End, HiddenBytes, Scrollback,
};
use flux_cells::Row;

use crate::helpers::wrapping;

const ENDED: End = End::Known {
    exit_code: 0,
    ran_for: None,
};

fn rows(texts: &[&str]) -> Vec<Row> {
    texts.iter().map(|text| Row::from(*text)).collect()
}

fn hidden(text: &str) -> HiddenBytes {
    text.as_bytes().to_vec().into()
}

fn line(text: &str) -> CommandLine {
    CommandLine::Said(hidden(text))
}

// A prompt starts, and its block's name.
fn prompt(kept: &mut Scrollback) -> BlockId {
    kept.start_prompt(0, None);
    kept.newest_prompt().expect("a prompt just started").block
}

// A prompt at which `said` ran and wrote these rows.
fn ran(kept: &mut Scrollback, said: CommandLine, wrote: &[&str]) -> BlockId {
    let block = prompt(kept);
    kept.start(&rows(&["$ typed"]), said, None);
    kept.end(&rows(wrote), ENDED);
    block
}

fn whole(text: &str) -> BlockText {
    BlockText {
        text: text.to_owned(),
        lost_its_start: false,
    }
}

const BOTH: BlockOffers = BlockOffers {
    command: true,
    output: true,
};

#[test]
fn a_block_s_command_is_the_line_its_shell_said_and_its_output_what_that_wrote() {
    let mut kept = Scrollback::new(100);
    let ls = ran(&mut kept, line("ls -la"), &["a.txt", "b.txt"]);
    let _next = prompt(&mut kept);
    let column = kept.column(&[], 80);
    assert_eq!(column.block_offers(ls), Some(BOTH));
    assert_eq!(
        column.block_text(ls, BlockPart::Command),
        Some(whole("ls -la"))
    );
    assert_eq!(
        column.block_text(ls, BlockPart::Output),
        Some(whole("a.txt\nb.txt"))
    );
    assert_eq!(
        column.block_text(ls, BlockPart::Both),
        Some(whole("ls -la\na.txt\nb.txt"))
    );
}

#[test]
fn the_prompt_s_own_line_and_the_next_block_s_are_no_part_of_its_output() {
    let mut kept = Scrollback::new(100);
    let first = ran(&mut kept, line("one"), &["1"]);
    let second = ran(&mut kept, line("two"), &["2"]);
    let _next = prompt(&mut kept);
    let on_screen = rows(&["$ waits"]);
    let column = kept.column(&on_screen, 80);
    assert_eq!(
        column.block_text(first, BlockPart::Output),
        Some(whole("1"))
    );
    assert_eq!(
        column.block_text(second, BlockPart::Output),
        Some(whole("2"))
    );
}

#[test]
fn blanks_at_a_line_s_end_and_blank_lines_at_the_output_s_end_are_left_out() {
    let mut kept = Scrollback::new(100);
    let block = ran(&mut kept, line("pad"), &["a   ", "", "b", "", "  "]);
    let _next = prompt(&mut kept);
    let column = kept.column(&[], 80);
    assert_eq!(
        column.block_text(block, BlockPart::Output),
        Some(whole("a\n\nb"))
    );
}

#[test]
fn a_line_on_more_than_one_row_is_one_line() {
    let mut kept = Scrollback::new(100);
    let block = prompt(&mut kept);
    kept.start(&rows(&["$ typed"]), line("long"), None);
    kept.end(&[wrapping("0123456789"), Row::from("abc")], ENDED);
    let _next = prompt(&mut kept);
    let column = kept.column(&[], 10);
    assert_eq!(
        column.block_text(block, BlockPart::Output),
        Some(whole("0123456789abc"))
    );
}

#[test]
fn a_command_that_runs_has_what_it_wrote_so_far_the_rows_on_the_screen_too() {
    let mut kept = Scrollback::new(100);
    let block = prompt(&mut kept);
    kept.start(&rows(&["$ typed"]), line("make"), None);
    kept.keep(&rows(&["cc a.c"]));
    let under = rows(&["cc b.c", "", "ld", "", ""]);
    let column = kept.column(&under, 80);
    assert_eq!(column.block_offers(block), Some(BOTH));
    assert_eq!(
        column.block_text(block, BlockPart::Output),
        Some(whole("cc a.c\ncc b.c\n\nld"))
    );
}

#[test]
fn a_command_that_wrote_nothing_offers_its_line_alone() {
    let mut kept = Scrollback::new(100);
    let cd = ran(&mut kept, line("cd /tmp"), &[]);
    let blank = ran(&mut kept, line("echo"), &["", "   "]);
    let _next = prompt(&mut kept);
    let column = kept.column(&[], 80);
    let line_alone = BlockOffers {
        command: true,
        output: false,
    };
    for (block, said) in [(cd, "cd /tmp"), (blank, "echo")] {
        assert_eq!(column.block_offers(block), Some(line_alone), "{said}");
        assert_eq!(column.block_text(block, BlockPart::Output), Some(whole("")));
        assert_eq!(column.block_text(block, BlockPart::Both), Some(whole(said)));
    }
}

#[test]
fn a_prompt_nothing_ran_at_offers_nothing_and_is_there_all_the_same() {
    let mut kept = Scrollback::new(100);
    let left = prompt(&mut kept);
    kept.keep(&rows(&["$ ^C"]));
    let waits = prompt(&mut kept);
    let on_screen = rows(&["$ "]);
    let column = kept.column(&on_screen, 80);
    let nothing = BlockOffers {
        command: false,
        output: false,
    };
    for block in [left, waits] {
        assert_eq!(column.block_offers(block), Some(nothing));
        for part in [BlockPart::Command, BlockPart::Output, BlockPart::Both] {
            assert_eq!(column.block_text(block, part), Some(whole("")), "{part:?}");
        }
    }
}

#[test]
fn a_line_its_shell_did_not_say_is_not_read_back_from_the_screen() {
    let mut kept = Scrollback::new(100);
    let long = ran(&mut kept, CommandLine::TooLong, &["out"]);
    let unknown = ran(&mut kept, CommandLine::NotKnown, &["put"]);
    let _next = prompt(&mut kept);
    let column = kept.column(&[], 80);
    let output_alone = BlockOffers {
        command: false,
        output: true,
    };
    for (block, wrote) in [(long, "out"), (unknown, "put")] {
        assert_eq!(column.block_offers(block), Some(output_alone));
        assert_eq!(
            column.block_text(block, BlockPart::Command),
            Some(whole(""))
        );
        assert_eq!(
            column.block_text(block, BlockPart::Both),
            Some(whole(wrote))
        );
    }
}

// Four lines are kept of six: the prompt's own and the first it wrote
// have gone.
#[test]
fn a_block_whose_first_lines_have_gone_says_so_and_gives_what_is_left() {
    let mut kept = Scrollback::new(4);
    let block = ran(&mut kept, line("seq 5"), &["1", "2", "3", "4", "5"]);
    let column = kept.column(&[], 80);
    let left = BlockText {
        text: "2\n3\n4\n5".to_owned(),
        lost_its_start: true,
    };
    assert_eq!(column.block_text(block, BlockPart::Output), Some(left));
    let both = column.block_text(block, BlockPart::Both);
    assert_eq!(
        both.map(|both| (both.text, both.lost_its_start)),
        Some(("seq 5\n2\n3\n4\n5".to_owned(), true))
    );
    assert_eq!(
        column.block_text(block, BlockPart::Command),
        Some(whole("seq 5")),
        "its line is kept whole"
    );
}

#[test]
fn a_block_that_has_gone_offers_nothing_and_has_no_text() {
    let mut kept = Scrollback::new(4);
    let old = ran(&mut kept, line("old"), &["was"]);
    let new = ran(&mut kept, line("new"), &["1", "2", "3", "4"]);
    let column = kept.column(&[], 80);
    assert_eq!(column.block_offers(old), None);
    assert_eq!(column.block_text(old, BlockPart::Both), None);
    assert!(column.block_offers(new).is_some());

    kept.wipe();
    let wiped = kept.column(&[], 80);
    assert_eq!(wiped.block_offers(new), None);
    assert_eq!(wiped.block_text(new, BlockPart::Output), None);
}

// A command's block has a name of its own, which is no prompt's.
#[test]
fn only_a_prompt_s_name_names_a_block() {
    let mut kept = Scrollback::new(100);
    let _prompt = ran(&mut kept, line("ls"), &["a"]);
    let column = kept.column(&[], 80);
    let its_command = kept.blocks().find(|block| block.command().is_some());
    let its_command = its_command.map(|block| block.id()).expect("it ran");
    assert_eq!(column.block_offers(its_command), None);
}

#[test]
fn what_was_read_of_a_block_is_in_no_log() {
    let read = BlockText {
        text: "a secret".to_owned(),
        lost_its_start: true,
    };
    let logged = format!("{read:?}");
    assert!(!logged.contains("secret"), "{logged}");
    assert!(logged.contains("lost_its_start: true"), "{logged}");
}
