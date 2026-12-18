//! The dots under the pointer, as the snapshot handed to the renderer
//! paints them: where the pointer goes, what covers the pane, what
//! moves the pane under a still pointer, and how many frames each asks
//! for. Each test names the wrong build it fails on.

use flux_types::Wheel;

use crate::keys::Action;

use super::block_menu::{ran, shell_prints};
use super::rerun::submit;
use super::shared::split_app;
use super::test_app::{RUNNING, TestApp, finished};

impl TestApp {
    /// How many frames `what` asks for.
    fn frames_asked(&mut self, what: impl FnOnce(&mut Self)) -> usize {
        let before = self.app.view.redraws_asked.get();
        what(self);
        self.app.view.redraws_asked.get() - before
    }

    /// The row the focused pane's snapshot painted the dots on.
    fn dots_row(&self) -> Option<usize> {
        self.dots().map(|(row, _, _)| row)
    }
}

/// The pointer coming onto a block paints its dots and asks for one
/// frame more than a move within the pane that changes nothing; a move
/// within the block asks for none more. Wrong builds: no frame for the
/// dots (they show a move late); a frame for every move.
#[test]
fn the_pointer_onto_a_block_asks_for_one_frame() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one", "two"]);
    let header = t.row_of("$ echo one");
    let blank = t.row_of("$ echo one") + 4;
    let (x, y) = t.cell_center(blank, 5);
    t.move_to(x, y);
    let (to_x, to_y) = t.cell_center(blank, 9);
    let still = t.frames_asked(|t| t.move_to(to_x, to_y));
    let (x, y) = t.cell_center(header + 1, 2);
    let onto = t.frames_asked(|t| t.move_to(x, y));
    let dots = t.dots_row();
    let (x, y) = t.cell_center(header + 2, 3);
    let within = t.frames_asked(|t| t.move_to(x, y));
    assert_eq!((onto, within, dots), (still + 1, still, Some(header)));
}

/// The pointer leaving the window takes the dots away, and asks for
/// the one frame that shows it; a popup opened by key over a still
/// pointer takes them away in the frame it asks for anyway: as many as
/// with the pointer on the blank space over the output. Wrong builds: dots left after the
/// pointer has gone, or under the palette; a frame more for the
/// palette.
#[test]
fn the_dots_go_when_the_pointer_leaves_or_the_palette_opens() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one"]);
    let cols = t.app.term.terminal().unwrap().cols();
    let header = t.row_of("$ echo one");
    let on_header = t.cell_center(header, cols - 3);
    let pane = t.app.term.mux.focused_pane().unwrap();
    let blank = (
        on_header.0,
        f64::from(pane.viewport.y + pane.grid_inset) + 1.0,
    );
    let mut asked = Vec::new();
    for (x, y) in [blank, on_header] {
        t.move_to(x, y);
        asked.push(t.frames_asked(|t| t.act(Action::CommandPalette)));
        asked.push(t.dots_row().unwrap_or(usize::MAX));
        t.act(Action::CommandPalette);
        t.move_to(x, y);
    }
    let before_leaving = t.dots_row();
    let left = t.frames_asked(|t| t.app.on_cursor_left());
    assert_eq!(
        (asked[2], asked[3], before_leaving, left, t.dots_row()),
        (asked[0], usize::MAX, Some(header), 1, None)
    );
}

/// The wheel scrolls the view under a still pointer: the dots move to
/// the block now under it in the frame the scroll asks for, and no
/// frame more is asked. Wrong build: the dots left on the block that
/// was under the pointer before.
#[test]
fn the_wheel_moves_the_dots_with_the_block_under_a_still_pointer() {
    let Some(mut t) = TestApp::new() else { return };
    let rows = t.app.term.terminal().unwrap().rows();
    for i in 0..rows * 2 {
        ran(&mut t, 0, &format!("echo {i}"), &[]);
    }
    let (x, y) = t.cell_center(rows / 2, 2);
    t.move_to(x, y);
    let before = t.app.term.terminal().unwrap().hovered_block();
    let frames = t.frames_asked(|t| {
        t.app.on_mouse_wheel(Wheel::Lines(0.0, 3.0));
    });
    let after = t.app.term.terminal().unwrap().hovered_block();
    let row_now = t.app.pixel_to_cell(flux_types::Place::new(x, y));
    let under = row_now.and_then(|cell| t.app.term.terminal().unwrap().block_at_row(cell.row));
    assert!(before.is_some() && after != before, "{before:?} {after:?}");
    assert_eq!((after, frames), (under, 1));
}

