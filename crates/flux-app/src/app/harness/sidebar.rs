//! The sidebar's entries: flags, titles, status dots and the bar of a
//! working tab.

use crate::keys::Action;

use super::test_app::{PROMPT, RUNNING, TestApp, finished};

#[test]
fn a_background_tab_is_flagged_when_its_command_fails_and_cleared_when_shown() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.act(Action::Tab1);

    t.feed(1, RUNNING);
    t.feed(1, &finished(2));
    assert_eq!(
        t.app.term.mux.tabs[1].attention,
        Some(crate::mux::Attention::Failed)
    );
    t.act(Action::Tab2);
    assert_eq!(t.app.term.mux.tabs[1].attention, None);
}

/// A running program's own title is the entry's top line, with the
/// folder moved to the second; at the prompt the folder has the top
/// line again, whatever title was left behind.
#[test]
fn a_running_programs_title_leads_its_entry() {
    let Some(mut t) = TestApp::new() else { return };
    // What is a shell's title and what a program's is told by the
    // time between them: the test's own clock, not the machine's.
    t.stop_clock();
    let folder = std::env::temp_dir().join(format!("flux-card-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let name = folder.file_name().unwrap().to_string_lossy().into_owned();
    t.cd(0, &folder);
    let entry = |t: &TestApp| t.app.sidebar.last_drawn.clone().unwrap().0[0].clone();
    t.feed(0, b"\x1b]2;me@mac:~\x07");
    assert_eq!(entry(&t).title, name, "a shell's own title is not shown");

    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    // Longer than a title has to settle: on the app's clock, which
    // is stopped, the shell's title below still comes at once.
    std::thread::sleep(flux_mux::TITLE_SETTLE + std::time::Duration::from_millis(20));
    assert_eq!(entry(&t).title, name, "no title yet");
    // The shell's own word that a command began (fish, oh-my-zsh).
    t.feed(0, b"\x1b]2;claude\x07");
    assert_eq!(
        entry(&t).title,
        name,
        "the shell's title is not the program's"
    );
    t.command_under_way();
    t.feed(0, b"\x1b]2;  Plan audit  \x07");
    assert_eq!(entry(&t).title, "Plan audit");
    assert_eq!(entry(&t).subtitle, name, "the folder moves down");

    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    assert_eq!(entry(&t).title, name, "a title left behind is not shown");
    t.feed(0, b"sleep 9\r\n");
    t.feed(0, RUNNING);
    assert_eq!(entry(&t).title, name, "nor for the next command");

    // A second start mark is not a new command: the title stands.
    t.command_under_way();
    t.feed(0, b"\x1b]2;Napping\x07");
    assert_eq!(entry(&t).title, "Napping");
    t.feed(0, RUNNING);
    assert_eq!(entry(&t).title, "Napping");
    // The program takes its title back.
    t.feed(0, b"\x1b]2;\x07");
    assert_eq!(entry(&t).title, name);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A program that asks whether Flux listens for its status (OSC 7501)
/// is told yes, once, and from then on its own word is the tab's
/// status: working, then stopped for the person — which outranks
/// everything — with the reason and its own line on the card.
#[test]
fn a_program_that_reports_its_status_is_taken_at_its_word() {
    let Some(mut t) = TestApp::new() else { return };
    let entry = |t: &TestApp| t.app.sidebar.last_drawn.clone().unwrap().0[0].clone();
    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    assert_eq!(t.written(0), "", "nothing is said unasked");
    t.feed(0, b"\x1b]7501;?\x07");
    assert_eq!(t.written(0), flux_terminal::status::ANSWER);

    // Idle at its own prompt: no dot, though it is running and quiet.
    t.feed(0, b"\x1b]7501;state=idle:app=claude-code\x07");
    assert_eq!(entry(&t).status, flux_renderer::TabStatus::Idle);
    t.feed(0, b"\x1b]7501;state=working:title=UGxhbiBhdWRpdA==\x07");
    assert_eq!(entry(&t).status, flux_renderer::TabStatus::Running);
    assert_eq!(entry(&t).title, "Plan audit", "the label it reports");

    // "Run cargo test?" in base64.
    t.feed(
        0,
        b"\x1b]7501;state=blocked:kind=permission:app=claude-code:msg=UnVuIGNhcmdvIHRlc3Q/\x1b\\",
    );
    assert_eq!(entry(&t).status, flux_renderer::TabStatus::NeedsYou);
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    let (card, ..) = t.app.sidebar.last_card.clone().expect("a card");
    assert_eq!(
        card.state.map(|(_, words)| words).as_deref(),
        Some("Needs you: permission")
    );
    let lines: Vec<String> = card.lines.into_iter().map(|line| line.text).collect();
    assert!(
        lines.contains(&"“Run cargo test?”".to_string()),
        "the program's line, in quotes: {lines:?}"
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some("claude-code"),
        "named by its own word when the process gives no name"
    );
    assert_eq!(
        t.written(0),
        flux_terminal::status::ANSWER,
        "one answer only"
    );

    // Back at the shell's prompt, nothing it said stands.
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    assert_eq!(entry(&t).status, flux_renderer::TabStatus::Idle);
}

/// An agent that finishes its turn in a background tab is noted like
/// a command that finished there; in the tab on screen it is not.
#[test]
fn a_turn_finished_in_a_background_tab_is_noted() {
    let Some(mut t) = TestApp::new() else { return };
    let status = |t: &TestApp, tab: usize| t.app.sidebar.last_drawn.clone().unwrap().0[tab].status;
    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b]7501;state=working\x07");
    t.feed(0, b"\x1b]7501;state=done\x07");
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::Idle, "watched");

    t.feed(0, b"\x1b]7501;state=working\x07");
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::Running);
    t.feed(0, b"\x1b]7501;state=done\x07");
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::Finished);
    t.feed(0, b"\x1b]7501;state=working\x07");
    t.feed(0, b"\x1b]7501;state=error\x07");
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::Failed);
    // A program that needs you outranks even that.
    t.feed(0, b"\x1b]7501;state=blocked:kind=question\x07");
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::NeedsYou);
    // Going idle from idle, or finishing with nothing begun, is not
    // news.
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.feed(0, b"\x1b]7501;state=idle\x07");
    t.feed(0, b"\x1b]7501;state=done\x07");
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::Idle);
}

