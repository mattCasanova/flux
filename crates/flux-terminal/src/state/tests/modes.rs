//! What the shell and the program have said, read back: each mode a
//! program sets, the shell's directory, the last exit code.

use std::path::Path;

use super::*;

type Reading = fn(&TerminalState) -> bool;

const PASTE: Reading = TerminalState::is_bracketed_paste;
const MOUSE: Reading = TerminalState::wants_mouse_reporting;
const WHEEL_AS_KEYS: Reading = TerminalState::alternate_scroll;
const SGR: Reading = TerminalState::sgr_mouse;
const DRAG: Reading = TerminalState::reports_mouse_drag;
const MOTION: Reading = TerminalState::reports_mouse_motion;
const APP_CURSOR: Reading = TerminalState::app_cursor_keys;
const MARKS: Reading = TerminalState::integration_active;

/// Each reading is true once the program (or the shell) has sent
/// what turns it on, and false before, after it is turned off, and
/// for a neighbouring mode.
#[test]
fn each_mode_reads_as_the_program_last_set_it() {
    // (what was sent, the reading, its value)
    let cases: &[(&[u8], Reading, bool)] = &[
        (b"", PASTE, false),
        (b"\x1b[?2004h", PASTE, true),
        (b"\x1b[?2004h\x1b[?2004l", PASTE, false),
        (b"", MOUSE, false),
        (b"\x1b[?1006h", MOUSE, false),
        (b"\x1b[?1000h", MOUSE, true),
        (b"\x1b[?1002h", MOUSE, true),
        (b"\x1b[?1003h", MOUSE, true),
        (b"", WHEEL_AS_KEYS, true),
        (b"\x1b[?1007l", WHEEL_AS_KEYS, false),
        (b"", SGR, false),
        (b"\x1b[?1000h", SGR, false),
        (b"\x1b[?1006h", SGR, true),
        (b"", DRAG, false),
        (b"\x1b[?1000h", DRAG, false),
        (b"\x1b[?1002h", DRAG, true),
        (b"\x1b[?1003h", DRAG, true),
        (b"", MOTION, false),
        (b"\x1b[?1002h", MOTION, false),
        (b"\x1b[?1003h", MOTION, true),
        (b"", APP_CURSOR, false),
        (b"\x1b[?2004h", APP_CURSOR, false),
        (b"\x1b[?1h", APP_CURSOR, true),
        (b"plain text\r\n", MARKS, false),
        (A, MARKS, true),
    ];
    for (at, &(sent, reading, want)) in cases.iter().enumerate() {
        let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
        state.feed(sent);
        assert_eq!(reading(&state), want, "case {at}: {sent:?}");
    }
}

/// The directory is the one the shell last named (OSC 7) and the
/// exit code the one its last command ended with; neither is known
/// before the shell has said.
#[test]
fn the_directory_and_exit_code_are_what_the_shell_last_said() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    assert_eq!((state.cwd(), state.last_exit_code()), (None, None));
    state.feed(b"\x1b]7;file://localhost/tmp/x\x07");
    cycle(&mut state, "$ ", "false", &[], 3);
    assert_eq!(
        (state.cwd(), state.last_exit_code()),
        (Some(Path::new("/tmp/x")), Some(3))
    );
    state.feed(b"\x1b]7;file://localhost/home\x07");
    cycle(&mut state, "$ ", "true", &[], 0);
    assert_eq!(
        (state.cwd(), state.last_exit_code()),
        (Some(Path::new("/home")), Some(0))
    );
}
