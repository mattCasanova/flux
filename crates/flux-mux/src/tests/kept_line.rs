//! One pane: what each door for the user's input tells the terminal
//! of the line the shell's next block runs (`flux-terminal`'s
//! `spans/ran.rs`), and what a failed write leaves.

use std::time::Instant;

use flux_terminal::state::Rerun;

use super::support::{Refuse, done, recording_pane, refusing_pane, sent};
use crate::Pane;

const PROMPT: &[u8] = b"\x1b]133;A\x1b\\$ \x1b]133;B\x1b\\";

/// `line` submitted at a prompt and started by the shell: what its
/// block keeps.
fn kept_after(pane: &mut Pane, line: &str) -> Rerun {
    let now = Instant::now();
    pane.terminal.process_bytes(PROMPT, now);
    assert!(pane.submit(line, now));
    pane.terminal.process_bytes(b"\r\n\x1b]133;C\x1b\\", now);
    pane.terminal.process_bytes(&done(0), now);
    pane.terminal.block_to_rerun()
}

fn line(text: &str) -> Rerun {
    Rerun::Line {
        line: text.to_string(),
        folder: None,
    }
}

/// A submit with a failed write may leave part of itself on the
/// shell's line ("bad" went, its Enter did not, and the shell runs
/// "badgood"), so the next block keeps no line; the one after keeps
/// its own. Wrong build: a failed submit that leaves what waited as
/// it was ("good" is kept).
#[test]
fn after_a_failed_submit_the_next_block_keeps_no_line() {
    for refused in [Refuse::Every, Refuse::Enter] {
        let (mut pane, _, refuse) = refusing_pane(refused);
        pane.terminal.process_bytes(PROMPT, Instant::now());
        assert!(!pane.submit("bad", Instant::now()));
        *refuse.lock().unwrap() = Refuse::Nothing;
        assert_eq!(kept_after(&mut pane, "good"), Rerun::NotKept, "{refused:?}");
        assert_eq!(kept_after(&mut pane, "next"), line("next"), "{refused:?}");
    }
}

/// Keys typed ahead with their Enter, then a submit whose Enter
/// failed: the keys' start may come before the shell reads the
/// submit, which still sits on its line ("ls\r" typed, "atus" went
/// without its Enter; the shell runs `ls`, then "atusnext"). So the
/// command after that start keeps no line either. Wrong builds: a
/// line kept whatever its writes did; kept once it went, before its
/// Enter (the start lets what waits go, and "next" is kept).
#[test]
fn a_failed_submit_after_keys_costs_the_command_after_their_start() {
    let (mut pane, _, refuse) = refusing_pane(Refuse::Nothing);
    let now = Instant::now();
    pane.terminal.process_bytes(PROMPT, now);
    assert!(pane.send(b"ls\r", now));
    *refuse.lock().unwrap() = Refuse::Enter;
    assert!(!pane.submit("atus", now));
    *refuse.lock().unwrap() = Refuse::Nothing;
    pane.terminal.process_bytes(b"\r\n\x1b]133;C\x1b\\", now);
    pane.terminal.process_bytes(&done(0), now);
    assert_eq!(kept_after(&mut pane, "next"), Rerun::NotKept);
    assert_eq!(kept_after(&mut pane, "after"), line("after"));
}

/// A write that fails, whole or part way, leaves what reached the
/// shell's line unknown, whatever its door said before the write:
/// keys or a paste on the alternate screen, whose program may leave
/// what it did not read to the shell, and a Ctrl+C to a running
/// command that never went, so never threw away the keys typed
/// ahead ("ls⏎" runs, then "ls" with the next submit added). The
/// next block keeps no line, the one after its own. Wrong build: a
/// failed write that says nothing ("next" kept each time).
#[test]
fn after_a_failed_write_the_next_block_keeps_no_line() {
    type Door = fn(&mut Pane);
    let doors: [(&str, Door); 3] = [
        ("keys", |p| assert!(!p.send(b":wq\r", Instant::now()))),
        ("a paste", |p| assert!(!p.paste("x", Instant::now()))),
        ("Ctrl+C", |p| assert!(!p.send(b"\x03", Instant::now()))),
    ];
    for (door, fails) in doors {
        let (mut pane, _, refuse) = refusing_pane(Refuse::Nothing);
        let now = Instant::now();
        pane.terminal.process_bytes(PROMPT, now);
        pane.terminal.process_bytes(b"\x1b]133;C\x1b\\", now);
        if door == "Ctrl+C" {
            assert!(pane.send(b"ls\r", now));
        } else {
            pane.terminal.process_bytes(b"\x1b[?1049h", now);
        }
        *refuse.lock().unwrap() = Refuse::Every;
        fails(&mut pane);
        *refuse.lock().unwrap() = Refuse::Nothing;
        pane.terminal.process_bytes(b"\x1b[?1049l", now);
        pane.terminal.process_bytes(&done(0), now);
        assert_eq!(kept_after(&mut pane, "next"), Rerun::NotKept, "{door}");
        assert_eq!(kept_after(&mut pane, "after"), line("after"), "{door}");
    }
}

/// Ctrl+C from the box at a prompt, then zsh's end for it; or sent
/// to a running command, then that command's end.
fn ctrl_c(pane: &mut Pane, running: bool) {
    let now = Instant::now();
    pane.terminal.process_bytes(PROMPT, now);
    if running {
        pane.terminal.process_bytes(b"\x1b]133;C\x1b\\", now);
    }
    assert!(pane.send(b"\x03", now));
    pane.terminal.process_bytes(&done(130), now);
}

