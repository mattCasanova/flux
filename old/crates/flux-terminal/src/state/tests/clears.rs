//! Clearing the screen: where the view starts again afterwards.

use super::*;

/// A clear keeps a block in view only for the command that is
/// running it. At an idle prompt (Ctrl-L), or after a command has
/// ended, nothing from before the clear stays: the view starts at
/// the cleared screen's top row.
#[test]
fn a_clear_with_no_command_running_starts_the_view_at_the_new_screen() {
    // (what is on the screen, the rows a clear pushes into history)
    let idle: &[&[u8]] = &[b"one\r\ntwo\r\nthree\r\n", A, b"$ ", B];
    let ended: &[&[u8]] = &[A, b"$ ", B, b"ls\r\n", C, b"a\r\n", &d(0)];
    for (before, pushed) in [(idle, 4), (ended, 2)] {
        let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
        for bytes in before {
            state.feed(bytes);
        }
        state.feed(b"\x1b[H\x1b[2J");
        assert_eq!(
            (state.view_floor, state.screen_top()),
            (pushed, pushed),
            "after {before:?}"
        );
    }
}
