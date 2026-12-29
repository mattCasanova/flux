// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::ops::Range;

use flux_blocks::{Scrollback, ViewTop};
use flux_cells::{Cursor, CursorShape, Row};
use flux_math::{GridSize, RowPart, RowsTall, RowsUp};
use flux_paneframe::{BoxRoom, BoxStands, Facts, Headed, Latest, Modes, Mouse, PaneFrame, Screen};

const SIZE: GridSize = GridSize {
    columns: 80,
    rows: 24,
};

#[test]
fn a_frame_keeps_the_size_and_the_rows_it_was_made_with() {
    let rows = vec![Row::from("$ ls"), Row::from(""), Row::from("src")];
    let frame = PaneFrame::new(SIZE, rows.clone());
    assert_eq!(frame.size(), SIZE);
    assert_eq!(frame.rows(), rows);
}

#[test]
fn a_frame_may_have_fewer_rows_than_its_screen_has() {
    let frame = PaneFrame::new(SIZE, vec![Row::from("$")]);
    assert_eq!(frame.size().rows, 24);
    assert_eq!(frame.rows().len(), 1);
}

#[test]
fn two_frames_of_the_same_screen_are_equal_and_a_changed_row_is_not() {
    let frame = PaneFrame::new(SIZE, vec![Row::from("$ ls")]);
    assert_eq!(frame, PaneFrame::new(SIZE, vec![Row::from("$ ls")]));
    assert_ne!(frame, PaneFrame::new(SIZE, vec![Row::from("$ la")]));
    let narrower = GridSize {
        columns: 79,
        rows: 24,
    };
    assert_ne!(frame, PaneFrame::new(narrower, vec![Row::from("$ ls")]));
}

#[test]
fn a_frame_has_no_cursor_until_it_is_given_one() {
    let frame = PaneFrame::new(SIZE, vec![Row::from("$ ")]);
    assert_eq!(frame.cursor(), None);
    let cursor = Cursor::at(2, 0).asking(CursorShape::Bar);
    let with = frame.clone().with_cursor(cursor);
    assert_eq!(with.cursor(), Some(cursor));
    assert_eq!((with.size(), with.rows()), (frame.size(), frame.rows()));
}

// A cursor that moved, or was hidden, is a screen that changed.
#[test]
fn two_frames_that_differ_in_their_cursor_alone_are_not_equal() {
    let frame = |cursor| PaneFrame::new(SIZE, vec![Row::from("$ ls")]).with_cursor(cursor);
    assert_eq!(frame(Cursor::at(4, 0)), frame(Cursor::at(4, 0)));
    assert_ne!(frame(Cursor::at(4, 0)), frame(Cursor::at(3, 0)));
    assert_ne!(frame(Cursor::at(4, 0)), frame(Cursor::at(4, 0).hidden()));
    assert_ne!(
        frame(Cursor::at(4, 0)),
        PaneFrame::new(SIZE, vec![Row::from("$ ls")])
    );
}

#[test]
fn what_a_shell_gives_back_holds_its_frame_or_none_where_nothing_is_new() {
    let frame = PaneFrame::new(SIZE, vec![Row::from("$")]);
    let latest = Latest {
        frame: Some(frame.clone()),
        ended: false,
        modes: Modes::default(),
        facts: Facts::NONE,
        replies: Vec::new(),
        started: Vec::new(),
        names: None,
        copies: Vec::new(),
    };
    assert_eq!(latest.frame, Some(frame));
    let nothing_new = Latest {
        frame: None,
        ended: false,
        modes: Modes::default(),
        facts: Facts::NONE,
        replies: Vec::new(),
        started: Vec::new(),
        names: None,
        copies: Vec::new(),
    };
    assert_ne!(latest, nothing_new);
    assert_eq!(nothing_new.frame, None);
}

