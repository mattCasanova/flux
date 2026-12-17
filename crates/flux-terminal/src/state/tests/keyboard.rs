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

const ALT_ON: &[u8] = b"\x1b[?1049h";
const ALT_OFF: &[u8] = b"\x1b[?1049l";
/// `CSI = n u`: set the keyboard mode to `n`, with no push.
const SET_1: &[u8] = b"\x1b[=1u";
const SET_5: &[u8] = b"\x1b[=5u";
/// `CSI > 3 u`: push mode 3.
const PUSH_3: &[u8] = b"\x1b[>3u";

fn prompt() -> Vec<u8> {
    [A, b"$ ", B].concat()
}

/// The keyboard mode in force, as the number a program sets it
/// with, and how deep the main screen's stack is.
fn keyboard(state: &TerminalState) -> (u32, u16) {
    use alacritty_terminal::term::TermMode;
    let flags = [
        (TermMode::DISAMBIGUATE_ESC_CODES, 1),
        (TermMode::REPORT_EVENT_TYPES, 2),
        (TermMode::REPORT_ALTERNATE_KEYS, 4),
        (TermMode::REPORT_ALL_KEYS_AS_ESC, 8),
        (TermMode::REPORT_ASSOCIATED_TEXT, 16),
    ];
    let mode = *state.term.mode();
    let number = flags
        .iter()
        .filter(|(flag, _)| mode.contains(*flag))
        .map(|(_, n)| n)
        .sum();
    (number, state.keyboard_depth[0])
}

/// Feed each of `steps` to a new terminal; the keyboard after each.
fn keyboard_after(steps: &[&[u8]]) -> Vec<(u32, u16)> {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    steps
        .iter()
        .map(|bytes| {
            state.feed(bytes);
            keyboard(&state)
        })
        .collect()
}

/// A keyboard mode a program left on is undone when its command
/// ends: the keyboard is put back as it was when the command
/// started, whether the program pushed a mode or set one with no
/// push (`CSI = 1 u`), and at a new prompt if the command's end was
/// never said.
#[test]
fn the_keyboard_is_put_back_as_it_was_when_the_command_started() {
    let (prompt, end) = (prompt(), d(0));
    assert_eq!(
        keyboard_after(&[&prompt, C, PUSH, &end]),
        [(0, 0), (0, 0), (1, 1), (0, 0)],
        "pushed"
    );
    assert_eq!(
        keyboard_after(&[&prompt, C, SET_1, &end]),
        [(0, 0), (0, 0), (1, 0), (0, 0)],
        "set with no push"
    );
    assert_eq!(
        keyboard_after(&[&prompt, SET_5, C, SET_1, A]),
        [(0, 0), (5, 0), (5, 0), (1, 0), (5, 0)],
        "the program died: a prompt, and no end said"
    );
    // Every flag is put back, not only the first.
    assert_eq!(
        keyboard_after(&[b"\x1b[=31u", C, b"\x1b[=0u", &end]),
        [(31, 0), (31, 0), (0, 0), (31, 0)]
    );
}