/// Output arrives under a still pointer, in a pane not yet full: the
/// rows move up (the bottom anchor gives way), and the dots move to the
/// block now under the pointer in the frame the output asks for. Wrong
/// build: the hover worked out with where the rows were before.
#[test]
fn output_moves_the_dots_with_the_block_under_a_still_pointer() {
    let Some(mut t) = TestApp::new() else { return };
    for i in 0..4 {
        ran(&mut t, 0, &format!("echo {i}"), &[]);
    }
    t.hover_block("echo 1");
    let before = t.app.term.terminal().unwrap().hovered_block();
    let at = t.app.mouse.last_cursor_pos;
    ran(&mut t, 0, "echo 4", &[]);
    let after = t.app.term.terminal().unwrap().hovered_block();
    let row_now = t.app.pixel_to_cell(at);
    let under = row_now.and_then(|cell| t.app.term.terminal().unwrap().block_at_row(cell.row));
    assert!(before.is_some() && after != before, "{before:?} {after:?}");
    assert_eq!(after, under);
}

/// Two panes show blocks; the pointer moves from one to the other: the
/// dots follow it, and the first pane's are gone in the same frame.
/// Wrong build: the dots left in the pane the pointer left.
#[test]
fn the_dots_follow_the_pointer_from_pane_to_pane() {
    let Some(mut t) = split_app() else { return };
    shell_prints(&mut t, 0, "left", &["from the left"]);
    shell_prints(&mut t, 1, "right", &["from the right"]);
    let (left, _) = t.pane_place(0);
    let (right, _) = t.pane_place(1);
    let row = t.row_of("from the right");
    let (x, y) = t.cell_center_in(left, row, 2);
    t.move_to(x, y);
    let painted = |t: &TestApp| {
        let tab = t.app.term.mux.focused_tab().unwrap();
        tab.root
            .panes()
            .iter()
            .map(|pane| pane.terminal.dots().is_some())
            .collect::<Vec<_>>()
    };
    let first = painted(&t);
    let (x, y) = t.cell_center_in(right, row, 2);
    let frames = t.frames_asked(|t| t.move_to(x, y));
    assert_eq!(
        (first, painted(&t), frames),
        (vec![true, false], vec![false, true], 1)
    );
}

/// A prompt Flux heads: a blank row, then the marks and nothing between.
const NO_PROMPT: &[u8] = b"\r\n\x1b]133;A\x1b\\\x1b]133;B\x1b\\";

/// One tab whose shell is at a prompt Flux heads, so the first block
/// has a blank row over its command.
fn app_at_a_headed_prompt() -> Option<TestApp> {
    let mut t = TestApp::bare()?;
    t.app.new_tab();
    t.feed(0, NO_PROMPT);
    Some(t)
}

/// `echo one` run at that prompt, then the shell back at the next one.
fn echo_one(t: &mut TestApp) {
    submit(t, "echo one");
    t.feed(0, b"echo one\r\n");
    t.feed(0, RUNNING);
    t.feed(0, b"one\r\n");
    t.feed(0, &finished(0));
    t.feed(0, NO_PROMPT);
}

/// The dots of a block Flux heads stay while the pointer is on its
/// output, on the command, and on the heading the dots are painted
/// on, and a press there opens the menu. Wrong build: the dots gone
/// on the command or on the heading, so they cannot be clicked.
#[test]
fn the_dots_stay_on_the_command_of_a_block_flux_heads() {
    let Some(mut t) = app_at_a_headed_prompt() else {
        return;
    };
    echo_one(&mut t);
    let command = t.row_of("echo one");
    let output = t.row_of("one");
    let heading = command - 1;
    let mut seen = Vec::new();
    for row in [output, command, heading] {
        let (x, y) = t.cell_center(row, 2);
        t.move_to(x, y);
        seen.push(t.dots());
    }
    let cols = t.app.term.terminal().unwrap().cols();
    let dots = Some((heading, cols - 1, false));
    assert_eq!(seen, vec![dots, dots, dots]);
    let (x, y) = t.dots_center();
    t.click(x, y);
    assert_eq!(t.block_menu(), Some("dots"));
}
