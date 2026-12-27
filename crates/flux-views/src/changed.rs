use flux_cells::Ansi;
use flux_color::Color;
use flux_paneframe::Changed;
use flux_theme::Theme;

use crate::constants::{CHANGED_ADDED, CHANGED_AND_MORE, CHANGED_REMOVED, CHANGED_THEN_LINES};

// A count of what is changed is drawn in runs, one after the other, each
// in its color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tone {
    // The color of whatever says it.
    Own,
    Added,
    Removed,
}

// The old Flux's count, `3 · +58 −9`: files, then lines. None where
// nothing is changed.
pub(crate) fn said(changes: Changed) -> Option<Vec<(Tone, String)>> {
    let more = if changes.and_more {
        CHANGED_AND_MORE
    } else {
        ""
    };
    (changes.files > 0).then(|| {
        vec![
            (
                Tone::Own,
                format!("{}{more}{CHANGED_THEN_LINES}", changes.files),
            ),
            (Tone::Added, format!("{CHANGED_ADDED}{} ", changes.added)),
            (
                Tone::Removed,
                format!("{CHANGED_REMOVED}{}", changes.removed),
            ),
        ]
    })
}

// The old Flux's: the count of files in the terminal's magenta, and the
// lines in its green and red.
pub(crate) fn own_color(theme: &Theme) -> Color {
    theme.indexed(Ansi::Magenta.number())
}

pub(crate) fn color_of(tone: Tone, theme: &Theme) -> Color {
    match tone {
        Tone::Own => own_color(theme),
        Tone::Added => theme.indexed(Ansi::Green.number()),
        Tone::Removed => theme.indexed(Ansi::Red.number()),
    }
}
