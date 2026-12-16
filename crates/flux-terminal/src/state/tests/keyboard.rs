//! The keyboard-mode stack: how deep it may get, and which of the
//! shell's marks take a mode off.

use super::*;

const PUSH: &[u8] = b"\x1b[>1u";
const POP: &[u8] = b"\x1b[<u";

/// A program's stack of keyboard modes holds 32 and no more: the
/// 32nd push is kept, each one after it is taken back, and the
/// count stays at 32 however many come.
#[test]
fn the_keyboard_stack_holds_thirty_two_modes_and_no_more() {
    for pushes in [32, 33, 200] {
        let mut state = at_prompt(80, 1000);
        state.feed(b"claude\r\n");
        state.feed(C);
        state.feed(&PUSH.repeat(pushes));
        assert_eq!(state.keyboard_depth, [32, 0], "{pushes} pushes");
        state.feed(&POP.repeat(31));
        let after_31 = state.keyboard_asked().tell_apart;
        state.feed(POP);
        assert_eq!(
            (
                after_31,
                state.keyboard_asked().tell_apart,
                state.keyboard_depth
            ),
            (true, false, [0, 0]),
            "{pushes} pushes"
        );
    }
}

/// A keyboard mode on the main screen is taken off by a command's
/// end and by a new prompt, and by no other mark.
#[test]
fn only_a_commands_end_or_a_new_prompt_takes_a_keyboard_mode_off() {
    // (the mark, the mode is still on after it)
    let cases: [(&[u8], bool); 4] = [(B, true), (C, true), (&d(0), false), (A, false)];
    for (mark, stays) in cases {
        let mut state = at_prompt(80, 1000);
        state.feed(b"claude\r\n");
        state.feed(PUSH);
        state.feed(mark);
        assert_eq!(state.keyboard_asked().tell_apart, stays, "{mark:?}");
    }
}

/// A mark that goes by under a full-screen program takes nothing
/// off: not that program's mode, and not the one left on the main
/// screen, which is taken off at the next prompt there.
#[test]
fn a_mark_under_a_full_screen_program_leaves_both_screens_modes_on() {
    let mut state = at_prompt(80, 1000);
    state.feed(b"claude\r\n");
    state.feed(C);
    state.feed(PUSH);
    state.feed(b"\x1b[?1049h");
    state.feed(PUSH);
    state.feed(&d(0));
    state.feed(A);
    let under = (state.keyboard_asked().tell_apart, state.keyboard_depth);
    state.feed(b"\x1b[?1049l");
    let back = (state.keyboard_asked().tell_apart, state.keyboard_depth);
    state.feed(A);
    let at_prompt = (state.keyboard_asked().tell_apart, state.keyboard_depth);
    assert_eq!(
        (under, back, at_prompt),
        ((true, [1, 1]), (true, [1, 1]), (false, [0, 1]))
    );
}
