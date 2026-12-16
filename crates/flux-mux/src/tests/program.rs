//! What a pane's program says of itself (OSC 7501) and who said it,
//! the folder a pane is in, and what a resize tells the shell.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Result;
use flux_terminal::Pty;
use flux_terminal::pty::PtyEvent;
use flux_terminal::status::State;

use super::support::{RUN, feed, mux_with_tabs, recording_pane, seed};
use crate::{Activity, Attention, MuxState, Pane, QUIET_AFTER};

/// What a test sets and reads on a pane's fake shell.
#[derive(Default)]
struct Shell {
    raw: bool,
    in_front: Option<String>,
    sizes: Vec<(u16, u16)>,
    /// What the shell has sent and the pane has not yet read.
    sent: Vec<PtyEvent>,
}

struct Probe(Arc<Mutex<Shell>>);

impl Pty for Probe {
    fn write(&mut self, _data: &[u8]) -> Result<()> {
        Ok(())
    }
    fn read_events(&self) -> Vec<PtyEvent> {
        std::mem::take(&mut self.0.lock().unwrap().sent)
    }
    fn resize(&mut self, cols: u16, rows: u16) -> Result<()> {
        self.0.lock().unwrap().sizes.push((cols, rows));
        Ok(())
    }
    fn is_raw_mode(&self) -> bool {
        self.0.lock().unwrap().raw
    }
    fn foreground_process_name(&self) -> Option<String> {
        self.0.lock().unwrap().in_front.clone()
    }
}

fn probed_pane() -> (Pane, Arc<Mutex<Shell>>) {
    let shell = Arc::new(Mutex::new(Shell::default()));
    let (mut pane, _) = recording_pane(false);
    pane.pty = Box::new(Probe(shell.clone()));
    (pane, shell)
}

/// The program's report that it is in `state`.
fn says(state: &str) -> Vec<u8> {
    format!("\x1b]7501;state={state}\x1b\\").into_bytes()
}

#[test]
fn a_running_program_that_says_what_it_does_is_taken_at_its_word() {
    let now = Instant::now();
    for (state, activity) in [
        ("blocked", Activity::Blocked),
        ("working", Activity::Working),
        ("idle", Activity::Resting),
        ("done", Activity::Resting),
        ("error", Activity::Resting),
    ] {
        let (mut pane, shell) = probed_pane();
        // Reading keys and silent: without its word, it would be waiting.
        shell.lock().unwrap().raw = true;
        pane.terminal.process_bytes(RUN, now);
        pane.terminal.process_bytes(&says(state), now);
        assert_eq!(pane.activity(now), activity, "{state}");
    }
}

/// With no word from the program, it is the guess: waiting when it
/// reads keys and has been quiet long enough, and never at a prompt.
#[test]
fn a_program_that_says_nothing_is_waiting_once_quiet_and_reading_keys() {
    let now = Instant::now();
    let (mut pane, shell) = probed_pane();
    shell.lock().unwrap().raw = true;
    pane.terminal.process_bytes(&says("working"), now);
    assert_eq!(pane.activity(now), Activity::AtPrompt, "nothing runs");

    let (mut pane, shell) = probed_pane();
    shell.lock().unwrap().raw = true;
    pane.terminal.process_bytes(RUN, now);
    pane.last_output = Some(now);
    let seen = [pane.activity(now), pane.activity(now + QUIET_AFTER)];
    assert_eq!(seen, [Activity::Working, Activity::Waiting]);
}

/// A report stands while the program that made it is in front. Each
/// case: who was noted as having spoken, who is in front now, and
/// whether there is a report; then who is noted after, and whether
/// the report still stands.
#[test]
fn a_report_falls_with_the_program_that_made_it() {
    let now = Instant::now();
    let cases = [
        // No report: nobody is noted as having made one.
        ((Some("vim"), Some("vim"), false), (None, false)),
        // Not yet named: named now, if it can be.
        ((None, Some("claude"), true), (Some("claude"), true)),
        ((None, None, true), (None, true)),
        // Still in front: its word stands.
        (
            (Some("claude"), Some("claude"), true),
            (Some("claude"), true),
        ),
        // Another is in front, or none can be named: it is gone.
        ((Some("claude"), Some("vim"), true), (None, false)),
        ((Some("claude"), None, true), (None, false)),
    ];
    for ((spoke, in_front, reported), after) in cases {
        let (mut pane, shell) = probed_pane();
        pane.terminal.process_bytes(RUN, now);
        if reported {
            pane.terminal.process_bytes(&says("working"), now);
        }
        pane.said_by = spoke.map(String::from);
        shell.lock().unwrap().in_front = in_front.map(String::from);
        pane.drop_status_of_a_program_that_left();
        let stands = pane.terminal.program_status().is_some();
        assert_eq!(
            (pane.said_by.as_deref(), stands),
            after,
            "{spoke:?} spoke, {in_front:?} in front"
        );
    }
}

