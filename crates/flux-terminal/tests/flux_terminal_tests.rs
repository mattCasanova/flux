// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_cells::Row;
use flux_math::GridSize;
use flux_paneframe::{Latest, Modes, PaneFrame};
use flux_terminal::Terminal;
use flux_testlog::{at, logged};
use log::Level;

const SIZE: GridSize = GridSize {
    columns: 20,
    rows: 3,
};

const NOTHING_ASKED: Modes = Modes { app_cursor: false };

fn frame(rows: [&str; 3]) -> Latest {
    Latest {
        frame: Some(PaneFrame::new(SIZE, rows.map(Row::from).to_vec())),
        ended: false,
        modes: NOTHING_ASKED,
    }
}

const NOTHING_NEW: Latest = Latest {
    frame: None,
    ended: false,
    modes: NOTHING_ASKED,
};

#[test]
fn a_new_terminals_first_take_is_a_frame_of_its_size_with_every_row_empty() {
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(terminal.latest(), frame(["", "", ""]));
}

#[test]
fn bytes_fed_are_in_the_next_frame_taken() {
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(terminal.feed(b"$ ls\r\nsrc"), b"");
    assert_eq!(terminal.latest(), frame(["$ ls", "src", ""]));
}

#[test]
fn a_take_with_nothing_fed_since_the_last_says_nothing_new() {
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(terminal.feed(b"$ "), b"");
    assert_eq!(terminal.latest(), frame(["$", "", ""]));
    assert_eq!(terminal.latest(), NOTHING_NEW);
    assert_eq!(terminal.latest(), NOTHING_NEW);
    assert_eq!(terminal.feed(b"ls"), b"");
    assert_eq!(terminal.latest(), frame(["$ ls", "", ""]));
    assert_eq!(terminal.latest(), NOTHING_NEW);
}

#[test]
fn no_bytes_fed_is_nothing_new() {
    let mut terminal = Terminal::new(SIZE);
    let _first = terminal.latest();
    assert_eq!(terminal.feed(b""), b"");
    assert_eq!(terminal.latest(), NOTHING_NEW);
}

#[test]
fn the_take_after_a_new_size_is_a_frame_of_that_size_with_nothing_fed() {
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(terminal.feed(b"one\r\ntwo"), b"");
    let _first = terminal.latest();
    let larger = GridSize {
        columns: 30,
        rows: 4,
    };
    terminal.resize(larger);
    let rows = ["one", "two", "", ""].map(Row::from).to_vec();
    assert_eq!(
        terminal.latest(),
        Latest {
            frame: Some(PaneFrame::new(larger, rows)),
            ..NOTHING_NEW
        }
    );
    assert_eq!(terminal.latest(), NOTHING_NEW);
}

// The end is no change to the screen: what was fed before it is
// still the frame of the take after, given once, and that take and
// every one after says the shell has ended.
#[test]
fn a_shells_end_is_said_at_the_take_after_it_and_at_every_take_after() {
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(terminal.feed(b"bye"), b"");
    assert!(!terminal.latest().ended, "not before its end");
    assert_eq!(terminal.feed(b"!"), b"");
    terminal.end();
    assert_eq!(
        terminal.latest(),
        Latest {
            ended: true,
            ..frame(["bye!", "", ""])
        }
    );
    let ended_and_nothing_new = Latest {
        ended: true,
        ..NOTHING_NEW
    };
    assert_eq!(terminal.latest(), ended_and_nothing_new);
    assert_eq!(terminal.latest(), ended_and_nothing_new);
}

#[test]
fn the_end_alone_gives_no_frame_and_a_new_size_after_it_still_does() {
    let mut terminal = Terminal::new(SIZE);
    let _first = terminal.latest();
    terminal.end();
    assert_eq!(
        terminal.latest(),
        Latest {
            ended: true,
            ..NOTHING_NEW
        }
    );
    terminal.resize(SIZE);
    assert_eq!(
        terminal.latest(),
        Latest {
            ended: true,
            ..frame(["", "", ""])
        }
    );
}

// Whoever told the size takes the frame after it, and must get one.
#[test]
fn the_take_after_being_told_the_size_it_has_is_a_frame_too() {
    let mut terminal = Terminal::new(SIZE);
    let _first = terminal.latest();
    terminal.resize(SIZE);
    assert_eq!(terminal.latest(), frame(["", "", ""]));
}

// The mode is the screen's to keep, so a take says it whether or not
// anything was fed since the last: a key typed between two takes is
// turned into bytes by what the last take said.
#[test]
fn the_cursor_key_mode_a_program_set_is_said_at_the_take_after_and_at_every_take_until_reset() {
    let asked = Modes { app_cursor: true };
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(terminal.latest().modes, NOTHING_ASKED);
    assert_eq!(terminal.feed(b"\x1b[?1h"), b"");
    assert_eq!(
        terminal.latest(),
        Latest {
            modes: asked,
            ..frame(["", "", ""])
        }
    );
    assert_eq!(
        terminal.latest(),
        Latest {
            modes: asked,
            ..NOTHING_NEW
        },
        "with no frame too"
    );
    assert_eq!(terminal.feed(b"vi\x1b[?1l"), b"");
    assert_eq!(terminal.latest(), frame(["vi", "", ""]));
    assert_eq!(terminal.latest(), NOTHING_NEW);
}

