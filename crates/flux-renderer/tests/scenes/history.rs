//! Scenes of the history panel above an input bar.

use crate::stage::Camera;
use flux_renderer::{HistoryPanel, HistoryRow, KeyHint};

const COMMANDS: [(&str, &str); 6] = [
    ("git status --short", "2 minutes ago"),
    (
        "cargo clippy --workspace --all-targets -- -D warnings",
        "1 hour ago",
    ),
    ("for f in *.rs\ndo\n  wc -l $f\ndone", "yesterday"),
    ("ls", ""),
    (
        "rsync -avz --delete --exclude target --exclude .git ~/src/flux/ backup:/srv/flux/",
        "3 weeks ago, on a Tuesday",
    ),
    ("echo 日本語 ❯ ok", "just now"),
];

pub(super) fn history_rows(count: usize) -> Vec<HistoryRow> {
    COMMANDS
        .iter()
        .cycle()
        .take(count)
        .map(|(command, when)| HistoryRow {
            command: (*command).into(),
            when: (*when).into(),
        })
        .collect()
}

pub(super) fn key_hints(count: usize) -> Vec<KeyHint> {
    [
        (vec!["↑", "↓"], "to navigate"),
        (vec!["↵"], "to run"),
        (vec!["esc"], "to close"),
        (vec!["ctrl", "R"], "to search again"),
        (vec![], "and words with no key"),
    ]
    .into_iter()
    .cycle()
    .take(count)
    .map(|(keys, does)| KeyHint {
        keys: keys.into_iter().map(String::from).collect(),
        does: does.into(),
    })
    .collect()
}

pub(super) struct HistoryCase {
    pub(super) name: &'static str,
    pub(super) rows: usize,
    pub(super) selected: Option<usize>,
    pub(super) hints: usize,
    /// The panel's left edge and width, in points.
    pub(super) span: (f32, f32),
}

pub(super) const HISTORY_CASES: [HistoryCase; 9] = [
    HistoryCase {
        name: "history-no-rows",
        rows: 0,
        selected: None,
        hints: 3,
        span: (0.0, 640.0),
    },
    HistoryCase {
        name: "history-one",
        rows: 1,
        selected: Some(0),
        hints: 3,
        span: (0.0, 640.0),
    },
    HistoryCase {
        name: "history-many",
        rows: 9,
        selected: Some(4),
        hints: 3,
        span: (0.0, 640.0),
    },
    HistoryCase {
        name: "history-none-lit",
        rows: 6,
        selected: None,
        hints: 2,
        span: (100.5, 500.0),
    },
    HistoryCase {
        name: "history-no-hints",
        rows: 6,
        selected: Some(5),
        hints: 0,
        span: (0.0, 640.0),
    },
    HistoryCase {
        name: "history-more-hints-than-fit",
        rows: 3,
        selected: Some(2),
        hints: 12,
        span: (0.0, 640.0),
    },
    HistoryCase {
        name: "history-narrow",
        rows: 6,
        selected: Some(1),
        hints: 3,
        span: (300.0, 230.0),
    },
    HistoryCase {
        name: "history-very-narrow",
        rows: 6,
        selected: Some(1),
        hints: 3,
        span: (300.0, 70.0),
    },
    HistoryCase {
        name: "history-lit-off-list",
        rows: 2,
        selected: Some(9),
        hints: 1,
        span: (20.0, 400.0),
    },
];

pub(crate) fn history_scenes(camera: &mut Camera) {
    for case in HISTORY_CASES {
        camera.shot(case.name, |renderer, stage| {
            let (_, height) = stage.window();
            let panel = HistoryPanel {
                x: stage.px(case.span.0),
                bottom: height - stage.px(60.0),
                width: stage.px(case.span.1),
                title: "History · matching “cargo” in a title long enough to be cut somewhere"
                    .into(),
                rows: history_rows(case.rows),
                selected: case.selected,
                hints: key_hints(case.hints),
            };
            renderer.set_history_panel(Some(&panel));
        });
    }
}
