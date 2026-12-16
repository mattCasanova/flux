//! The prompt and the input box: typing, editing, keys sent to a
//! running program, the colors of the command line and the cursor.

use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::keys::Action;

use super::scratch::{SHIPPED_CONFIG, Scratch};
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

#[test]
fn typing_at_the_prompt_fills_the_input_box_and_enter_sends_the_line() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("ls -la");
    assert_eq!(t.input(), "ls -la");
    assert_eq!(t.written(0), "", "nothing reaches the shell before Enter");

    t.key(NamedKey::Enter);
    assert_eq!(t.written(0), "ls -la\r");
    assert_eq!(t.input(), "", "the box is cleared");
}

#[test]
fn an_empty_enter_at_an_integrated_prompt_sends_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    t.key(NamedKey::Enter);
    assert_eq!(t.written(0), "");
}

#[test]
fn shift_enter_adds_a_line_and_the_whole_block_is_sent_as_one_paste() {
    let Some(mut t) = TestApp::new() else { return };
    // The shell asked for bracketed paste, as zsh does.
    t.feed(0, b"\x1b[?2004h");
    t.type_text("for x in 1 2");
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    t.type_text("do echo $x; done");
    assert_eq!(t.input(), "for x in 1 2\ndo echo $x; done");

    t.key(NamedKey::Enter);
    assert_eq!(
        t.written(0),
        "\x1b[200~for x in 1 2\ndo echo $x; done\x1b[201~\r"
    );
}

#[test]
fn keys_go_straight_to_a_running_program() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("cat");
    t.key(NamedKey::Enter);
    t.feed(0, RUNNING);

    t.type_text("hi");
    t.key(NamedKey::Enter);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.written(0), "cat\rhi\r\x1b[A");
    assert_eq!(t.input(), "", "the input box stays out of it");

    // Ctrl+C reaches it as the control byte.
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    assert!(t.written(0).ends_with('\x03'));

    // Back at a prompt, typing is the input box's again.
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    t.type_text("x");
    assert_eq!(t.input(), "x");
}

#[test]
fn unbound_super_chords_type_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    t.chord(ModifiersState::SUPER, Key::Character("j".into()));
    assert_eq!((t.input().as_str(), t.written(0).as_str()), ("", ""));

    t.feed(0, RUNNING);
    t.chord(ModifiersState::SUPER, Key::Character("j".into()));
    assert_eq!(t.written(0), "", "nor into a running program");
}

#[test]
fn undo_and_redo_work_on_the_input_box() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("echo one");
    t.act(Action::Undo);
    assert_eq!(t.input(), "echo ", "typing is undone a word at a time");
    t.act(Action::Redo);
    assert_eq!(t.input(), "echo one");
    assert_eq!(t.written(0), "");
}

#[test]
fn arrows_recall_history_and_move_within_a_multi_line_edit() {
    let Some(mut t) = TestApp::new() else { return };
    for command in ["first", "second"] {
        t.type_text(command);
        t.key(NamedKey::Enter);
    }
    // Up walks back through what was run; Down comes forward again.
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "second");
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "first");
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.input(), "second");
    // Escape abandons the recall.
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "");
    assert_eq!(
        t.written(0),
        "first\rsecond\r",
        "that Escape was not sent on"
    );

    // In a two-line edit, Up from the second line moves the cursor;
    // only from the first line does it reach for history.
    t.type_text("one");
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    t.type_text("two");
    let end = t.cursor();
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "one\ntwo", "still the same edit");
    assert!(t.cursor() < end, "the cursor moved up a line");
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.cursor(), end);
}

#[test]
fn editing_keys_edit_the_input_box() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("abcd");
    t.key(NamedKey::Backspace);
    assert_eq!(t.input(), "abc");
    t.key(NamedKey::Home);
    assert_eq!(t.cursor(), 0);
    t.key(NamedKey::Delete);
    assert_eq!(t.input(), "bc");
    t.key(NamedKey::End);
    assert_eq!(t.cursor(), 2);
    t.key(NamedKey::ArrowLeft);
    t.type_text("X");
    assert_eq!(t.input(), "bXc");
    t.key(NamedKey::ArrowRight);
    assert_eq!(t.cursor(), 3);
    assert_eq!(t.written(0), "", "none of it reached the shell");
}

/// Ctrl+C at the prompt clears what was typed and still reaches the
/// shell (which redraws its prompt).
#[test]
fn ctrl_c_at_the_prompt_clears_the_input_box() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("half a command");
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    assert_eq!(t.input(), "");
    assert_eq!(t.written(0), "\x03");
}

