//! "Re-run block" by each way in (the menu, the palette, a
//! double-click on a header) and where it does nothing (the find bar
//! open, a program running); and the input that costs the next
//! command its line: keys and a paste, at a prompt or to a running
//! command, a comment; and what costs nothing: Ctrl+C (at a prompt,
//! once the shell marks it), keys to a full-screen program, an empty
//! Enter, the line that sources the shell integration. Each test
//! names the wrong build it fails on.

use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::keys::Action;

use super::file_drop::PHOTO;
use super::rerun::{echo_one_up_in_the_history, run, shell_runs, submit};
use super::shared::offset;
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// The Edit menu's row and the palette's run it as the key does.
/// Wrong build: an action the menu or palette does not reach.
#[test]
fn the_menu_and_the_palette_put_the_line_back() {
    let Some(mut t) = TestApp::new() else { return };
    run(&mut t, 0, "echo one");
    t.app.run_menu_action(Action::RerunBlock, t.app.now());
    assert_eq!(t.input(), "echo one");

    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    assert_eq!(t.input(), "");
    t.act(Action::CommandPalette);
    t.type_text("re-run block");
    t.key(NamedKey::Enter);
    assert!(!t.overlay());
    assert_eq!(t.input(), "echo one");
}

/// With the find bar open the key and the menu row do nothing, as
/// Undo does there. Wrong build: an action that runs over the find
/// bar.
#[test]
fn with_the_find_bar_open_nothing_is_put_back() {
    let Some(mut t) = TestApp::new() else { return };
    run(&mut t, 0, "echo one");
    t.type_text("draft");
    t.act(Action::Find);
    t.act(Action::RerunBlock);
    t.app.run_menu_action(Action::RerunBlock, t.app.now());
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "draft");
}

/// While a command runs the box is not there to fill. The palette
/// offers the action no more, but one opened before the command
/// started still does: its row says a command is running and sends
/// nothing. The key bound to the action is the program's: on the Mac
/// a Cmd chord sends it nothing; on Linux Ctrl+Shift+R reaches it as
/// Ctrl+R. The menu row replays that key, and says a command is
/// running. Wrong builds: filling the hidden box; the key taken from
/// the program; the palette's row or the menu's saying nothing.
#[test]
fn while_a_command_runs_nothing_is_put_back() {
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    run(&mut t, 0, "echo one");
    submit(&mut t, "sleep 9");
    t.act(Action::CommandPalette);
    t.feed(0, b"sleep 9\r\n");
    t.feed(0, RUNNING);
    let before = t.written(0);
    t.type_text("re-run block");
    t.key(NamedKey::Enter);
    assert_eq!(t.input(), "", "the palette");
    assert_eq!(t.notice_text(), "a command is running", "the palette");
    assert_eq!(t.written(0), before, "the palette");

    let key = if cfg!(target_os = "macos") {
        ""
    } else {
        "\x12"
    };
    t.act(Action::RerunBlock);
    assert_eq!(t.input(), "", "the key");
    assert_eq!(t.written(0), format!("{before}{key}"), "the key");

    t.app.clock_ahead += std::time::Duration::from_secs(10);
    t.app.run_timers(t.app.now());
    assert!(!t.notice(), "the palette's notice is gone");
    let before = t.written(0);
    t.app.run_menu_action(Action::RerunBlock, t.app.now());
    assert_eq!(t.input(), "", "the menu");
    assert_eq!(t.notice_text(), "a command is running", "the menu");
    assert_eq!(t.written(0), format!("{before}{key}"), "the menu");
}

/// Where what is typed goes to the program and no command runs, the
/// menu row says why it fills nothing, truly: a plain shell has no
/// block to run again; one that marks its own prompts has blocks and
/// no input box. Wrong build: "a command is running" wherever the
/// program has the keys.
#[test]
fn with_no_command_running_the_menu_says_why_it_fills_nothing() {
    let Some(mut t) = TestApp::bare() else { return };
    t.stop_clock();
    t.plain_shells
        .store(true, std::sync::atomic::Ordering::SeqCst);
    t.app.new_tab();
    t.feed(0, b"$ ");
    t.app.run_menu_action(Action::RerunBlock, t.app.now());
    assert_eq!(t.notice_text(), "no block to run again", "a plain shell");

    for bytes in [PROMPT, b"ls\r\n", RUNNING, &finished(0), PROMPT] {
        t.feed(0, bytes);
    }
    t.app.clock_ahead += std::time::Duration::from_secs(10);
    t.app.run_timers(t.app.now());
    assert!(!t.notice(), "the first notice is gone");
    t.app.run_menu_action(Action::RerunBlock, t.app.now());
    assert_eq!(t.input(), "");
    assert_eq!(t.notice_text(), "this pane has no input box", "own marks");
}

