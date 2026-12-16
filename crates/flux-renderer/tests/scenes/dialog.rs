//! Scenes of the dialog: the question asked before quitting, with a
//! button under the pointer, and in windows too small for it.

use crate::stage::Camera;
use flux_renderer::{Dialog, DialogHit};

fn quit(lines: &[&str]) -> Dialog {
    Dialog {
        title: format!("{} commands are still running", lines.len()),
        lines: lines.iter().map(|line| (*line).to_string()).collect(),
        confirm: "Quit anyway".into(),
        cancel: "Cancel".into(),
        hint: "Enter quits · Esc cancels".into(),
    }
}

const RUNNING: [&str; 5] = [
    "claude — fix the flaky scroll test",
    "cargo — flux",
    "a command with a name much longer than the box is wide, to be cut — a tab",
    "vim — notes",
    "and 3 more",
];

pub(crate) fn dialog_scenes(camera: &mut Camera) {
    let bare = Dialog {
        title: "Quit Flux?".into(),
        confirm: "Quit".into(),
        cancel: "Cancel".into(),
        ..Dialog::default()
    };
    for (name, dialog, hover) in [
        ("dialog-quit", quit(&RUNNING[..2]), None),
        ("dialog-quit-many", quit(&RUNNING), None),
        ("dialog-quit-no-lines", bare, None),
        (
            "dialog-quit-over-confirm",
            quit(&RUNNING[..2]),
            Some(DialogHit::Confirm),
        ),
        (
            "dialog-quit-over-cancel",
            quit(&RUNNING[..2]),
            Some(DialogHit::Cancel),
        ),
    ] {
        camera.shot(name, |renderer, _| {
            assert!(renderer.set_dialog(Some(&dialog)), "{name} fits");
            if let Some(over) = hover {
                renderer.set_dialog_hover(over);
            }
        });
    }
    // Windows too small for it: narrower (no hint), shorter (fewer
    // lines, then none and less padding), and at last too small for
    // its buttons, where nothing is drawn and the caller is told.
    for (name, window, fits) in [
        ("dialog-quit-narrow-window", (260.0, 400.0), true),
        ("dialog-quit-short-window", (700.0, 190.0), true),
        ("dialog-quit-tight-window", (300.0, 126.0), true),
        ("dialog-quit-tiny-window", (120.0, 90.0), false),
    ] {
        camera.shot(name, |renderer, stage| {
            let (width, height) = stage.pixels(window);
            renderer.resize(width, height);
            let fitted = renderer.set_dialog(Some(&quit(&RUNNING)));
            assert_eq!(fitted, fits, "{name} on {}", stage.name);
        });
    }
}
