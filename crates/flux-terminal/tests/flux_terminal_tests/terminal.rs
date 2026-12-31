use flux_cells::{Ansi, Cell, CellColor, Cursor, CursorShape, Mark, Row};
use flux_math::{GridSize, PixelSize};
use flux_paneframe::{Facts, Latest, Modes, Mouse, PaneFrame, Screen};
use flux_terminal::Terminal;
use flux_testlog::{at, logged};
use log::Level;

use crate::helpers::{SIZE, setup};

const WIDER: GridSize = GridSize {
    columns: 30,
    rows: 3,
};

const NOTHING_ASKED: Modes = Modes {
    app_cursor: false,
    in_front: Screen::Main,
    mouse: Mouse::NotAsked,
    mouse_sgr: false,
    alternate_scroll: true,
    bracketed_paste: false,
    focus_reports: false,
};

// A screen of `rows` with its cursor at `column` and `row`.
fn frame(rows: [&str; 3], (column, row): (u16, u16)) -> Latest {
    Latest {
        frame: Some(of(SIZE, &rows, Cursor::at(column, row))),
        ended: false,
        modes: NOTHING_ASKED,
        facts: Facts::NONE,
        replies: Vec::new(),
        started: Vec::new(),
        names: None,
        copies: Vec::new(),
    }
}

fn of(size: GridSize, rows: &[&str], cursor: Cursor) -> PaneFrame {
    PaneFrame::new(size, rows.iter().copied().map(Row::from).collect()).with_cursor(cursor)
}

const NOTHING_NEW: Latest = Latest {
    frame: None,
    ended: false,
    modes: NOTHING_ASKED,
    facts: Facts::NONE,
    replies: Vec::new(),
    started: Vec::new(),
    names: None,
    copies: Vec::new(),
};

#[test]
fn a_new_terminals_first_take_is_a_frame_of_its_size_with_every_row_empty() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.latest(), frame(["", "", ""], (0, 0)));
}

#[test]
fn bytes_fed_are_in_the_next_frame_taken() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"$ ls\r\nsrc"), b"");
    assert_eq!(terminal.latest(), frame(["$ ls", "src", ""], (3, 1)));
}

#[test]
fn a_frames_cells_have_the_colors_and_the_marks_their_program_asked_for() {
    let mut terminal = Terminal::new(SIZE, setup());
    let _first = terminal.latest();
    let _answers = terminal.feed(b"\x1b[1;31;48;5;236mx\x1b[m y");
    let frame = terminal.latest().frame.expect("a frame after a feed");
    let red_on_gray = Cell::new('x')
        .with(Mark::Bold)
        .with_foreground(Ansi::Red.color())
        .with_background(CellColor::Indexed(236));
    assert_eq!(
        frame.rows()[0].cells(),
        [red_on_gray, Cell::BLANK, Cell::new('y')]
    );
}

// A cursor that moved is a screen that changed, with no cell of it
// written: the take after gives a frame, once.
#[test]
fn a_move_of_the_cursor_alone_is_a_frame_with_the_cursor_at_its_new_place() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"$ ls"), b"");
    assert_eq!(terminal.latest(), frame(["$ ls", "", ""], (4, 0)));
    assert_eq!(terminal.feed(b"\x1b[2D"), b"");
    assert_eq!(terminal.latest(), frame(["$ ls", "", ""], (2, 0)));
    assert_eq!(terminal.latest(), NOTHING_NEW);
    assert_eq!(terminal.feed(b"\x1b[3;7H"), b"");
    assert_eq!(terminal.latest(), frame(["$ ls", "", ""], (6, 2)));
    assert_eq!(terminal.latest(), NOTHING_NEW);
}