/// The rows of the focused pane's view, as text.
pub(super) fn rows(t: &mut TestApp) -> Vec<String> {
    let grid = t.app.term.pane_mut().unwrap().terminal.grid_snapshot();
    (0..grid.rows)
        .map(|row| {
            (0..grid.cols)
                .map(|col| grid.get(row, col).character)
                .collect()
        })
        .collect()
}

/// A double-click on a block's header puts back what the action
/// would for that block: its line, or a notice why not with the
/// draft left as it was. On an output row, and while a command
/// runs, it selects a word, as before. Wrong builds: the echo ("echo a echo b"); the echo of a
/// block that kept no line; filling the box a running command hides
/// (asking only whether a full-screen program is up).
#[test]
fn a_double_click_on_a_header_takes_the_actions_road() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, b"\x1b[?2004h");
    run(&mut t, 0, "echo a\necho b");
    shell_runs(&mut t, 0, "make");
    let view = rows(&mut t);
    let find = |start: &str| view.iter().position(|row| row.starts_with(start)).unwrap();
    let (first, make, output) = (find("$ echo a"), find("$ make"), find("done"));

    let (x, y) = t.cell_center(first, 2);
    t.click(x, y);
    t.click(x, y);
    assert_eq!(t.input(), "echo a\necho b");

    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    t.type_text("draft");
    let (x, y) = t.cell_center(make, 2);
    t.click(x, y);
    t.click(x, y);
    assert_eq!(
        (t.input(), t.notice_text()),
        ("draft".into(), "Flux kept no line for that command".into())
    );

    let (x, y) = t.cell_center(output, 2);
    t.click(x, y);
    t.click(x, y);
    assert_eq!(t.input(), "draft");
    let terminal = t.app.term.terminal().unwrap();
    assert_eq!(terminal.selection_text().as_deref(), Some("done"));

    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    submit(&mut t, "sleep 9");
    t.feed(0, b"sleep 9\r\n");
    t.feed(0, RUNNING);
    let (x, y) = t.cell_center(first, 2);
    t.click(x, y);
    t.click(x, y);
    assert_eq!(t.input(), "");
}

/// The middle of the header row of `line`'s block, as drawn now.
pub(super) fn header_center(t: &mut TestApp, line: &str) -> (f64, f64) {
    let header = format!("$ {line}");
    let row = rows(t).iter().position(|row| row.starts_with(&header));
    t.cell_center(row.unwrap(), 2)
}

/// A triple-click on a header selects its line, as on any row. Its
/// second press put the block's line in the box; the third takes that
/// back, so the box is as it was. An edit made between the presses is
/// the user's, and stays. Wrong builds: the fill left in (the box
/// holds "echo one"); the box's last edit undone whatever it was
/// ("echo one" in place of "echo onex").
#[test]
fn a_triple_click_on_a_header_selects_its_line_and_leaves_the_box() {
    let Some(mut t) = TestApp::new() else { return };
    run(&mut t, 0, "echo one");
    t.type_text("draft");
    let (x, y) = header_center(&mut t, "echo one");
    t.click(x, y);
    t.click(x, y);
    assert_eq!(t.input(), "echo one", "the second press filled the box");
    t.click(x, y);
    assert_eq!(t.input(), "draft");
    let terminal = t.app.term.terminal().unwrap();
    assert_eq!(terminal.selection_text().as_deref(), Some("$ echo one\n"));

    t.click(x, y);
    t.click(x, y);
    t.type_text("x");
    t.click(x, y);
    assert_eq!(t.input(), "echo onex");
}

/// A fill is taken back only by a third press on the header that
/// made it. Scrolled up, the second press takes the view to the
/// prompt, and the third lands on other rows: the line stays. Wrong
/// build: the fill taken back wherever the third press lands (the
/// box holds "draft").
#[test]
fn a_third_press_off_the_header_leaves_the_line() {
    let Some(mut t) = TestApp::new() else { return };
    echo_one_up_in_the_history(&mut t);
    t.type_text("draft");
    let (x, y) = header_center(&mut t, "echo one");
    t.click(x, y);
    t.click(x, y);
    assert_eq!(offset(&t), 0, "the view went to the prompt");
    t.click(x, y);
    assert_eq!(t.input(), "echo one");
}

