use flux_cells::Row;
use flux_math::GridSize;
use flux_terminal::Terminal;

use crate::helpers::{SIZE, setup};

const BEGIN: &[u8] = b"\x1b[?2026h";
const END: &[u8] = b"\x1b[?2026l";
const RESET: &[u8] = b"\x1bc";

const WIDER: GridSize = GridSize {
    columns: 30,
    rows: 3,
};

// A terminal whose first frame has been taken, so the next is of
// what the test does.
fn terminal() -> Terminal {
    let mut terminal = Terminal::new(SIZE, setup());
    assert!(terminal.latest().frame.is_some(), "the first frame");
    terminal
}

fn fed(terminal: &mut Terminal, all: &[&[u8]]) {
    for bytes in all {
        assert!(terminal.feed(bytes).is_empty(), "nothing here asks");
    }
}

// The first row of the frame the next take gives, None where it
// gives none.
fn first_row(terminal: &mut Terminal) -> Option<Row> {
    let frame = terminal.latest().frame?;
    frame.rows().first().cloned()
}

#[test]
fn what_is_fed_inside_a_batch_is_no_frame_until_its_end() {
    let mut terminal = terminal();
    fed(&mut terminal, &[BEGIN, b"half"]);
    assert_eq!(first_row(&mut terminal), None);
    fed(&mut terminal, &[b" and half"]);
    assert_eq!(first_row(&mut terminal), None);
    fed(&mut terminal, &[END]);
    assert_eq!(first_row(&mut terminal), Some(Row::from("half and half")));
    assert_eq!(first_row(&mut terminal), None, "given once");
}

// A program writes what came before its batch and the batch's begin
// in one write as often as not.
#[test]
fn a_batch_that_begins_and_ends_in_one_feed_is_a_frame_at_once() {
    let mut terminal = terminal();
    fed(&mut terminal, &[&[b"a", BEGIN, b"b", END].concat()]);
    assert_eq!(first_row(&mut terminal), Some(Row::from("ab")));
    fed(&mut terminal, &[&[b"c", BEGIN, b"d"].concat()]);
    assert_eq!(first_row(&mut terminal), None, "left open by the feed");
}

// A program that writes batches faster than they are read leaves
// no read that ends between two: there is always one open. Each
// take is still given a frame, of a batch that ended and none of the
// one begun behind it.
#[test]
fn batches_one_behind_another_are_each_a_frame_of_a_whole_one() {
    let mut terminal = terminal();
    fed(&mut terminal, &[BEGIN, b"one"]);
    fed(&mut terminal, &[&[END, BEGIN, b" two"].concat()]);
    assert!(!terminal.holds_frames());
    assert_eq!(first_row(&mut terminal), Some(Row::from("one")));
    assert!(terminal.holds_frames());
    assert_eq!(first_row(&mut terminal), None, "the second is open");
    fed(
        &mut terminal,
        &[&[b" more", END, BEGIN, b" three"].concat()],
    );
    assert_eq!(first_row(&mut terminal), Some(Row::from("one two more")));
    fed(&mut terminal, &[END]);
    let all = Row::from("one two more three");
    assert_eq!(first_row(&mut terminal), Some(all));
}

// No more frames are made than are taken: the one that waits is
// given, and the next is of the first batch to end after the take.
#[test]
fn a_frame_of_a_batch_waits_until_it_is_taken() {
    let mut terminal = terminal();
    fed(&mut terminal, &[BEGIN, b"a"]);
    for letter in [b"b", b"c", b"d"] {
        fed(&mut terminal, &[&[END, BEGIN, letter].concat()]);
    }
    assert_eq!(first_row(&mut terminal), Some(Row::from("a")));
    fed(&mut terminal, &[&[END, BEGIN, b"e"].concat()]);
    assert_eq!(first_row(&mut terminal), Some(Row::from("abcd")));
    assert_eq!(first_row(&mut terminal), None);
}

// Where a batch ends is looked for in each read by itself, to know
// where to make a frame. An end that a read cuts in two is not seen
// so: the batch is ended all the same, no frame is made of it, and
// the next one's end is found.
#[test]
fn an_end_cut_in_two_by_a_read_ends_its_batch_and_makes_no_frame() {
    let mut terminal = terminal();
    let (first, second) = END.split_at(4);
    fed(&mut terminal, &[BEGIN, b"a", first]);
    fed(&mut terminal, &[&[second, BEGIN, b"b"].concat()]);
    assert_eq!(terminal.batch(), Some(2));
    assert_eq!(first_row(&mut terminal), None);
    fed(&mut terminal, &[&[END, BEGIN, b"c"].concat()]);
    assert_eq!(first_row(&mut terminal), Some(Row::from("ab")));
}

// A person is not kept waiting on a program: the frame a new size
// is owed comes at once, with the batch as far as it has come.
#[test]
fn a_new_size_inside_a_batch_is_a_frame_at_once() {
    let mut terminal = terminal();
    fed(&mut terminal, &[BEGIN, b"half"]);
    terminal.resize(WIDER);
    assert_eq!(first_row(&mut terminal), Some(Row::from("half")));
    assert_eq!(first_row(&mut terminal), None, "the batch is open still");
    fed(&mut terminal, &[END]);
    assert_eq!(first_row(&mut terminal), Some(Row::from("half")));
}

#[test]
fn a_batch_let_go_is_shown_and_the_next_is_held() {
    let mut terminal = terminal();
    fed(&mut terminal, &[BEGIN, b"one"]);
    assert_eq!(terminal.batch(), Some(1));
    terminal.show_batch();
    assert_eq!(terminal.batch(), None);
    assert_eq!(first_row(&mut terminal), Some(Row::from("one")));
    // The rest of the batch that was let go is shown as it comes.
    fed(&mut terminal, &[b" two"]);
    assert_eq!(first_row(&mut terminal), Some(Row::from("one two")));
    fed(&mut terminal, &[END, BEGIN, b" three"]);
    assert_eq!(terminal.batch(), Some(2));
    assert_eq!(first_row(&mut terminal), None);
}

// Were each begin a new batch, a program that said it again and
// again would be waited on afresh each time, and never shown.
#[test]
fn a_begin_inside_a_batch_is_the_same_batch() {
    let mut terminal = terminal();
    fed(&mut terminal, &[BEGIN]);
    assert_eq!(terminal.batch(), Some(1));
    fed(&mut terminal, &[BEGIN, b"x", BEGIN]);
    assert_eq!(terminal.batch(), Some(1));
    fed(&mut terminal, &[&[END, BEGIN].concat()]);
    assert_eq!(terminal.batch(), Some(2), "ended and begun in one feed");
    fed(&mut terminal, &[END]);
    assert_eq!(terminal.batch(), None);
}

#[test]
fn a_batch_left_open_is_shown_when_the_screen_is_reset_or_the_shell_ends() {
    let mut reset = terminal();
    fed(&mut reset, &[BEGIN, b"gone", RESET, b"new"]);
    assert_eq!(reset.batch(), None);
    assert_eq!(first_row(&mut reset), Some(Row::from("new")));

    let mut ended = terminal();
    fed(&mut ended, &[BEGIN, b"last words"]);
    ended.end();
    assert_eq!(ended.batch(), None);
    let latest = ended.latest();
    assert!(latest.ended);
    let rows = latest.frame.expect("the frame of the batch left open");
    assert_eq!(rows.rows().first(), Some(&Row::from("last words")));
}