/// Without shell marks Flux cannot tell a running program from the
/// prompt, and a report is not taken for a running program's.
#[test]
fn a_status_report_with_no_command_running_moves_no_dot() {
    let Some(mut t) = TestApp::new() else { return };
    let status = |t: &TestApp| t.app.sidebar.last_drawn.clone().unwrap().0[0].status;
    t.feed(0, b"\x1b]7501;state=blocked:kind=question\x07");
    assert_eq!(status(&t), flux_renderer::TabStatus::Idle);
}

/// A working tab's entry has a bar along its foot: a piece that
/// slides across and starts again, redrawn frame by frame; or, when
/// the program says how far along it is, a bar filled that far. With
/// motion off nothing slides, and an idle tab has no bar.
#[test]
fn a_working_tab_has_a_bar_that_slides_or_fills() {
    let Some(mut t) = TestApp::new() else { return };
    assert_eq!(first_sweep(&t), None, "idle");
    assert!(!t.app.sidebar.sweep.sliding);

    a_working_tab_slides_and_asks_for_frames(&mut t);
    a_known_progress_fills_the_bar_and_holds_it_still(&mut t);
    with_motion_off_nothing_slides(&mut t);
    a_frame_of_the_bar_moves_the_bar_and_nothing_else(&mut t);
    a_hidden_window_owes_no_frames(&mut t);
    a_hidden_sidebar_owes_no_frames(&mut t);

    // Done: no bar, and no more frames.
    assert_eq!(first_sweep(&t), None);
    assert!(!t.app.sidebar.sweep.sliding);
}

/// The bar on the first tab's entry.
fn first_sweep(t: &TestApp) -> Option<flux_renderer::Sweep> {
    t.app.sidebar.last_drawn.clone().unwrap().0[0].sweep
}

