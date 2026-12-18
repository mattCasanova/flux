//! Scenes of the input bars.

use crate::stage::{Camera, Stage};
use flux_renderer::{CursorStyle, InputBar, InputPaint};
use flux_types::{Color, Scene};

fn bar(
    stage: Stage,
    text: &str,
    cursor: Option<(usize, usize)>,
    paint: Vec<InputPaint>,
) -> InputBar {
    InputBar {
        origin: [stage.px(20.5), stage.px(200.0)],
        width: stage.px(600.0),
        text: text.into(),
        cursor,
        paint,
        suggestion: None,
    }
}

const fn paint(start: usize, end: usize, color: Option<Color>, underline: bool) -> InputPaint {
    InputPaint {
        start,
        end,
        color,
        underline,
    }
}

/// A command word in one color, a path underlined, and dim text
/// after the cursor: what is offered but not yet typed.
pub(super) fn painted() -> Vec<InputPaint> {
    vec![
        paint(0, 3, Some(Color::new(0.5, 0.9, 0.5, 1.0)), false),
        paint(4, 14, None, true),
        paint(14, 22, Some(Color::new(0.5, 0.5, 0.6, 1.0)), false),
        paint(30, 900, Some(Color::new(1.0, 0.3, 0.3, 1.0)), true),
    ]
}

const TYPED: &str = "git crates/ab/ghost-text and more";
/// A command with wide characters in it: each takes two cells.
const WIDE: &str = "echo \u{65e5}\u{672c}\u{8a9e} && ls";
const LINES: &str = "for f in *.rs\ndo\n  wc -l $f # 日本語\ndone";

struct InputCase {
    name: &'static str,
    /// The text, and how many times over it is typed.
    text: (&'static str, usize),
    cursor: Option<(usize, usize)>,
    /// Whether parts of the text have paint of their own.
    painted: bool,
    /// How the cursor is drawn, and whether it is in the on half of
    /// a blink.
    how: (CursorStyle, bool),
}

const BLOCK: (CursorStyle, bool) = (CursorStyle::Block, true);
const UNDERLINE: (CursorStyle, bool) = (CursorStyle::Underline, true);

const INPUT_CASES: [InputCase; 14] = [
    InputCase {
        name: "input-empty",
        text: ("", 1),
        cursor: Some((0, 0)),
        painted: false,
        how: BLOCK,
    },
    InputCase {
        name: "input-typed",
        text: (TYPED, 1),
        cursor: Some((0, 14)),
        painted: false,
        how: BLOCK,
    },
    InputCase {
        name: "input-cursor-on-a-letter",
        text: (TYPED, 1),
        cursor: Some((0, 5)),
        painted: false,
        how: BLOCK,
    },
    InputCase {
        name: "input-not-in-focus",
        text: (TYPED, 1),
        cursor: None,
        painted: true,
        how: BLOCK,
    },
    InputCase {
        name: "input-painted",
        text: (TYPED, 1),
        cursor: Some((0, 14)),
        painted: true,
        how: BLOCK,
    },
    InputCase {
        name: "input-painted-cursor-on-underline",
        text: (TYPED, 1),
        cursor: Some((0, 6)),
        painted: true,
        how: BLOCK,
    },
    InputCase {
        name: "input-underline-cursor",
        text: (TYPED, 1),
        cursor: Some((0, 6)),
        painted: true,
        how: UNDERLINE,
    },
    InputCase {
        name: "input-cursor-blinked-off",
        text: (TYPED, 1),
        cursor: Some((0, 6)),
        painted: true,
        how: (CursorStyle::Block, false),
    },
    InputCase {
        name: "input-lines",
        text: (LINES, 1),
        cursor: Some((2, 4)),
        painted: true,
        how: BLOCK,
    },
    InputCase {
        name: "input-lines-underline-cursor",
        text: (LINES, 1),
        cursor: Some((3, 4)),
        painted: false,
        how: UNDERLINE,
    },
    InputCase {
        name: "input-wide-cursor-on-a-wide-character",
        text: (WIDE, 1),
        cursor: Some((0, 6)),
        painted: true,
        how: BLOCK,
    },
    InputCase {
        name: "input-wide-cursor-after",
        text: (WIDE, 1),
        cursor: Some((0, 9)),
        painted: false,
        how: UNDERLINE,
    },
    InputCase {
        name: "input-long",
        text: ("x", 300),
        cursor: Some((0, 300)),
        painted: false,
        how: BLOCK,
    },
    InputCase {
        name: "input-cursor-off-the-text",
        text: (TYPED, 1),
        cursor: Some((5, 2)),
        painted: false,
        how: BLOCK,
    },
];

/// A bar with the rest of a past command offered after its cursor.
struct Suggested {
    name: &'static str,
    text: &'static str,
    /// At the end of the text.
    cursor: (usize, usize),
    rest: &'static str,
    /// Whether the text has paint of its own (it never reaches the
    /// rest).
    painted: bool,
    how: (CursorStyle, bool),
}

/// Offered after the cursor, dim: under a block cursor; on a second
/// line, cut at its own first newline, under an underline; with a
/// wide character first, which the block covers whole; cut at the
/// bar's edge, with `…` in its last cell.
const SUGGESTED: [Suggested; 4] = [
    Suggested {
        name: "input-suggested",
        text: "git crates/ab",
        cursor: (0, 13),
        rest: "/ghost-text and more",
        painted: true,
        how: BLOCK,
    },
    Suggested {
        name: "input-suggested-lines",
        text: "for f in *.rs\ndo wc -l $",
        cursor: (1, 10),
        rest: "f\ndone",
        painted: false,
        how: UNDERLINE,
    },
    Suggested {
        name: "input-suggested-wide",
        text: "echo ",
        cursor: (0, 5),
        rest: "\u{65e5}\u{672c}\u{8a9e} && ls",
        painted: false,
        how: BLOCK,
    },
    Suggested {
        name: "input-suggested-cut",
        text: "git log",
        cursor: (0, 7),
        rest: " --oneline --graph --decorate --all --since=2.weeks --author=nobody \
               --format=%h%x09%an%x09%s -- crates/flux-renderer crates/flux-types",
        painted: false,
        how: BLOCK,
    },
];

pub(crate) fn input_bar_scenes(camera: &mut Camera) {
    for case in INPUT_CASES {
        camera.shot(case.name, |renderer, stage| {
            let text = case.text.0.repeat(case.text.1);
            let paint = if case.painted { painted() } else { Vec::new() };
            renderer.set_cursor(case.how.0, case.how.1);
            renderer.set_input_bars(&[bar(stage, &text, case.cursor, paint)]);
        });
    }
    for case in SUGGESTED {
        camera.shot(case.name, |renderer, stage| {
            let paint = if case.painted { painted() } else { Vec::new() };
            let mut bar = bar(stage, case.text, Some(case.cursor), paint);
            bar.suggestion = Some(case.rest.into());
            renderer.set_cursor(case.how.0, case.how.1);
            renderer.set_input_bars(&[bar]);
        });
    }
    camera.shot("input-two-bars", |renderer, stage| {
        let mut narrow = bar(stage, TYPED, None, Vec::new());
        narrow.origin = [stage.px(400.0), stage.px(320.0)];
        narrow.width = stage.px(9.0);
        let wide = bar(stage, LINES, Some((1, 2)), painted());
        renderer.set_input_bars(&[wide, narrow]);
        // A scene that does not name the bars leaves them up.
        renderer.draw(&Scene::default());
    });
}
