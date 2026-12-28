use flux_paneframe::{Beside, BlockId, PaneFrame, Picking};
use flux_terminal::Terminal;

use crate::helpers::setup;
use crate::marks::nonce;
use crate::strips::{PANE, STRIP, feed, frame, heights, prompt, ran};

// Three commands of three rows each in a pane of five rows, and the prompt
// after them: the names of their blocks, oldest first, the prompt's last.
fn after_three() -> (Terminal, [BlockId; 4]) {
    let mut terminal = Terminal::in_pane(PANE, heights(0.0, STRIP), setup().with_nonce(nonce()));
    let mut blocks = Vec::new();
    for _ in 0..3_u8 {
        feed(&mut terminal, &ran(3));
        feed(&mut terminal, &prompt());
        let frame = frame(&mut terminal);
        let newest = frame.strips().last().expect("the prompt is in view");
        blocks.push(newest.heads.prompt.block);
    }
    let first = stepped(&mut terminal, Beside::Above);
    let oldest = stepped_to_the_top(&mut terminal);
    terminal.pick(Picking::Nothing);
    terminal.rest();
    let _at_rest = frame(&mut terminal);
    assert_eq!(first.picked(), Some(blocks[2]));
    (terminal, [oldest, blocks[0], blocks[1], blocks[2]])
}

fn stepped(terminal: &mut Terminal, way: Beside) -> PaneFrame {
    terminal.pick(Picking::Beside(way));
    frame(terminal)
}

fn stepped_to_the_top(terminal: &mut Terminal) -> BlockId {
    let mut picked = None;
    loop {
        terminal.pick(Picking::Beside(Beside::Above));
        match terminal.latest().frame {
            Some(frame) => picked = frame.picked(),
            None => return picked.expect("a step picked a block"),
        }
    }
}

// The block whose strip is at the view's very top.
fn at_the_top(frame: &PaneFrame) -> Option<BlockId> {
    let first = frame.strips().first()?;
    (first.top.get() == 0.0).then_some(first.heads.prompt.block)
}

#[test]
fn a_block_picked_by_its_name_is_said_by_the_frame_until_it_is_let_go() {
    let (mut terminal, [_, _, _, newest]) = after_three();
    terminal.pick(Picking::Block(newest));
    assert_eq!(frame(&mut terminal).picked(), Some(newest));
    terminal.pick(Picking::Block(newest));
    assert_eq!(terminal.latest().frame, None, "it is picked already");
    terminal.pick(Picking::Nothing);
    assert_eq!(frame(&mut terminal).picked(), None);
    terminal.pick(Picking::Nothing);
    assert_eq!(terminal.latest().frame, None);
}

#[test]
fn a_step_from_none_picks_the_newest_and_each_step_up_brings_a_strip_to_the_top() {
    let (mut terminal, [oldest, second, third, newest]) = after_three();
    let first = stepped(&mut terminal, Beside::Above);
    assert_eq!(first.picked(), Some(newest));
    assert_eq!(
        first.through(),
        None,
        "its strip is in view: the view stays"
    );
    for block in [third, second, oldest] {
        let frame = stepped(&mut terminal, Beside::Above);
        assert_eq!(frame.picked(), Some(block));
        assert_eq!(at_the_top(&frame), Some(block));
    }
    terminal.pick(Picking::Beside(Beside::Above));
    assert_eq!(
        terminal.latest().frame,
        None,
        "there is none above the oldest"
    );
}

#[test]
fn a_step_down_from_the_newest_picks_none_and_puts_the_view_at_rest() {
    let (mut terminal, [oldest, second, _, newest]) = after_three();
    terminal.pick(Picking::Block(oldest));
    let down = stepped(&mut terminal, Beside::Below);
    assert_eq!(down.picked(), Some(second));
    terminal.pick(Picking::Block(newest));
    let _picked = frame(&mut terminal);
    terminal.scroll(flux_math::RowsUp::new(4.0));
    assert!(frame(&mut terminal).through().is_some());
    let none = stepped(&mut terminal, Beside::Below);
    assert_eq!(none.picked(), None);
    assert_eq!(none.through(), None);
}

#[test]
fn a_block_that_is_not_there_is_not_picked_and_one_that_goes_is_let_go() {
    let (mut terminal, [oldest, _, _, newest]) = after_three();
    terminal.pick(Picking::Block(oldest));
    assert_eq!(frame(&mut terminal).picked(), Some(oldest));
    // An erase of the lines kept: all above what the pane shows at rest.
    feed(&mut terminal, "\x1b[3J");
    assert_eq!(frame(&mut terminal).picked(), None);
    terminal.pick(Picking::Block(oldest));
    assert_eq!(terminal.latest().frame, None, "it is gone");
    terminal.pick(Picking::Block(newest));
    assert_eq!(frame(&mut terminal).picked(), Some(newest));
}

#[test]
fn behind_a_program_that_has_the_whole_screen_there_is_no_block_to_pick() {
    let (mut terminal, [_, _, _, newest]) = after_three();
    terminal.pick(Picking::Block(newest));
    let _picked = frame(&mut terminal);
    feed(&mut terminal, "\x1b[?1049h");
    assert_eq!(frame(&mut terminal).picked(), None);
    terminal.pick(Picking::Beside(Beside::Above));
    assert_eq!(terminal.latest().frame, None);
    assert_eq!(terminal.last_ended_block(), None);
    feed(&mut terminal, "\x1b[?1049l");
    assert_eq!(
        frame(&mut terminal).picked(),
        Some(newest),
        "it is as it was"
    );
}

#[test]
fn the_newest_block_whose_command_has_ended_is_the_one_above_the_prompt_that_waits() {
    let (terminal, [_, _, third, _]) = after_three();
    assert_eq!(terminal.last_ended_block(), Some(third));
    let mut plain = Terminal::in_pane(PANE, heights(0.0, STRIP), setup().with_nonce(nonce()));
    feed(&mut plain, &prompt());
    assert_eq!(plain.last_ended_block(), None);
}