/// A mode the shell set for its own prompt (fish sets `CSI = 5 u`
/// once, and never again) is the keyboard as a command finds it: it
/// is there again after the command, whatever the program did, and
/// after every command that follows.
#[test]
fn a_shells_own_keyboard_mode_outlives_every_command() {
    let (prompt, end) = (prompt(), d(0));
    let mut steps: Vec<&[u8]> = vec![&prompt, SET_5];
    for _ in 0..11 {
        steps.extend([C, &end, &prompt]);
    }
    let mut want = vec![(5, 0); steps.len()];
    want[0] = (0, 0);
    assert_eq!(keyboard_after(&steps), want, "eleven commands");
    assert_eq!(
        keyboard_after(&[&prompt, SET_5, C, SET_1, &end]),
        [(0, 0), (5, 0), (5, 0), (1, 0), (5, 0)],
        "the program set its own"
    );
    assert_eq!(
        keyboard_after(&[&prompt, SET_5, C, PUSH, PUSH_3, &end]),
        [(0, 0), (5, 0), (5, 0), (1, 1), (3, 2), (5, 0)],
        "the program pushed twice and popped nothing"
    );
    // Only the program's own pushes are popped: what the shell
    // pushed under them is still there for the shell to pop.
    assert_eq!(
        keyboard_after(&[b"\x1b[>5u", PUSH_3, C, PUSH, &end, POP]),
        [(5, 1), (3, 2), (3, 2), (1, 3), (3, 2), (5, 1)]
    );
    // A shell that pushes its mode (fish 4.0.0), and a program that
    // pops more than it pushed: the stack is as deep again.
    assert_eq!(
        keyboard_after(&[&prompt, b"\x1b[>5u", C, POP, &end]),
        [(0, 0), (5, 1), (5, 1), (0, 0), (5, 1)]
    );
}

/// Nothing is touched where no command's start was seen: a prompt
/// drawn again, a shell that marks no command, an end with no start.
#[test]
fn with_no_command_started_the_keyboard_is_left_alone() {
    let (prompt, end) = (prompt(), d(0));
    assert_eq!(
        keyboard_after(&[&prompt, SET_5, &prompt, &prompt]),
        [(0, 0), (5, 0), (5, 0), (5, 0)],
        "the prompt drawn again"
    );
    assert_eq!(
        keyboard_after(&[SET_1, PUSH_3, &end, A, B]),
        [(1, 0), (3, 1), (3, 1), (3, 1), (3, 1)],
        "an end and a prompt, and no start"
    );
}

/// The alternate screen's keyboard is its own and is left alone,
/// marks and all. The main screen's is put back once the main
/// screen is in front again: at the command's end, or at the next
/// prompt if the end was said under the alternate screen.
#[test]
fn the_keyboard_is_put_back_on_the_main_screen_only() {
    let (prompt, end) = (prompt(), d(0));
    assert_eq!(
        keyboard_after(&[&prompt, SET_5, C, ALT_ON, SET_1, &end, A, ALT_OFF, A]),
        [
            (0, 0),
            (5, 0),
            (5, 0),
            (0, 0),
            (1, 0),
            (1, 0),
            (1, 0),
            (0, 0),
            (5, 0)
        ],
        "the end said under the alternate screen"
    );
    assert_eq!(
        keyboard_after(&[&prompt, SET_5, C, ALT_ON, SET_1, ALT_OFF, &end]),
        [(0, 0), (5, 0), (5, 0), (0, 0), (1, 0), (0, 0), (5, 0)],
        "the end said after it"
    );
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

/// A full reset (`ESC c`) forgets the keyboard a command started
/// with: the reset is what the keyboard is now, and the command's
/// end, or the next prompt, puts nothing from before it back.
#[test]
fn a_full_reset_forgets_the_keyboard_the_command_started_with() {
    const RIS: &[u8] = b"\x1bc";
    let (prompt, end) = (prompt(), d(0));
    assert_eq!(
        keyboard_after(&[&prompt, SET_5, C, RIS, &end]),
        [(0, 0), (5, 0), (5, 0), (0, 0), (0, 0)],
        "set, then the command ended"
    );
    assert_eq!(
        keyboard_after(&[b"\x1b[>5u", C, PUSH_3, RIS, A]),
        [(5, 1), (5, 1), (3, 2), (0, 0), (0, 0)],
        "pushed, then a prompt with no end said"
    );
    // The command after the reset is remembered as any other.
    assert_eq!(
        keyboard_after(&[&prompt, SET_5, C, RIS, &end, C, SET_1, &end]),
        [
            (0, 0),
            (5, 0),
            (5, 0),
            (0, 0),
            (0, 0),
            (0, 0),
            (1, 0),
            (0, 0)
        ],
        "the next command"
    );
}
