//! One pane: telling working from waiting, and what reaches the
//! shell on send, paste, submit and resize.

use std::time::Instant;

use flux_terminal::state::Rerun;

use super::support::{
    RUN, Refuse, done, mux_with_tabs, recording_pane, recording_pty, refusing_pane, seed, sent,
};
use crate::{Activity, ECHO_WINDOW, NAME_SETTLE, Pane, QUIET_AFTER, activity};

#[test]
fn activity_needs_all_three_to_call_a_program_waiting() {
    use std::time::Duration;
    let long = Some(QUIET_AFTER + Duration::from_millis(1));
    let short = Some(QUIET_AFTER.checked_sub(Duration::from_millis(1)).unwrap());
    // At a prompt nothing else matters.
    assert_eq!(activity(false, true, long), Activity::AtPrompt);
    // An agent or editor that has gone quiet: waiting.
    assert_eq!(activity(true, true, long), Activity::Waiting);
    assert_eq!(activity(true, true, Some(QUIET_AFTER)), Activity::Waiting);
    assert_eq!(activity(true, true, None), Activity::Waiting);
    // Still talking: working.
    assert_eq!(activity(true, true, short), Activity::Working);
    // A build that prints nothing for a minute is not waiting on
    // you — it never asked for keys.
    assert_eq!(activity(true, false, long), Activity::Working);
    assert_eq!(activity(true, false, None), Activity::Working);
}

#[test]
fn the_sidebar_wakes_for_the_name_then_for_quiet_and_only_while_running() {
    use std::time::Duration;
    let (mut pane, _) = recording_pane(false);
    let now = Instant::now();
    pane.note_output(now);
    assert_eq!(pane.next_sidebar_change(now), None, "at a prompt");

    pane.terminal.process_bytes(RUN, now);
    assert_eq!(pane.next_sidebar_change(now), Some(now + NAME_SETTLE));
    let named = now + NAME_SETTLE + Duration::from_millis(1);
    assert_eq!(pane.next_sidebar_change(named), Some(now + QUIET_AFTER));
    let later = now + QUIET_AFTER + Duration::from_millis(1);
    assert_eq!(pane.next_sidebar_change(later), None, "already quiet");

    // The fake PTY is not in raw mode, so this pane is working.
    assert_eq!(pane.activity(later), Activity::Working);
    pane.terminal.process_bytes(&done(0), later);
    assert_eq!(pane.activity(later), Activity::AtPrompt);

    let (mut fresh, _) = recording_pane(false);
    fresh.terminal.process_bytes(RUN, now);
    assert_eq!(fresh.next_sidebar_change(now), None, "never wrote");
}

/// The everyday case: sit at a prompt, type `sleep 100`, Enter.
/// The shell's "command started" marker comes back as the answer
/// to Enter — not activity, but it must still schedule the look-up
/// that names the program.
#[test]
fn a_silent_command_started_with_enter_still_gets_its_name_looked_up() {
    use std::time::Duration;
    let (mut pane, _) = recording_pane(false);
    let prompt = Instant::now();
    pane.note_output(prompt);

    // Ten seconds at the prompt, then Enter and the shell's answer.
    let enter = prompt + Duration::from_secs(10);
    pane.last_input = Some(enter);
    pane.terminal.process_bytes(RUN, enter);
    let answer = enter + Duration::from_millis(20);
    pane.note_output(answer);

    assert_eq!(pane.last_output, Some(prompt), "the answer is not activity");
    assert_eq!(
        pane.next_sidebar_change(answer),
        Some(answer + NAME_SETTLE),
        "but the name look-up is scheduled"
    );
    let after = answer + NAME_SETTLE + Duration::from_millis(1);
    assert_eq!(pane.next_sidebar_change(after), None);
}