/// What Escape does at the prompt today: it leaves the typed text
/// alone, and with nothing to dismiss the ESC byte goes to the shell.
/// (Pinned as found — whether Escape should clear the input box
/// instead is an open question, not a decision made here.)
#[test]
fn escape_at_the_prompt_leaves_the_text_and_reaches_the_shell() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("oops");
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "oops");
    assert_eq!(t.written(0), "\x1b");
}

/// macOS reports arrows and F-keys as private-use characters. They
/// are key codes: they must never be typed into the search bar, the
/// palette or the input box.
#[test]
fn navigation_and_function_keys_are_never_typed_as_text() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("ab");
    for key in [NamedKey::F5, NamedKey::ArrowLeft, NamedKey::ArrowRight] {
        t.key(key);
    }
    assert_eq!(t.input(), "ab");

    t.act(Action::Find);
    t.type_text("x");
    for key in [
        NamedKey::ArrowLeft,
        NamedKey::ArrowRight,
        NamedKey::F5,
        NamedKey::Home,
        NamedKey::PageDown,
    ] {
        t.key(key);
    }
    assert_eq!(t.app.overlays.search.query, "x");
    t.key(NamedKey::Escape);

    t.act(Action::CommandPalette);
    t.type_text("y");
    for key in [NamedKey::ArrowLeft, NamedKey::F5, NamedKey::Home] {
        t.key(key);
    }
    assert_eq!(t.app.overlays.palette.query, "y");
}

/// The input bar shows a cursor only where typing lands in it: not
/// while a program has the keys.
#[test]
fn the_input_bar_has_no_cursor_while_a_program_runs() {
    use crate::app::display::bar_cursor;
    let Some(mut t) = TestApp::new() else { return };
    let cursor = |t: &TestApp, focused| bar_cursor(t.app.term.mux.focused_pane().unwrap(), focused);
    assert_eq!(cursor(&t, true), Some((0, 0)));
    assert_eq!(cursor(&t, false), None, "never on an unfocused pane");

    assert!(t.app.view.bar_cursor_drawn);

    // Nothing is pressed between here and the checks: the shell's
    // own output must get the bar redrawn.
    t.feed(0, RUNNING);
    assert_eq!(cursor(&t, true), None);
    assert!(
        !t.app.view.bar_cursor_drawn,
        "the bar was redrawn without it"
    );

    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    assert_eq!(cursor(&t, true), Some((0, 0)));
    assert!(t.app.view.bar_cursor_drawn, "and again with it");
}

/// The command line is colored as it is typed, from what the shell
/// says it can run: a known command in the theme's green, an unknown
/// one in its red, a string in yellow. The setting turns it off.
#[test]
fn the_command_line_is_colored_as_it_is_typed() {
    let Some(mut t) = TestApp::new() else { return };
    let color_of = |t: &TestApp, at: usize| {
        t.app
            .typing
            .input_paint
            .iter()
            .find(|paint| paint.start <= at && at < paint.end)
            .and_then(|paint| paint.color)
            .and_then(|color| {
                t.app
                    .prefs
                    .theme
                    .ansi
                    .iter()
                    .position(|ansi| *ansi == color)
            })
    };
    // The shell has said nothing yet: no command is called missing.
    t.type_text("gerp");
    assert!(
        t.app.typing.input_paint.is_empty(),
        "{:?}",
        t.app.typing.input_paint
    );

    t.feed(0, b"\x1b]7770;names;git grep ls\x1b\\");
    t.type_text(" ");
    assert_eq!(color_of(&t, 0), Some(1), "not a command: red");
    for _ in 0..5 {
        t.key(NamedKey::Backspace);
    }
    t.type_text("git commit -m 'x'");
    assert_eq!(color_of(&t, 0), Some(2), "a command: green");
    assert_eq!(color_of(&t, 4), None, "an argument: plain");
    assert_eq!(color_of(&t, 11), Some(6), "an option");
    assert_eq!(color_of(&t, 14), Some(3), "a string");

    // The shell says anew what it can run: what is already typed is
    // painted by it at once, with no key pressed.
    t.feed(0, b"\x1b]7770;names;grep ls\x1b\\");
    assert_eq!(color_of(&t, 0), Some(1), "git is gone");

    // Only the box being typed in is painted.
    t.act(Action::SplitRight);
    assert!(
        t.app.typing.input_paint.is_empty(),
        "the new pane's box is empty"
    );
    t.act(Action::ClosePane);

    // Off in the config: plain again, at once.
    t.app.prefs.config.input.color = false;
    t.app.update_input_display();
    assert!(t.app.typing.input_paint.is_empty());
}