/// A program in a background tab that says it has finished its work,
/// or failed at it, flags the tab as a command would: but only if it
/// was at work, or stopped for the person, just before.
#[test]
fn a_program_reporting_the_end_of_its_work_flags_a_background_tab() {
    let cases = [
        ("working", "done", State::Done, Some(Attention::Finished)),
        ("blocked", "done", State::Done, Some(Attention::Finished)),
        ("working", "error", State::Error, Some(Attention::Failed)),
        ("blocked", "error", State::Error, Some(Attention::Failed)),
        ("idle", "done", State::Done, None),
        ("idle", "error", State::Error, None),
        ("working", "idle", State::Idle, None),
        ("working", "blocked", State::Blocked, None),
    ];
    for (first, then, said, flag) in cases {
        let mut mux = mux_with_tabs(2);
        mux.select_tab(0);
        feed(&mut mux, 1, RUN);
        feed(&mut mux, 1, &says(first));
        feed(&mut mux, 1, &says(then));
        let tab = &mux.tabs[1];
        let noted = tab.focused_pane().unwrap().said;
        assert_eq!(
            (tab.attention, noted),
            (flag, Some(said)),
            "{first}, then {then}"
        );
    }
}

/// The first word a program says is noted without a flag, whatever
/// it is: nothing was seen to be at work before it.
#[test]
fn a_program_whose_first_word_is_that_it_is_done_flags_nothing() {
    let mut mux = mux_with_tabs(2);
    mux.select_tab(0);
    feed(&mut mux, 1, RUN);
    feed(&mut mux, 1, &says("done"));
    let tab = &mux.tabs[1];
    let noted = tab.focused_pane().unwrap().said;
    assert_eq!((tab.attention, noted), (None, Some(State::Done)));
}

#[test]
fn a_panes_folder_is_what_its_shell_last_said_or_else_where_it_started() {
    use std::path::Path;
    let (mut pane, _) = probed_pane();
    let unknown = pane.folder().map(Path::to_path_buf);
    pane.start_dir = Some("/start".into());
    let started = pane.folder().map(Path::to_path_buf);
    pane.terminal
        .process_bytes(b"\x1b]7;file://localhost/now\x1b\\", Instant::now());
    let reported = pane.folder().map(Path::to_path_buf);
    assert_eq!(
        [unknown, started, reported],
        [None, Some("/start".into()), Some("/now".into())]
    );
}

/// The terminal and the shell must agree on the size: a size the
/// terminal takes is told to the shell, and one it refuses is not.
#[test]
fn a_resize_is_told_to_the_shell_only_when_the_terminal_takes_it() {
    let now = Instant::now();
    let (mut pane, shell) = probed_pane();
    pane.resize_grid(90, 30, now);
    pane.resize_grid(0, 30, now);
    pane.resize_grid(90, 0, now);
    assert_eq!(shell.lock().unwrap().sizes, [(90, 30)]);
    assert_eq!((pane.terminal.cols(), pane.terminal.rows()), (90, 30));
}

/// A pane, a pane to be and a mux print their names and nothing of
/// what they hold: a shell's screen and a typed line are not for logs.
#[test]
fn panes_and_the_mux_print_their_names_and_none_of_their_contents() {
    let (pane, _) = probed_pane();
    let printed = [
        format!("{pane:?}"),
        format!("{:?}", seed(0, 80, 24)),
        format!("{:?}", MuxState::new()),
    ];
    assert_eq!(
        printed,
        ["Pane { .. }", "NewPane { .. }", "MuxState { .. }"]
    );
}

/// The app reads the shell through the pane: what the shell sent,
/// once, in order, and the program in front as the system names it.
#[test]
fn a_pane_hands_on_what_its_shell_sent_and_the_program_in_front() {
    let (pane, shell) = probed_pane();
    assert!(pane.read_events().is_empty(), "nothing sent yet");
    assert_eq!(pane.foreground_process_name(), None);

    shell.lock().unwrap().sent = vec![PtyEvent::Output(b"hi".to_vec()), PtyEvent::Exited];
    shell.lock().unwrap().in_front = Some("vim".to_string());
    let read: Vec<String> = pane
        .read_events()
        .iter()
        .map(|e| format!("{e:?}"))
        .collect();
    assert_eq!(read, ["Output([104, 105])", "Exited"]);
    assert!(pane.read_events().is_empty(), "read once");
    assert_eq!(pane.foreground_process_name().as_deref(), Some("vim"));
}