/// Typing into vim or an idle agent must not make it look busy:
/// the echo of your own keys is not the program working.
#[test]
fn output_right_after_input_is_not_activity_for_a_quiet_program() {
    use std::time::Duration;
    let (mut pane, written) = recording_pane(false);
    let start = Instant::now();
    pane.note_output(start);
    assert_eq!(pane.last_output, Some(start));

    // The program has been quiet a while; a key is typed.
    let typed = start + QUIET_AFTER + Duration::from_secs(1);
    pane.last_input = Some(typed);
    pane.note_output(typed + Duration::from_millis(5));
    assert_eq!(pane.last_output, Some(start), "the echo is ignored");
    assert_eq!(pane.last_byte, Some(typed + Duration::from_millis(5)));
    // Output that keeps coming after the window is real work.
    let working = typed + ECHO_WINDOW + Duration::from_millis(1);
    pane.note_output(working);
    assert_eq!(pane.last_output, Some(working));

    // `send` stamps input; the terminal's own replies do not.
    pane.last_input = None;
    assert!(pane.reply(b"\x1b[?1;2c"));
    assert_eq!(pane.last_input, None);
    assert!(pane.send(b"x", working));
    assert_eq!(pane.last_input, Some(working));
    assert_eq!(sent(&written), "\x1b[?1;2cx");

    // A resize provokes a repaint: also an answer.
    pane.last_input = None;
    let resized = working + Duration::from_secs(1);
    pane.resize_grid(90, 30, resized);
    assert_eq!(pane.last_input, Some(resized), "resize stamps input");
}

/// Typing ahead at a program that is streaming must not hide its
/// work: only a program that was quiet can be "just answering".
#[test]
fn typing_at_a_working_program_does_not_hide_its_work() {
    use std::time::Duration;
    let (mut pane, _) = recording_pane(false);
    let start = Instant::now();
    pane.note_output(start);
    // Keys every 100ms while output streams every 100ms.
    let mut now = start;
    for _ in 0..40 {
        now += Duration::from_millis(100);
        pane.last_input = Some(now);
        pane.note_output(now + Duration::from_millis(10));
    }
    assert_eq!(pane.last_output, Some(now + Duration::from_millis(10)));
}

#[test]
fn submit_sends_a_single_line_raw_and_accepts_it() {
    let (mut pane, written) = recording_pane(false);
    pane.terminal.process_bytes(b"\x1b[?2004h", Instant::now());
    assert!(pane.submit("ls -la", Instant::now()));
    assert_eq!(sent(&written), "ls -la\r");
}

#[test]
fn submit_wraps_multi_line_input_only_when_the_shell_asked() {
    let (mut pane, written) = recording_pane(false);
    assert!(pane.submit("for x in 1 2\ndo echo $x\ndone", Instant::now()));
    assert_eq!(sent(&written), "for x in 1 2\ndo echo $x\ndone\r");

    let (mut pane, written) = recording_pane(false);
    pane.terminal.process_bytes(b"\x1b[?2004h", Instant::now());
    assert!(pane.submit("a\nb", Instant::now()));
    assert_eq!(sent(&written), "\x1b[200~a\nb\x1b[201~\r");
}

#[test]
fn paste_wraps_by_the_terminal_mode() {
    let (mut pane, written) = recording_pane(false);
    assert!(pane.paste("one line", Instant::now()));
    assert_eq!(sent(&written), "one line");

    let (mut pane, written) = recording_pane(false);
    pane.terminal.process_bytes(b"\x1b[?2004h", Instant::now());
    assert!(pane.paste("one line", Instant::now()));
    assert_eq!(sent(&written), "\x1b[200~one line\x1b[201~");
}

/// Pasted text cannot end its own paste: every end-of-paste marker
/// in it is taken out before it is wrapped, a marker that taking
/// one out would leave behind too, so what follows it reaches the
/// program as pasted text and not as typed keys. Text pasted with
/// no brackets is sent as it is.
#[test]
fn pasted_text_cannot_leave_its_brackets() {
    for (text, inside) in [
        ("safe\x1b[201~evil\r", "safeevil\r"),
        ("a\x1b[20\x1b[201~1~b\x1b[201~", "ab"),
        ("\x1b[201~", ""),
        ("\x1b[200~kept\x1b[20", "\x1b[200~kept\x1b[20"),
    ] {
        let (mut pane, written) = recording_pane(false);
        pane.terminal.process_bytes(b"\x1b[?2004h", Instant::now());
        assert!(pane.paste(text, Instant::now()));
        assert_eq!(
            sent(&written),
            format!("\x1b[200~{inside}\x1b[201~"),
            "{text:?}"
        );
    }
    let (mut pane, written) = recording_pane(false);
    pane.terminal.process_bytes(b"\x1b[?2004h", Instant::now());
    assert!(pane.submit("one\x1b[201~\ntwo", Instant::now()));
    assert_eq!(sent(&written), "\x1b[200~one\ntwo\x1b[201~\r");

    let (mut pane, written) = recording_pane(false);
    assert!(pane.paste("raw\x1b[201~", Instant::now()));
    assert_eq!(sent(&written), "raw\x1b[201~");
}