#[test]
fn a_frame_says_that_its_program_hid_the_cursor_and_the_shape_it_asked_for() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"ab\x1b[?25l\x1b[6 q"), b"");
    let hidden_bar = Cursor::at(2, 0).asking(CursorShape::Bar).hidden();
    assert_eq!(
        terminal.latest().frame,
        Some(of(SIZE, &["ab", "", ""], hidden_bar))
    );
    assert_eq!(terminal.latest(), NOTHING_NEW);
    assert_eq!(terminal.feed(b"\x1b[?25h\x1b[0 q"), b"");
    assert_eq!(terminal.latest(), frame(["ab", "", ""], (2, 0)));
}

#[test]
fn a_take_with_nothing_fed_since_the_last_says_nothing_new() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"$ "), b"");
    assert_eq!(terminal.latest(), frame(["$", "", ""], (2, 0)));
    assert_eq!(terminal.latest(), NOTHING_NEW);
    assert_eq!(terminal.latest(), NOTHING_NEW);
    assert_eq!(terminal.feed(b"ls"), b"");
    assert_eq!(terminal.latest(), frame(["$ ls", "", ""], (4, 0)));
    assert_eq!(terminal.latest(), NOTHING_NEW);
}

#[test]
fn no_bytes_fed_is_nothing_new() {
    let mut terminal = Terminal::new(SIZE, setup());
    let _first = terminal.latest();
    assert_eq!(terminal.feed(b""), b"");
    assert_eq!(terminal.latest(), NOTHING_NEW);
}

#[test]
fn the_take_after_a_new_size_is_a_frame_of_that_size_with_nothing_fed() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"one\r\ntwo"), b"");
    let _first = terminal.latest();
    let larger = GridSize {
        columns: 30,
        rows: 4,
    };
    terminal.resize(larger);
    assert_eq!(
        terminal.latest(),
        Latest {
            frame: Some(of(larger, &["one", "two", "", ""], Cursor::at(3, 1))),
            ..NOTHING_NEW
        }
    );
    assert_eq!(terminal.latest(), NOTHING_NEW);
}

// A row that leaves the top of the screen is kept, as a line of
// Flux's own, so a pane made shorter and then as tall as it was
// shows it again: the frame draws the lines kept above the screen's
// own rows (`scrollback.rs`).
#[test]
fn the_frame_after_a_shorter_and_then_a_taller_size_holds_the_rows_again() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"$ ls\r\nsrc\r\n$ "), b"");
    assert_eq!(terminal.latest(), frame(["$ ls", "src", "$"], (2, 2)));
    let shorter = GridSize {
        columns: 20,
        rows: 1,
    };
    terminal.resize(shorter);
    assert_eq!(
        terminal.latest().frame,
        Some(of(shorter, &["$"], Cursor::at(2, 0))),
        "the cursor's row is kept in view"
    );
    terminal.resize(SIZE);
    assert_eq!(terminal.latest(), frame(["$ ls", "src", "$"], (2, 2)));
}

// The end is no change to the screen: what was fed before it is
// still the frame of the take after, given once, and that take and
// every one after says the shell has ended.
#[test]
fn a_shells_end_is_said_at_the_take_after_it_and_at_every_take_after() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"bye"), b"");
    assert!(!terminal.latest().ended, "not before its end");
    assert_eq!(terminal.feed(b"!"), b"");
    terminal.end();
    assert_eq!(
        terminal.latest(),
        Latest {
            ended: true,
            ..frame(["bye!", "", ""], (4, 0))
        }
    );
    let ended_and_nothing_new = Latest {
        ended: true,
        ..NOTHING_NEW
    };
    assert_eq!(terminal.latest(), ended_and_nothing_new);
    assert_eq!(terminal.latest(), ended_and_nothing_new);
}

// The pixels a terminal is told are what its program is answered,
// in its place among the other answers wherever the bytes are split.
// Telling them changes nothing the pane shows, so no frame comes of
// it.
#[test]
fn the_pixels_a_terminal_is_told_are_answered_and_are_no_new_frame() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"\x1b[14t"), b"\x1b[4;0;0t", "not known");
    let _first = terminal.latest();
    terminal.pixels_are(PixelSize {
        width: 640,
        height: 408,
    });
    assert_eq!(terminal.latest(), NOTHING_NEW);
    let mut answers = Vec::new();
    for byte in b"\x1b[5n\x1b[14t\x1b[5n" {
        answers.extend(terminal.feed(&[*byte]));
    }
    assert_eq!(answers, b"\x1b[0n\x1b[4;408;640t\x1b[0n");
}