/// `sleep 3` submitted and started.
fn sleep_runs(t: &mut TestApp) {
    submit(t, "sleep 3");
    t.feed(0, b"sleep 3\r\n");
    t.feed(0, RUNNING);
}

type Road = fn(&mut TestApp);

/// After each road, in a new app, `atus` is submitted and run: its
/// block keeps it or not, as `keeps` says; `echo two` after it keeps
/// its own.
fn after_each(roads: &[(&str, Road)], keeps: bool) {
    for (road, take) in roads {
        let Some(mut t) = TestApp::new() else { return };
        take(&mut t);
        t.feed(0, PROMPT);
        run(&mut t, 0, "atus");
        t.act(Action::RerunBlock);
        if keeps {
            assert_eq!(t.input(), "atus", "{road}");
            // Ctrl+C empties the box and goes to the shell, which
            // marks it as zsh does.
            t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
            t.feed(0, b"^C\r\n");
            t.feed(0, &finished(130));
            t.feed(0, PROMPT);
        } else {
            assert_eq!(
                (t.input(), t.notice_text()),
                (String::new(), "Flux kept no line for that command".into()),
                "{road}"
            );
        }
        run(&mut t, 0, "echo two");
        t.act(Action::RerunBlock);
        assert_eq!(t.input(), "echo two", "{road}");
    }
}

/// Input that is no line submitted may sit on the shell's own line,
/// so the next command keeps no line and the one after keeps its
/// own: Ctrl+P from the box at a prompt (it recalls a line the
/// submit is added to), keys typed while a command runs (`git st`
/// while `sleep 3` runs, then `atus` submitted: the shell runs `git
/// status`), a paste to a running command, a file dropped on one
/// (its path is pasted), a mouse report sent on the main screen.
/// Wrong builds: a door that lets what waits go, rule f before (the
/// next block keeps "atus"); keys typed to a program that say
/// nothing; a drop, or a mouse report, written by a door that says
/// nothing.
#[test]
fn input_that_is_no_line_costs_the_next_command_its_line() {
    after_each(
        &[
            ("Ctrl+P at a prompt", |t| {
                t.chord(ModifiersState::CONTROL, Key::Character("p".into()));
            }),
            ("keys typed to a command", |t| {
                sleep_runs(t);
                t.type_text("git st");
                t.feed(0, &finished(0));
            }),
            ("a paste to a command", |t| {
                sleep_runs(t);
                t.app.desktop.set_clipboard_text("git st".into());
                t.act(Action::Paste);
                t.feed(0, &finished(0));
            }),
            ("a file dropped on a command", |t| {
                sleep_runs(t);
                t.drop_file(PHOTO);
                t.feed(0, &finished(0));
            }),
            ("a mouse report to a command", |t| {
                sleep_runs(t);
                // Reports go to a program on the alternate screen; one
                // reaches the main screen only as a drag begun there,
                // carried on after the program left it.
                t.feed(0, b"\x1b[?1049h\x1b[?1002h\x1b[?1006h");
                let (x, y) = t.in_pane();
                t.move_to(x, y);
                t.mouse_down();
                t.feed(0, b"\x1b[?1049l");
                let (x, y) = header_center(t, "sleep 3");
                let reported = t.sent_by(|t| t.move_to(x, y));
                assert!(reported.starts_with("\x1b[<32;"), "{reported:?}");
                t.mouse_up();
                t.feed(0, b"\x1b[?1002l\x1b[?1006l");
                t.feed(0, &finished(0));
            }),
        ],
        false,
    );
}

/// Ctrl+C throws what was typed away, at a prompt or after keys
/// typed to a command; a full-screen program reads its own keys:
/// then the next command keeps its line. Wrong builds: Ctrl+C taken
/// as any key; the alternate screen not asked.
#[test]
fn keys_thrown_away_or_read_by_a_program_cost_nothing() {
    after_each(
        &[
            ("Ctrl+C at a prompt", |t| {
                t.type_text("git st");
                t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
                t.feed(0, b"^C\r\n");
                t.feed(0, &finished(130));
            }),
            ("keys typed to a command, then Ctrl+C", |t| {
                sleep_runs(t);
                t.type_text("git st");
                t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
                t.feed(0, &finished(130));
            }),
            ("keys to a full-screen program", |t| {
                sleep_runs(t);
                t.feed(0, b"\x1b[?1049h");
                t.type_text(":q");
                t.key(NamedKey::Enter);
                t.feed(0, b"\x1b[?1049l");
                t.feed(0, &finished(0));
            }),
        ],
        true,
    );
}