#[test]
fn what_a_shell_gives_back_says_whether_the_shell_has_ended() {
    let running = Latest {
        frame: None,
        ended: false,
        modes: Modes::default(),
        facts: Facts::NONE,
        replies: Vec::new(),
        started: Vec::new(),
        names: None,
        copies: Vec::new(),
    };
    let ended = Latest {
        frame: None,
        ended: true,
        modes: Modes::default(),
        facts: Facts::NONE,
        replies: Vec::new(),
        started: Vec::new(),
        names: None,
        copies: Vec::new(),
    };
    assert_ne!(running, ended);
    assert!(ended.ended);
}

#[test]
fn what_a_shell_gives_back_says_what_its_program_asked_for_with_a_frame_or_with_none() {
    assert_eq!(
        Modes::default(),
        Modes {
            app_cursor: false,
            in_front: Screen::Main,
            mouse: Mouse::NotAsked,
            mouse_sgr: false,
            alternate_scroll: true,
            bracketed_paste: false,
            focus_reports: false,
        },
        "as a screen is before a program has asked anything"
    );
    let nothing_asked = Latest {
        frame: None,
        ended: false,
        modes: Modes::default(),
        facts: Facts::NONE,
        replies: Vec::new(),
        started: Vec::new(),
        names: None,
        copies: Vec::new(),
    };
    let asked = Latest {
        modes: Modes {
            app_cursor: true,
            ..Modes::default()
        },
        ..nothing_asked.clone()
    };
    assert_ne!(asked, nothing_asked);
    assert!(asked.modes.app_cursor);
    assert_eq!(asked.frame, None);
}

// The views and the shell's side both name this crate so that
// neither names the other: it must name neither back, nor anything
// that draws or runs.
#[test]
fn a_frame_names_no_window_gpu_view_or_engine_crate() {
    let manifest = include_str!("../Cargo.toml");
    for banned in [
        "winit",
        "wgpu",
        "flux-renderer",
        "flux-window",
        "flux-drawlist",
        "flux-views",
        "flux-engine",
        "flux-mux",
    ] {
        assert!(
            !manifest.contains(banned),
            "flux-paneframe must not depend on {banned}: it is values, and knows nothing of what shows them"
        );
    }
}

#[test]
fn a_frame_has_none_of_its_first_row_scrolled_off_until_it_is_said() {
    let frame = PaneFrame::new(SIZE, vec![Row::from("$")]);
    assert_eq!(frame.scrolled_off(), RowPart::NONE);
    let between = frame.clone().with_scrolled_off(RowPart::new(0.5));
    assert_eq!(between.scrolled_off(), RowPart::new(0.5));
    assert_ne!(between, frame);
    assert_eq!(between.rows(), frame.rows());
}

fn runs(frame: &PaneFrame) -> Vec<(f32, Range<usize>)> {
    let runs = frame.runs().into_iter();
    runs.map(|run| (run.top.get(), run.rows)).collect()
}

// With a part of its first row off the top, that much of the row
// after its last is in view: one row more is drawn.
#[test]
fn a_frames_rows_are_its_screens_and_one_more_between_two_rows() {
    let frame = PaneFrame::new(SIZE, vec![Row::from("$")]);
    let rows = usize::from(SIZE.rows);
    assert_eq!(runs(&frame), [(0.0, 0..rows)], "whatever rows it holds");
    let between = frame.with_scrolled_off(RowPart::new(0.25));
    assert_eq!(runs(&between), [(-0.25, 0..rows + 1)]);
    assert_eq!(between.size(), SIZE, "its screen is the size it was");
}

#[test]
fn in_a_room_a_part_of_a_row_taller_the_rows_with_their_tops_in_it_are_drawn() {
    let rows = usize::from(SIZE.rows);
    let over = RowPart::new(0.25);
    let frame = PaneFrame::new(SIZE, vec![Row::from("$")]).with_over(over);
    assert_eq!(runs(&frame), [(0.0, 0..rows + 1)]);
    let at_its_foot = frame.clone().with_scrolled_off(RowPart::new(0.75));
    assert_eq!(runs(&at_its_foot), [(-0.75, 0..rows + 1)]);
    let further = frame.with_scrolled_off(RowPart::new(0.8));
    assert_eq!(runs(&further), [(-0.8, 0..rows + 2)]);
}