#[test]
fn the_end_alone_gives_no_frame_and_a_new_size_after_it_still_does() {
    let mut terminal = Terminal::new(SIZE, setup());
    let _first = terminal.latest();
    terminal.end();
    assert_eq!(
        terminal.latest(),
        Latest {
            ended: true,
            ..NOTHING_NEW
        }
    );
    terminal.resize(WIDER);
    assert_eq!(
        terminal.latest(),
        Latest {
            frame: Some(of(WIDER, &[""; 3], Cursor::at(0, 0))),
            ended: true,
            modes: NOTHING_ASKED,
            facts: Facts::NONE,
            replies: Vec::new(),
            started: Vec::new(),
            names: None,
            copies: Vec::new(),
        }
    );
}

// A size is told for more than the screen's sake: the same cells of
// other pixels are news for a PTY and none for the screen. Told the
// size it was made at, or the one it was last told, a terminal has
// nothing new, and a new size after it is still a frame.
#[test]
fn told_the_size_it_was_last_told_a_terminal_has_nothing_new() {
    let mut terminal = Terminal::new(SIZE, setup());
    let _first = terminal.latest();
    terminal.resize(SIZE);
    assert_eq!(terminal.latest(), NOTHING_NEW, "the size it was made at");

    terminal.resize(WIDER);
    assert!(terminal.latest().frame.is_some(), "a new size");
    terminal.resize(WIDER);
    terminal.resize(WIDER);
    assert_eq!(terminal.latest(), NOTHING_NEW, "the size last told");
    assert_eq!(terminal.size(), WIDER);
}

// The size told again takes nothing away either: what was fed since
// the last take is still the one frame of the take after.
#[test]
fn the_size_last_told_told_again_leaves_what_was_fed_to_be_taken_once() {
    let mut terminal = Terminal::new(SIZE, setup());
    let _first = terminal.latest();
    assert_eq!(terminal.feed(b"fed"), b"");
    terminal.resize(SIZE);
    assert_eq!(terminal.latest(), frame(["fed", "", ""], (3, 0)));
    terminal.resize(SIZE);
    assert_eq!(terminal.latest(), NOTHING_NEW);
}

// A new size is one other than the size last told, whatever the
// screen took: a screen is never under two columns, so one column
// and then none are two sizes told and one size taken, and whoever
// told the second is still owed its frame.
#[test]
fn a_new_size_the_screen_could_not_take_is_still_a_frame_at_the_take_after() {
    let held = GridSize {
        columns: 2,
        rows: 3,
    };
    let mut terminal = Terminal::new(SIZE, setup());
    terminal.resize(GridSize {
        columns: 1,
        rows: 3,
    });
    assert_eq!(terminal.size(), held);
    assert!(terminal.latest().frame.is_some());
    terminal.resize(GridSize {
        columns: 0,
        rows: 3,
    });
    assert_eq!(terminal.size(), held, "the screen is the size it was");
    assert_eq!(
        terminal.latest().frame.map(|frame| frame.size()),
        Some(held),
        "and the telling was a new one"
    );
    terminal.resize(held);
    assert!(
        terminal.latest().frame.is_some(),
        "as is the size the screen has, when it is not the one last told"
    );
    terminal.resize(held);
    assert_eq!(terminal.latest(), NOTHING_NEW);
}