/// `[input] color` saved in the config file takes effect in the open
/// window, on what is already typed.
#[test]
fn saving_the_color_switch_repaints_what_is_typed() {
    let scratch = Scratch::new("live-input");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.feed(0, b"\x1b]7770;names;ls\x1b\\");
    t.type_text("ls -l");
    assert!(!t.app.typing.input_paint.is_empty());
    let file = scratch.dir().join("config.toml");
    std::fs::write(
        &file,
        SHIPPED_CONFIG.replacen("color = true", "color = false", 1),
    )
    .unwrap();
    t.look();
    assert!(!t.app.prefs.config.input.color);
    assert!(t.app.typing.input_paint.is_empty(), "still painted");
}

/// A blinking cursor turns over about twice a second, asks the loop
/// back for each turn, and shows at once when a key is pressed. One
/// that does not blink asks for nothing.
#[test]
fn a_blinking_cursor_turns_over_and_wakes_on_a_key() {
    let Some(mut t) = TestApp::new() else { return };
    let now = t.app.now();
    assert!(t.app.view.cursor_on && t.app.view.cursor_turns_at.is_none());
    t.app.run_timers(now + crate::app::CURSOR_BLINK * 3);
    assert!(t.app.view.cursor_on, "a steady cursor stays");

    t.app.prefs.config.cursor.blink = true;
    t.app.prefs.config.cursor.style = "underline".into();
    t.app.apply_cursor_look();
    let turns = t.app.view.cursor_turns_at.expect("a turn is due");
    assert!(
        t.app.run_timers(now).is_some_and(|next| next <= turns),
        "the loop is asked back for it"
    );
    t.app.run_timers(turns);
    assert!(!t.app.view.cursor_on, "off for its half");
    t.type_text("l");
    assert!(t.app.view.cursor_on, "a key shows it at once");
    let turns = t.app.view.cursor_turns_at.unwrap();
    t.app.run_timers(turns);
    t.app.run_timers(t.app.view.cursor_turns_at.unwrap());
    assert!(t.app.view.cursor_on, "and on again a turn later");

    t.app.prefs.config.cursor.blink = false;
    t.app.apply_cursor_look();
    assert!(t.app.view.cursor_on && t.app.view.cursor_turns_at.is_none());
}

/// A cursor style Flux does not have is refused when saved, and said.
#[test]
fn a_cursor_style_flux_does_not_have_is_refused() {
    let scratch = Scratch::new("live-cursor");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let file = scratch.dir().join("config.toml");
    let with = |style: &str| {
        SHIPPED_CONFIG.replacen("style = \"block\"", &format!("style = \"{style}\""), 1)
    };
    std::fs::write(&file, with("underline")).unwrap();
    t.look();
    assert_eq!(t.app.prefs.config.cursor.style, "underline");
    t.app.notices.drop_passing();
    std::fs::write(&file, with("wobbly")).unwrap();
    t.look();
    assert_eq!(
        t.app.prefs.config.cursor.style, "underline",
        "what was in force"
    );
    assert!(
        t.notice_text().contains("[cursor] style"),
        "{:?}",
        t.notice_text()
    );
}

/// A program running in the terminal is sent modified keys the old
/// way until it asks for the newer one; then Shift+Enter is told
/// apart from Enter — what Claude Code needs to start a new line.
#[test]
fn a_running_program_is_sent_keys_as_it_asked_for_them() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h");
    assert!(t.app.term.raw_mode());
    let sent = |t: &TestApp, from: usize| t.written(0).get(from..).unwrap().to_string();

    // Asked whether it speaks the protocol, Flux says yes: nothing on.
    t.feed(0, b"\x1b[?u");
    assert_eq!(sent(&t, 0), "\x1b[?0u");

    // The old way: what it can say, it says; Shift+Enter is Enter.
    let at = t.written(0).len();
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Tab));
    t.chord(ModifiersState::CONTROL, Key::Named(NamedKey::ArrowRight));
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    t.key(NamedKey::F5);
    assert_eq!(sent(&t, at), "\x1b[Z\x1b[1;5C\r\x1b[15~");

    // The program turns on "tell keys apart" (with "alternate keys",
    // as Claude Code did when captured on 2026-12-15: `CSI > 5 u`).
    t.feed(0, b"\x1b[>5u");
    let at = t.written(0).len();
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    t.key(NamedKey::Enter);
    t.key(NamedKey::Escape);
    t.type_text("a");
    assert_eq!(sent(&t, at), "\x1b[13;2u\r\x1b[27ua");

    // And off again when it leaves.
    t.feed(0, b"\x1b[<u");
    let at = t.written(0).len();
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    assert_eq!(sent(&t, at), "\r");
}
