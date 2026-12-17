//! Which of the user's keys cost a block its line: keys typed to a
//! running command or sent from the box at a prompt, a paste, and
//! Ctrl+C, which throws away what waited. Each test names the wrong
//! build it fails on.

use super::rerun::{blocks, kept, line, prompt, ran};
use super::*;
use crate::spans::Ran;

/// Which of the user's keys, sent while `sleep 3` runs, cost the
/// command after it its line. Keys on the main screen may sit on
/// the shell's line; Ctrl+C alone throws them away, as the
/// terminal's interrupt key flushes its input; a program on the
/// alternate screen reads its own. Wrong builds: `keys_sent` or
/// `paste_sent` doing nothing (keys typed ahead, a paste); Ctrl+C
/// like any key, or taken as at a prompt (keys then Ctrl+C); Ctrl+C
/// found anywhere in the keys (Ctrl+C with more); the alternate
/// screen not asked (`:wq` under it).
#[test]
fn keys_cost_the_next_command_its_line_unless_thrown_away() {
    type Keys = fn(&mut TerminalState);
    let roads: [(&str, Keys, Rerun); 6] = [
        (
            "keys typed ahead",
            |s| s.keys_sent(b"git st"),
            Rerun::NotKept,
        ),
        ("a paste", TerminalState::paste_sent, Rerun::NotKept),
        (
            "keys then Ctrl+C",
            |s| {
                s.keys_sent(b"git st");
                s.keys_sent(b"\x03");
            },
            line("ls"),
        ),
        (
            "Ctrl+C then a key",
            |s| {
                s.keys_sent(b"\x03");
                s.keys_sent(b"x");
            },
            Rerun::NotKept,
        ),
        (
            "Ctrl+C with more",
            |s| s.keys_sent(b"\x03x"),
            Rerun::NotKept,
        ),
        (
            ":wq under the alternate screen",
            |s| {
                s.feed(b"\x1b[?1049h");
                s.keys_sent(b":wq\r");
                s.paste_sent();
                s.feed(b"\x1b[?1049l");
            },
            line("ls"),
        ),
    ];
    for (road, keys, want) in roads {
        let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
        prompt(&mut state);
        state.submitted("sleep 3");
        state.feed(C);
        keys(&mut state);
        state.feed(&d(0));
        ran(&mut state, "ls", &[]);
        assert_eq!(state.block_to_rerun(), want, "{road}");
    }
}

/// A key from the box at a prompt (Ctrl+P recalls a line the submit
/// is added to) costs the next command its line, and so does one
/// after a line bash dropped (`!nosuch`; Ctrl+O then starts a
/// command). Wrong build: `keys_sent` doing nothing (the blocks keep
/// "two" and "!nosuch").
#[test]
fn a_key_at_the_prompt_costs_the_next_command_its_line() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    prompt(&mut state);
    state.keys_sent(b"\x10");
    state.submitted("two");
    state.feed(C);
    assert_eq!(state.tracker.entries().last().unwrap().ran, Ran::NotKept);
    state.feed(&d(0));
    prompt(&mut state);
    state.submitted("!nosuch");
    state.feed(b"!nosuch\r\nevent not found\r\n");
    prompt(&mut state);
    state.keys_sent(b"\x0f");
    state.feed(C);
    state.feed(&d(0));
    prompt(&mut state);
    assert_eq!(state.block_to_rerun(), Rerun::NotKept);
}

/// Ctrl+L alone from the box at a prompt has the shell draw its
/// prompt again, its line as it was (`A B`): a line sent before it
/// is still kept by its start. Not so Ctrl+L to a running command,
/// which may read it, nor Ctrl+L with more, Esc or Ctrl+D: those may
/// sit on the shell's line. Wrong builds: Ctrl+L as any key ("ls" not
/// kept); Ctrl+L left alone wherever it goes, or found anywhere in
/// the keys ("pwd" kept).
#[test]
fn ctrl_l_at_a_prompt_leaves_a_line_waiting() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    prompt(&mut state);
    state.submitted("ls");
    state.keys_sent(b"\x0c");
    prompt(&mut state);
    state.feed(C);
    state.feed(&d(0));
    assert_eq!(state.block_to_rerun(), line("ls"));
    for keys in [&b"\x0cx"[..], b"\x1b", b"\x04"] {
        let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
        prompt(&mut state);
        state.keys_sent(keys);
        ran(&mut state, "pwd", &[]);
        assert_eq!(state.block_to_rerun(), Rerun::NotKept, "{keys:?}");
    }
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    prompt(&mut state);
    state.submitted("cat");
    state.feed(C);
    state.keys_sent(b"\x0c");
    state.feed(&d(0));
    ran(&mut state, "pwd", &[]);
    assert_eq!(state.block_to_rerun(), Rerun::NotKept);
}

/// Ctrl+C from the box at a prompt: the shell throws its line away,
/// a line Ctrl+P recalled with it, and marks that (bash with a start
/// and an end, zsh with an end alone). A line sent before those marks
/// is lost, never kept by bash's start; once they are in, the next
/// line is kept. Wrong builds: Ctrl+C at a prompt letting what waits
/// go, as it does sent to a running command (bash's `^C` block keeps
/// "ls"); Ctrl+C at a prompt taken as any key ("pwd" is not kept).
#[test]
fn ctrl_c_at_a_prompt_waits_for_the_shells_marks() {
    for bash in [true, false] {
        let interrupted = |state: &mut TerminalState| {
            state.feed(b"^C\r\n");
            if bash {
                state.feed(C);
            }
            state.feed(&d(130));
            prompt(state);
        };
        let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
        prompt(&mut state);
        state.keys_sent(b"\x10");
        state.keys_sent(b"\x03");
        state.submitted("ls");
        interrupted(&mut state);
        state.feed(b"ls\r\n");
        state.feed(C);
        state.feed(&d(0));
        let kept_ls = state.tracker.entries().any(|e| e.ran == kept("ls"));
        assert!(!kept_ls, "bash {bash}: {:?}", blocks(&state));
        prompt(&mut state);
        state.keys_sent(b"\x10");
        state.keys_sent(b"\x03");
        interrupted(&mut state);
        state.submitted("pwd");
        state.feed(b"pwd\r\n");
        state.feed(C);
        state.feed(&d(0));
        assert_eq!(state.block_to_rerun(), line("pwd"), "bash {bash}");
    }
}

/// A submit sent in parts, or a write that failed part way, may
/// leave keys on the shell's line: the next command runs with them
/// in front and keeps no line; the one after keeps its own. A failed
/// write on the alternate screen counts too, since the program may
/// quit and leave what it did not read to the shell. Wrong builds:
/// `submitted_in_parts` or `write_failed` doing nothing, or the
/// latter asking the alternate screen ("ls" kept).
#[test]
fn a_submit_in_parts_or_a_failed_write_costs_the_next_command_its_line() {
    type Door = fn(&mut TerminalState);
    let roads: [(&str, Door); 3] = [
        ("in parts", TerminalState::submitted_in_parts),
        ("a failed write", TerminalState::write_failed),
        ("a failed write under the alternate screen", |s| {
            s.feed(b"\x1b[?1049h");
            s.write_failed();
            s.feed(b"\x1b[?1049l");
        }),
    ];
    for (road, door) in roads {
        let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
        prompt(&mut state);
        door(&mut state);
        state.submitted("ls");
        state.feed(C);
        state.feed(&d(0));
        assert_eq!(state.block_to_rerun(), Rerun::NotKept, "{road}");
        ran(&mut state, "pwd", &[]);
        assert_eq!(state.block_to_rerun(), line("pwd"), "{road}");
    }
}