#[test]
fn a_mode_set_and_reset_between_two_takes_is_not_said_at_all() {
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(terminal.feed(b"\x1b[?1h\x1b[?1l"), b"");
    assert_eq!(terminal.latest(), frame(["", "", ""]));
}

#[test]
fn what_was_asked_outlives_the_shells_end_and_a_new_size() {
    let asked = Modes { app_cursor: true };
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(terminal.feed(b"\x1b[?1h"), b"");
    terminal.end();
    terminal.resize(SIZE);
    let latest = terminal.latest();
    assert!(latest.ended);
    assert_eq!(latest.modes, asked);
}

// The cursor's place, that the terminal is well, and a mode's state.
#[test]
fn what_the_screen_answers_is_given_back_as_bytes_in_the_order_it_was_asked() {
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(
        terminal.feed(b"ab\x1b[6n\x1b[5ncd\x1b[?25$p\x1b[6n"),
        b"\x1b[1;3R\x1b[0n\x1b[?25;1$y\x1b[1;5R"
    );
}

#[test]
fn a_question_split_across_two_feeds_is_answered_by_the_feed_that_ends_it() {
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(terminal.feed(b"\x1b[6"), b"");
    assert_eq!(terminal.feed(b"n"), b"\x1b[1;1R");
}

// Each is acted on where the bytes are fed, or will be: none is
// handed to whoever feeds the terminal, who is given only answers.
#[test]
fn a_thing_of_every_other_kind_gives_back_no_bytes_and_stops_nothing() {
    let mut terminal = Terminal::new(SIZE);
    let bytes = b"a\x1b]133;A\x07\x1b]2;t\x1b\\\x1b[2J\x1b[?2026h\x1b[?1049h\x1b[?1049l\x1b[?2026l\x1b[3J\x1bcb";
    assert_eq!(terminal.feed(bytes), b"");
    assert_eq!(terminal.latest(), frame(["b", "", ""]));
}

#[test]
fn an_osc_that_did_not_come_whole_is_said_at_debug_by_its_kind_alone() {
    let mut terminal = Terminal::new(SIZE);
    let (answers, lines) =
        logged(|| terminal.feed(b"\x1b]SECRET;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16\x07"));
    assert_eq!(answers, b"");
    assert_eq!(
        at(&lines, Level::Debug)
            .into_iter()
            .filter(|line| line.starts_with("an OSC"))
            .collect::<Vec<_>>(),
        ["an OSC is not read, as it did not come whole: TooManyParts"]
    );
}

// The screen takes no less than two columns and one row. Whoever
// tells a PTY its size asks the terminal what it took.
#[test]
fn a_terminal_made_or_told_one_by_one_says_the_two_by_one_it_really_is() {
    let one = GridSize {
        columns: 1,
        rows: 1,
    };
    let really = GridSize {
        columns: 2,
        rows: 1,
    };
    let mut made = Terminal::new(one);
    assert_eq!(made.size(), really);
    assert_eq!(
        made.latest().frame.map(|frame| frame.size()),
        Some(really),
        "and so does its frame"
    );
    let mut told = Terminal::new(SIZE);
    assert_eq!(told.size(), SIZE);
    told.resize(one);
    assert_eq!(told.size(), really);
}

#[test]
fn the_frame_is_of_the_screen_in_front() {
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(terminal.feed(b"main\x1b[?1049h\x1b[Halt"), b"");
    assert_eq!(terminal.latest(), frame(["alt", "", ""]));
    assert_eq!(terminal.feed(b"\x1b[?1049l"), b"");
    assert_eq!(terminal.latest(), frame(["main", "", ""]));
}

#[test]
fn a_terminal_is_shown_without_anything_a_program_wrote() {
    let mut terminal = Terminal::new(SIZE);
    assert_eq!(terminal.feed(b"secret"), b"");
    let shown = format!("{terminal:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("columns: 20"), "{shown}");
}

// Whoever runs a shell keeps its terminal on the shell's own thread.
#[test]
fn a_terminal_can_be_handed_to_another_thread() {
    fn handed_over<T: Send>() {}
    handed_over::<Terminal>();
}

// A terminal is what a shell is without its thread, so it names
// nothing that runs one, draws one or opens a window, and reaches
// the terminal library only through the screen.
#[test]
fn a_terminal_names_no_window_gpu_view_engine_or_library_crate() {
    let manifest = include_str!("../Cargo.toml");
    for banned in [
        "winit",
        "wgpu",
        "alacritty",
        "vte",
        "flux-renderer",
        "flux-window",
        "flux-drawlist",
        "flux-views",
        "flux-engine",
        "flux-mux",
        "flux-pty",
        "flux-shellsession",
    ] {
        assert!(
            !manifest.contains(banned),
            "flux-terminal must not depend on {banned}: it is fed bytes and gives a frame, and knows nothing of who runs or shows it"
        );
    }
}