/// A command starts: the bar slides, the loop is asked back for the
/// next frame, and the piece has moved by then.
fn a_working_tab_slides_and_asks_for_frames(t: &mut TestApp) {
    t.feed(0, b"make\r\n");
    t.feed(0, RUNNING);
    let Some(flux_renderer::Sweep::Sliding(at)) = first_sweep(t) else {
        panic!("a working tab slides: {:?}", first_sweep(t));
    };
    assert!(t.app.sidebar.sweep.sliding);
    // The loop is asked back for the next frame, and the piece moves.
    let now = t.app.now();
    assert!(
        t.app
            .run_timers(now)
            .is_some_and(|next| next <= now + crate::app::SWEEP_FRAME)
    );
    t.app.run_timers(now + crate::app::SWEEP_CROSSING / 4);
    let Some(flux_renderer::Sweep::Sliding(later)) = first_sweep(t) else {
        panic!("still sliding");
    };
    assert!((later - at).abs() > 0.1, "it moved: {at} then {later}");
}

/// The program says it is 40% done: the bar says so, and holds still.
fn a_known_progress_fills_the_bar_and_holds_it_still(t: &mut TestApp) {
    t.feed(0, b"\x1b]7501;state=working:progress=40\x07");
    assert_eq!(first_sweep(t), Some(flux_renderer::Sweep::Filled(0.4)));
    assert!(
        !t.app.sidebar.sweep.sliding,
        "nothing slides: no frames are owed"
    );
    t.feed(0, b"\x1b]7501;state=working\x07");
}

/// Motion off: no sliding piece.
fn with_motion_off_nothing_slides(t: &mut TestApp) {
    t.app.prefs.config.sidebar.animate = false;
    t.app.update_sidebar();
    assert_eq!(first_sweep(t), None);
    assert!(!t.app.sidebar.sweep.sliding);
    t.app.prefs.config.sidebar.animate = true;
}

/// A frame of the bar moves the bar and asks nothing else of the
/// entries: they are as they were.
fn a_frame_of_the_bar_moves_the_bar_and_nothing_else(t: &mut TestApp) {
    t.app.update_sidebar();
    assert!(t.app.sidebar.sweep.sliding);
    let before = t.app.sidebar.last_drawn.clone().unwrap().0;
    t.app
        .advance_sweep(t.app.now() + crate::app::SWEEP_CROSSING / 3);
    let after = t.app.sidebar.last_drawn.clone().unwrap().0;
    assert_ne!(before[0].sweep, after[0].sweep, "the bar moved");
    assert_eq!(before[0].title, after[0].title);
}

/// A window nobody can see owes no frames; back in view, it does.
fn a_hidden_window_owes_no_frames(t: &mut TestApp) {
    let now = t.app.now();
    t.app.view.window_hidden = true;
    assert!(
        t.app
            .run_timers(now)
            .is_none_or(|next| next > now + crate::app::SWEEP_FRAME * 2),
        "frames asked for a hidden window"
    );
    t.app.view.window_hidden = false;
    assert!(
        t.app
            .run_timers(now)
            .is_some_and(|next| next <= now + crate::app::SWEEP_FRAME)
    );
}

/// The sidebar hidden while the tab works, and the work done
/// meanwhile: no frames are owed for a bar that is not there.
fn a_hidden_sidebar_owes_no_frames(t: &mut TestApp) {
    t.act(Action::ToggleSidebar);
    assert!(!t.app.sidebar.sweep.sliding, "sliding in a hidden sidebar");
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    assert!(!t.app.sidebar.sweep.sliding);
    t.act(Action::ToggleSidebar);
}

/// Each sidebar entry carries its kind's icon and the key that goes
/// to it.
#[test]
fn sidebar_entries_say_their_kind_and_their_key() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    let (entries, ..) = t.app.sidebar.last_drawn.clone().unwrap();
    assert_eq!(entries[0].icon, flux_renderer::Icon::SquareTerminal);
    assert_eq!(entries[1].icon, flux_renderer::Icon::Settings);
    let first = t
        .app
        .prefs
        .keymap
        .chord_for(Action::Tab1)
        .unwrap()
        .to_symbols();
    assert_eq!(entries[0].hint, first);
    assert!(!first.is_empty());
}
