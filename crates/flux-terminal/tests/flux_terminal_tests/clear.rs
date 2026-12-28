// The pane's own clear, down to its shell's prompt.

use flux_math::RowsUp;
use flux_paneframe::{Beside, NoClear, Picking};
use flux_terminal::Terminal;

use crate::helpers::{setup, terminal};
use crate::marks::nonce;
use crate::strips::{PANE, STRIP, at, feed, frame, heights, prompt, ran, shown, start};

fn marked() -> Terminal {
    Terminal::in_pane(PANE, heights(0.0, STRIP), setup().with_nonce(nonce()))
}

// Three commands of nine rows each, and the prompt after them.
fn after_three() -> Terminal {
    let mut terminal = marked();
    feed(&mut terminal, &[ran(9), ran(9), ran(9), prompt()].concat());
    let _first = frame(&mut terminal);
    terminal
}

fn scrolls_up(terminal: &mut Terminal) -> bool {
    terminal.scroll(RowsUp::new(3.0));
    terminal.latest().frame.is_some()
}

#[test]
fn a_clear_leaves_the_prompt_alone_at_the_pane_s_top_and_nothing_to_scroll_to() {
    let mut terminal = after_three();
    assert!(terminal.blocks().count() > 1);
    assert!(terminal.last_ended_block().is_some());
    assert_eq!(terminal.clear(), Ok(()));
    assert_eq!(shown(&frame(&mut terminal)), at([("-", 0.0), (">", 1.5)]));
    assert_eq!(terminal.blocks().count(), 1, "the prompt's alone");
    assert_eq!(terminal.last_ended_block(), None);
    assert!(!scrolls_up(&mut terminal), "no line is kept");
    assert_eq!(terminal.clear(), Ok(()), "a second clears nothing more");
    assert_eq!(shown(&frame(&mut terminal)), at([("-", 0.0), (">", 1.5)]));
}

#[test]
fn a_view_scrolled_a_block_picked_and_a_selection_go_with_what_was_cleared() {
    let mut terminal = after_three();
    terminal.pick(Picking::Beside(Beside::Above));
    terminal.pick(Picking::Beside(Beside::Above));
    let picked = frame(&mut terminal);
    assert!(picked.picked().is_some());
    assert!(picked.through().is_some(), "the view is scrolled");
    assert_eq!(terminal.clear(), Ok(()));
    let cleared = frame(&mut terminal);
    assert_eq!(cleared.picked(), None);
    assert_eq!(cleared.through(), None, "at rest");
    assert_eq!(terminal.selected_text(), None);
}

#[test]
fn the_prompts_left_by_lines_entered_empty_go_too() {
    let mut terminal = marked();
    let entered = [&prompt(), "\r\n"].concat();
    feed(&mut terminal, &[&*entered, &*entered, &*prompt()].concat());
    assert!(
        frame(&mut terminal).strips().len() > 1,
        "each has its strip"
    );
    assert_eq!(terminal.blocks().count(), 3);
    assert_eq!(terminal.clear(), Ok(()));
    assert_eq!(shown(&frame(&mut terminal)), at([("-", 0.0), (">", 1.5)]));
    assert_eq!(terminal.blocks().count(), 1);
}

#[test]
fn a_command_run_after_a_clear_is_cut_into_its_block_as_ever() {
    let mut terminal = after_three();
    assert_eq!(terminal.clear(), Ok(()));
    feed(&mut terminal, &["cmd\r\n", &start(), "out\r\n"].concat());
    let running = frame(&mut terminal);
    assert_eq!(
        shown(&running),
        at([("-", 0.0), ("> cmd", 1.5), ("out", 2.5)])
    );
    feed(
        &mut terminal,
        &[&*crate::input_box::ends(), &*prompt()].concat(),
    );
    assert!(terminal.last_ended_block().is_some());
    let commands = terminal.blocks().filter(|block| block.command().is_some());
    assert_eq!(commands.count(), 1, "the one run since");
}

#[test]
fn nothing_is_cleared_while_a_command_runs_or_a_program_has_the_screen() {
    let mut running = after_three();
    feed(&mut running, &["cmd\r\n", &start(), "out\r\n"].concat());
    let was = shown(&frame(&mut running));
    assert_eq!(running.clear(), Err(NoClear::CommandRuns));
    assert_eq!(running.latest().frame, None, "nothing changed");
    feed(&mut running, "more\r\n");
    assert_ne!(shown(&frame(&mut running)), was, "and it writes on");
    assert!(scrolls_up(&mut running), "the lines kept are there still");

    feed(&mut running, "\x1b[?1049hvim");
    let _alternate = frame(&mut running);
    assert_eq!(running.clear(), Err(NoClear::FullScreen));
    assert_eq!(running.latest().frame, None);
}

#[test]
fn nothing_is_cleared_where_the_shell_is_at_no_prompt_it_marked() {
    let mut fresh = marked();
    feed(&mut fresh, "a banner\r\n");
    assert_eq!(fresh.clear(), Err(NoClear::NoPrompt), "none yet");

    let mut plain = terminal(PANE);
    feed(&mut plain, "one\r\ntwo\r\n$ ");
    let was = frame(&mut plain);
    assert_eq!(plain.clear(), Err(NoClear::NoPrompt), "it sends no marks");
    assert_eq!(plain.latest().frame, None);
    assert_eq!(was.rows().len(), usize::from(PANE.rows));
}