/// The line that sources the integration script in a shell just
/// started goes as Flux's own, not as the user's keys: the first
/// command keeps its line. Wrong build: the line sent as keys
/// (`Pane::send`), which costs that command its line.
#[test]
fn the_first_command_after_the_setup_line_keeps_its_line() {
    let Some(mut t) = TestApp::bare() else { return };
    t.app.new_tab();
    t.app
        .source_integration("source /flux/flux-integration.bash\n");
    t.feed(0, PROMPT);
    run(&mut t, 0, "echo one");
    t.act(Action::RerunBlock);
    assert_eq!(t.input(), "echo one");
}

/// A command sent before the shell has read the setup line, where
/// the rc has sourced the script already: the hooks are live, and
/// the scripts give that line no start and no end, only a new prompt.
/// The command keeps its line. Wrong builds: the setup line sent as
/// keys; a new prompt that lets a waiting line go. The bytes fed here
/// are the scripts' as they are now, so this test cannot fail the
/// scripts as they were (they gave the setup line a start, which took
/// "ls"): `setup_line_e2e`, which runs the real scripts, fails those.
#[test]
fn a_command_sent_before_the_setup_line_is_read_keeps_its_line() {
    let Some(mut t) = TestApp::bare() else { return };
    t.app.new_tab();
    let setup = "source '/flux/flux-integration.bash'";
    t.app.source_integration(&format!("{setup}\n"));
    submit(&mut t, "ls");
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    t.feed(0, format!("{setup}\r\n").as_bytes());
    t.feed(0, PROMPT);
    shell_runs(&mut t, 0, "ls");
    t.act(Action::RerunBlock);
    assert_eq!(t.input(), "ls");
}

/// An empty Enter sends nothing and leaves a line waiting as it
/// was: one the shell has not read yet is kept by its own start, and
/// one the shell put back on its own line to be looked over (zsh's
/// `HIST_VERIFY` after `!!`, with its real marks: an end with no
/// start, then a prompt) is kept by no later block. Wrong builds: an
/// empty Enter that makes what waits unknown, as before ("make" is
/// not kept); an end with no start that lets the line go, as
/// e398122 did (the block that ran "makex" keeps "x").
#[test]
fn an_empty_enter_leaves_what_waits_as_it_was() {
    let Some(mut t) = TestApp::new() else { return };
    submit(&mut t, "make");
    t.key(NamedKey::Enter);
    shell_runs(&mut t, 0, "make");
    t.act(Action::RerunBlock);
    assert_eq!(t.input(), "make");
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));

    submit(&mut t, "!!");
    t.feed(0, b"!!\r\n");
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    t.feed(0, b"make");
    t.key(NamedKey::Enter);
    run(&mut t, 0, "x");
    t.act(Action::RerunBlock);
    assert_eq!(
        (t.input(), t.notice_text()),
        (String::new(), "Flux kept no line for that command".into())
    );
}

/// After a line the shell dropped (bash's `!nosuch` draws its prompt
/// again, with no start and no end), a start that follows a key the
/// box sends (bash runs a command for Ctrl+O and Ctrl+J) or a comment
/// keeps no line, and never "!nosuch". Wrong builds: a control key
/// that says nothing; a comment that leaves the line waiting.
#[test]
fn a_start_after_a_dropped_line_keeps_none() {
    let roads: [(&str, Road); 3] = [
        ("Ctrl+O", |t| {
            t.chord(ModifiersState::CONTROL, Key::Character("o".into()));
        }),
        ("Ctrl+J", |t| {
            t.chord(ModifiersState::CONTROL, Key::Character("j".into()));
        }),
        ("a comment", |t| submit(t, "# note")),
    ];
    for (road, take) in roads {
        let Some(mut t) = TestApp::new() else { return };
        submit(&mut t, "!nosuch");
        t.feed(0, b"!nosuch\r\nbash: !nosuch: event not found\r\n");
        t.feed(0, PROMPT);
        take(&mut t);
        t.feed(0, RUNNING);
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
        t.act(Action::RerunBlock);
        assert_eq!(
            (t.input(), t.notice_text()),
            (String::new(), "Flux kept no line for that command".into()),
            "{road}"
        );
    }
}