#[test]
fn a_frames_rows_end_above_the_box_and_the_last_may_be_cut_there() {
    let mut kept = Scrollback::new(9);
    kept.start_prompt(0, None);
    let whole = PaneFrame::new(SIZE, vec![Row::from("$")]).with_over(RowPart::new(0.5));
    assert_eq!(whole.input_box(), None);
    assert_eq!(whole.room_for_rows(), RowsTall::new(24.5));
    for (tall, left, rows) in [(1.5, 23.0, 23), (1.25, 23.25, 24), (4.0, 20.5, 21)] {
        let room = BoxRoom {
            stands: BoxStands::Open,
            tall: RowsTall::new(tall),
            heads: Some(Headed {
                prompt: kept.newest_prompt().expect("a prompt"),
                command: None,
            }),
        };
        let above = whole.clone().with_input_box(room.clone());
        assert_eq!(above.input_box(), Some(&room));
        assert_eq!(above.room_for_rows(), RowsTall::new(left));
        assert_eq!(runs(&above), [(0.0, 0..rows)], "{tall}");
        assert_eq!(above.size(), SIZE, "its screen is the size it was");
    }
}

// A strip of a row and a half above each of two prompts still on the
// screen, and one row over them.
#[test]
fn the_rows_under_a_strip_lie_its_height_lower_and_fewer_are_in_the_pane() {
    let tall = RowsTall::new(1.5);
    let mut kept = Scrollback::new(9);
    kept.keep(&[Row::from("a")]);
    kept.start_prompt(0, None);
    kept.start_prompt(1, None);
    let under = [Row::from("b"), Row::from("c"), Row::from("d")];
    let column = kept.column(&under, 80).with_strips(tall);
    let at_rest = |pane: u16| {
        let tall_pane = usize::from(pane);
        let (rows, off, strips) = column
            .in_view(
                column.rest(RowsTall::of_rows(tall_pane)),
                RowsTall::of_rows(tall_pane),
            )
            .into_parts();
        PaneFrame::new(GridSize { rows: pane, ..SIZE }, rows)
            .with_scrolled_off(off)
            .with_strips(strips, tall)
    };
    let all = at_rest(9);
    assert_eq!(runs(&all), [(0.0, 0..1), (2.5, 1..2), (5.0, 2..6)]);
    assert_eq!((all.strips().len(), all.strip_height()), (2, tall));
    assert_eq!(runs(&at_rest(4)), [(-0.5, 0..1), (2.0, 1..3)]);
}

// Between a row and the strip of the next, three rows and a half of blank.
#[test]
fn a_blank_is_over_the_strips_of_the_row_it_is_above_and_under_the_row_before() {
    let tall = RowsTall::new(1.5);
    let mut kept = Scrollback::new(9);
    kept.keep(&[Row::from("a")]);
    kept.floor_here();
    kept.start_prompt(0, None);
    let under = [Row::from("b"), Row::from("c")];
    let seven = RowsTall::of_rows(7);
    let column = kept.column(&under, 80).with_strips(tall).on_the_foot(seven);
    let rest = column.rest(seven);
    let framed = |top: ViewTop| {
        let view = column.in_view(top, seven);
        let (blank, typed) = (view.blank(), view.typed().to_vec());
        let (rows, off, strips) = view.into_parts();
        PaneFrame::new(GridSize { rows: 7, ..SIZE }, rows)
            .with_scrolled_off(off)
            .with_strips(strips, tall)
            .with_blank(blank)
            .with_typed(typed)
    };
    let at_rest = framed(rest);
    assert_eq!(runs(&at_rest), [(5.0, 0..2)]);
    assert!(at_rest.is_typed(0) && at_rest.is_typed(1));
    let up = column
        .moved(rest, RowsUp::new(1.0))
        .expect("a row is above");
    let scrolled = framed(up);
    assert_eq!(runs(&scrolled), [(0.0, 0..1), (6.0, 1..2)]);
    assert!(!scrolled.is_typed(0) && scrolled.is_typed(1));
}