// The mode is the screen's to keep, so a take says it whether or not
// anything was fed since the last: a key typed between two takes is
// turned into bytes by what the last take said.
#[test]
fn the_cursor_key_mode_a_program_set_is_said_at_the_take_after_and_at_every_take_until_reset() {
    let asked = Modes {
        app_cursor: true,
        ..NOTHING_ASKED
    };
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.latest().modes, NOTHING_ASKED);
    assert_eq!(terminal.feed(b"\x1b[?1h"), b"");
    assert_eq!(
        terminal.latest(),
        Latest {
            modes: asked,
            ..frame(["", "", ""], (0, 0))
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
    assert_eq!(terminal.latest(), frame(["vi", "", ""], (2, 0)));
    assert_eq!(terminal.latest(), NOTHING_NEW);
}

#[test]
fn a_mode_set_and_reset_between_two_takes_is_not_said_at_all() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"\x1b[?1h\x1b[?1l"), b"");
    assert_eq!(terminal.latest(), frame(["", "", ""], (0, 0)));
}

#[test]
fn what_was_asked_outlives_the_shells_end_and_a_new_size() {
    let asked = Modes {
        app_cursor: true,
        ..NOTHING_ASKED
    };
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"\x1b[?1h"), b"");
    terminal.end();
    terminal.resize(WIDER);
    let latest = terminal.latest();
    assert!(latest.ended);
    assert_eq!(latest.modes, asked);
}

// The cursor's place, that the terminal is well, and a mode's state.
#[test]
fn what_the_screen_answers_is_given_back_as_bytes_in_the_order_it_was_asked() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(
        terminal.feed(b"ab\x1b[6n\x1b[5ncd\x1b[?25$p\x1b[6n"),
        b"\x1b[1;3R\x1b[0n\x1b[?25;1$y\x1b[1;5R"
    );
}

#[test]
fn a_question_split_across_two_feeds_is_answered_by_the_feed_that_ends_it() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"\x1b[6"), b"");
    assert_eq!(terminal.feed(b"n"), b"\x1b[1;1R");
}

// Each is acted on where the bytes are fed, or will be: none is
// handed to whoever feeds the terminal, who is given only answers.
#[test]
fn a_thing_of_every_other_kind_gives_back_no_bytes_and_stops_nothing() {
    let mut terminal = Terminal::new(SIZE, setup());
    let bytes = b"a\x1b]133;A\x07\x1b]2;t\x1b\\\x1b[2J\x1b[?2026h\x1b[?1049h\x1b[?1049l\x1b[?2026l\x1b[3J\x1bcb";
    assert_eq!(terminal.feed(bytes), b"");
    assert_eq!(terminal.latest(), frame(["b", "", ""], (1, 0)));
}

#[test]
fn an_osc_that_did_not_come_whole_is_said_at_debug_by_its_kind_alone() {
    let mut terminal = Terminal::new(SIZE, setup());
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
    let mut made = Terminal::new(one, setup());
    assert_eq!(made.size(), really);
    assert_eq!(
        made.latest().frame.map(|frame| frame.size()),
        Some(really),
        "and so does its frame"
    );
    let mut told = Terminal::new(SIZE, setup());
    assert_eq!(told.size(), SIZE);
    told.resize(one);
    assert_eq!(told.size(), really);
}

#[test]
fn the_frame_is_of_the_screen_in_front() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(terminal.feed(b"main\x1b[?1049h\x1b[Halt"), b"");
    let alternate = Modes {
        in_front: Screen::Alternate,
        ..NOTHING_ASKED
    };
    assert_eq!(
        terminal.latest(),
        Latest {
            modes: alternate,
            ..frame(["alt", "", ""], (3, 0))
        },
        "and the take says which"
    );
    assert_eq!(terminal.feed(b"\x1b[?1049l"), b"");
    assert_eq!(terminal.latest(), frame(["main", "", ""], (4, 0)));
}

#[test]
fn a_terminal_is_shown_without_anything_a_program_wrote() {
    let mut terminal = Terminal::new(SIZE, setup());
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
    let manifest = include_str!("../../Cargo.toml");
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
        "flux-theme",
    ] {
        assert!(
            !manifest.contains(banned),
            "flux-terminal must not depend on {banned}: it is fed bytes and gives a frame, and knows nothing of who runs or shows it, nor of a theme, whose colors it is handed"
        );
    }
}