#[test]
fn a_dead_pty_reports_failure_instead_of_panicking() {
    let (mut pane, written) = recording_pane(true);
    assert!(!pane.send(b"x", Instant::now()));
    assert!(!pane.paste("x", Instant::now()));
    assert!(!pane.submit("x", Instant::now()));
    pane.resize_grid(100, 30, Instant::now());
    assert_eq!(pane.terminal.cols(), 100, "grid still resizes");
    assert!(written.lock().unwrap().is_empty());
}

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

/// The windows end on the dot: output exactly `ECHO_WINDOW` after a
/// key is no longer its echo, and a moment that has come is not one
/// still ahead.
#[test]
fn the_echo_window_and_the_sidebars_next_change_end_on_the_dot() {
    let (mut pane, _) = recording_pane(false);
    let start = Instant::now();
    pane.terminal.process_bytes(RUN, start);
    pane.note_output(start);
    let ahead = [
        pane.next_sidebar_change(start + NAME_SETTLE),
        pane.next_sidebar_change(start + QUIET_AFTER),
    ];
    assert_eq!(ahead, [Some(start + QUIET_AFTER), None]);

    let typed = start + QUIET_AFTER;
    pane.last_input = Some(typed);
    pane.note_output(typed + ECHO_WINDOW);
    assert_eq!(pane.last_output, Some(typed + ECHO_WINDOW));
}

/// Keys go to the pane's program while a command runs and under a
/// full-screen program, which also takes the input box away. A
/// plain shell's pane has the keys always and never a box.
#[test]
fn a_pane_says_who_has_the_keys_and_whether_it_has_a_box() {
    let asked = |pane: &Pane| (pane.program_has_keys(), pane.boxless());
    let (mut pane, _) = recording_pane(false);
    assert_eq!(asked(&pane), (false, false), "at rest");
    pane.terminal.process_bytes(RUN, Instant::now());
    assert_eq!(asked(&pane), (true, false), "a command runs");
    pane.terminal.process_bytes(&done(0), Instant::now());
    assert_eq!(asked(&pane), (false, false), "it ended");
    pane.terminal.process_bytes(b"\x1b[?1049h", Instant::now());
    assert_eq!(asked(&pane), (true, true), "a full-screen program");

    let (mut plain, _) = recording_pane(false);
    plain.plain = true;
    assert_eq!(asked(&plain), (true, true), "a plain shell");
}

/// A pane is plain when its domain's shell marks no prompt.
#[test]
fn a_pane_is_plain_when_its_domain_says_its_shell_marks_no_prompt() {
    use flux_terminal::pty::WakeCallback;
    use flux_terminal::{Domain, DomainId, Pty, SpawnSpec};

    struct Plain(DomainId, bool);
    impl Domain for Plain {
        fn spawn_pane(
            &self,
            _: &SpawnSpec,
            _: u16,
            _: u16,
            _: WakeCallback,
        ) -> anyhow::Result<Box<dyn Pty + Send>> {
            Ok(recording_pty())
        }
        fn id(&self) -> DomainId {
            self.0
        }
        fn name(&self) -> &'static str {
            "plain"
        }
        fn shell_marks_prompts(&self) -> bool {
            self.1
        }
    }
    let mut mux = crate::MuxState::new();
    mux.add_domain(Box::new(Plain(0, false)));
    mux.add_domain(Box::new(Plain(1, true)));
    mux.create_tab(seed(0, 80, 24)).unwrap();
    assert!(mux.focused_pane().unwrap().plain);
    mux.create_tab(seed(1, 80, 24)).unwrap();
    assert!(!mux.focused_pane().unwrap().plain);
    // A domain that says nothing runs a shell that marks its prompts.
    let said_nothing = mux_with_tabs(1);
    assert!(!said_nothing.focused_pane().unwrap().plain);
}