/// Every door for the user's input but the submit (keys, a paste,
/// bracketed or not) may leave bytes on the shell's own line: the
/// next block keeps no line. Ctrl+C alone throws that line away: to
/// a running command at once, at a prompt once the shell marks it; a
/// program on the alternate screen reads its own keys. The
/// terminal's answers to a query, and Flux's own setup line, cost
/// nothing. Wrong builds: a door that says nothing (send, paste); a
/// door that does not say which keys went, or that the alternate
/// screen is up (both Ctrl+C doors, the alternate screen); Ctrl+C to
/// a running command taken as at a prompt; an answer or the setup
/// line that costs the next block its line.
#[test]
fn only_the_users_input_costs_the_next_block_its_line() {
    type Door = fn(&mut Pane);
    let doors: [(&str, Door, bool); 8] = [
        ("a key", |p| assert!(p.send(b"\x10", Instant::now())), false),
        ("Ctrl+C at a prompt", |p| ctrl_c(p, false), true),
        ("Ctrl+C to a running command", |p| ctrl_c(p, true), true),
        (
            "the alternate screen",
            |p| {
                p.terminal.process_bytes(b"\x1b[?1049h", Instant::now());
                assert!(p.send(b":q\r", Instant::now()));
                assert!(p.paste("git st", Instant::now()));
                p.terminal.process_bytes(b"\x1b[?1049l", Instant::now());
            },
            true,
        ),
        (
            "a paste",
            |p| assert!(p.paste("git st", Instant::now())),
            false,
        ),
        (
            "a bracketed paste",
            |p| {
                p.terminal.process_bytes(b"\x1b[?2004h", Instant::now());
                assert!(p.paste("git st", Instant::now()));
            },
            false,
        ),
        ("an answer", |p| assert!(p.reply(b"\x1b[?62c")), true),
        (
            "the setup line",
            |p| {
                assert!(p.send_setup(b"source x\r", Instant::now()));
            },
            true,
        ),
    ];
    for (door, open, keeps) in doors {
        let (mut pane, _) = recording_pane(false);
        open(&mut pane);
        let want = if keeps { line("ls") } else { Rerun::NotKept };
        assert_eq!(kept_after(&mut pane, "ls"), want, "{door}");
    }
}

/// Flux's own setup line reaches the shell as it is, and a failed
/// write says so. Wrong build: a setup line that is not sent.
#[test]
fn the_setup_line_reaches_the_shell() {
    let (mut pane, written) = recording_pane(false);
    assert!(pane.send_setup(b"source x\r", Instant::now()));
    assert_eq!(sent(&written), "source x\r");
    let (mut pane, _) = recording_pane(true);
    assert!(!pane.send_setup(b"source x\r", Instant::now()));
}

/// A single line with a control character in it goes raw, and the
/// shell acts on it (a Tab completes, an Esc starts a key): the
/// line it runs is not the one sent. It goes as keys do: no block
/// keeps a line until the next submit; the one after keeps its own.
/// Wrong build: a line kept whatever it holds ("ls\tx" kept).
#[test]
fn a_line_with_a_control_character_is_not_kept() {
    for sent in ["ls\tx", "git \x1bb", "a\x7f"] {
        let (mut pane, _) = recording_pane(false);
        assert_eq!(kept_after(&mut pane, sent), Rerun::NotKept, "{sent:?}");
        assert_eq!(kept_after(&mut pane, "next"), Rerun::NotKept, "{sent:?}");
        assert_eq!(kept_after(&mut pane, "after"), line("after"), "{sent:?}");
    }
    let (mut pane, _) = recording_pane(false);
    assert_eq!(kept_after(&mut pane, "echo é ✓"), line("echo é ✓"));
}

/// Several lines go as one only in a paste the shell asked to have
/// bracketed: then the block keeps them whole. Sent raw they run one
/// by one, and the first block must not keep both. Wrong build: no
/// look at the mode (the block keeps "echo a\necho b").
#[test]
fn several_lines_are_kept_only_when_sent_as_one_paste() {
    for (bracketed, want) in [(false, Rerun::NotKept), (true, line("echo a\necho b"))] {
        let (mut pane, written) = recording_pane(false);
        if bracketed {
            pane.terminal.process_bytes(b"\x1b[?2004h", Instant::now());
        }
        assert_eq!(kept_after(&mut pane, "echo a\necho b"), want, "{bracketed}");
        assert_eq!(sent(&written).contains("\x1b[200~"), bracketed);
    }
}

/// A paste's end marker inside the lines is taken out before they
/// are sent (it would end the paste there), so what the shell gets
/// is not the line submitted: no block keeps it. The submit takes
/// the road of one sent in parts, so the next command keeps none
/// either, a loss pinned here for a case this rare; the one after
/// keeps its own. Wrong build: lines in a paste kept whatever was
/// cut from them.
#[test]
fn lines_whose_paste_end_was_cut_out_are_not_kept() {
    let (mut pane, written) = recording_pane(false);
    pane.terminal.process_bytes(b"\x1b[?2004h", Instant::now());
    let cut = "echo a\n\x1b[201~echo b";
    assert_eq!(kept_after(&mut pane, cut), Rerun::NotKept);
    assert!(!sent(&written).contains("\x1b[201~echo"));
    assert_eq!(kept_after(&mut pane, "ls"), Rerun::NotKept);
    assert_eq!(kept_after(&mut pane, "pwd"), line("pwd"));
}
