use flux_blocks::Scrollback;
use flux_marks::{MarkKind, ShellMark};
use flux_palette::Palette;
use flux_screenbuffer::{Batch, Cleared, Feed, Happened, NotWhole, OscEnd, Screen, ScreenBuffer};

use crate::answers::Answers;
use crate::color_question::{self, Answer};
use crate::marks::{MarkRead, MarkReader};

// Feeds the screen what a program wrote and acts on each thing that
// happens in it, the screen then as it was at that thing's byte.
// This is the one place that can: whoever holds a terminal is given
// only what it must do itself, the bytes to write back to the
// program, in the order they came. It is handed the screen and the
// lines kept by the one that owns both (`Output::feed`), and by
// nobody else.
//
// Every kind of thing is named, so a kind the screen comes to tell
// stops the build here and is not dropped unseen.
pub(crate) fn feed(
    screen: &mut ScreenBuffer,
    scrollback: &mut Scrollback,
    palette: &Palette,
    marks: &mut Option<MarkReader>,
    bytes: &[u8],
) -> Fed {
    let mut answers = Answers::default();
    let mut wiped = false;
    let mut feed = screen.feed(bytes);
    while let Some(happened) = feed.step() {
        match happened {
            Happened::Osc { payload, ended } => {
                answers.colors_answered(osc(&payload, ended, palette));
                match marks.as_mut().and_then(|marks| marks.osc(&payload)) {
                    Some(MarkRead::Whole(mark)) => marked(&mark, feed.screen()),
                    Some(MarkRead::Broken(kind)) => mark_broken(kind),
                    None => {}
                }
            }
            Happened::OscNotWhole(why) => osc_not_whole(why),
            Happened::Cleared(what) => wiped |= cleared(what, &mut feed, scrollback),
            Happened::Reset => {
                reset(scrollback);
                wiped = true;
            }
            Happened::Switched(to) => switched(to),
            Happened::Batch(batch) => batched(batch),
            Happened::Replied(reply) => answers.screen_answered(reply),
            Happened::RowsWait => keep_waiting(&mut feed, scrollback),
        }
    }
    Fed {
        answers: answers.into_bytes(),
        wiped,
    }
}

// What a feed came to, for the one who owns the screen and the
// lines kept: what the program is answered, and whether the lines
// kept were wiped in it, which a view scrolled back among them is
// put at rest for.
pub(crate) struct Fed {
    pub(crate) answers: Vec<u8>,
    pub(crate) wiped: bool,
}

// What a program is to be answered for an OSC. A question about a
// color is the one kind answered: from the palette the terminal was
// made with, ended as it was asked, and at the place the OSC is
// told, so a program that asks its cursor's place, a color and then
// what the terminal is reads the three answers in that order.
//
// This is handed the program's bytes, so it is not handed the
// answers: it gives back `Answer`s, which hold none of them
// (`answers.rs`). A shell's mark is read beside this (`marks.rs`),
// and is answered nothing. No other OSC is read yet: a copy to the
// clipboard (T6d) and a title (T9) are told to whoever holds the
// terminal, and neither is an answer.
fn osc(payload: &[u8], ended: OscEnd, palette: &Palette) -> Vec<Answer> {
    color_question::answers(payload, ended, palette)
}

// One mark of the pane's own shell, the screen as it was at the
// mark's last byte. The step that cuts what is written into blocks
// (B2a) acts here. It must take rows that are on the screen, down to
// the mark (`Feed::lift_above_cursor`, `Feed::lift_all`), so it will
// be handed the feed and not only its screen.
fn marked(mark: &ShellMark, screen: &ScreenBuffer) {
    let cursor = screen.cursor();
    log::debug!(
        "a shell's mark at column {}, row {}: {mark:?}",
        cursor.column(),
        cursor.row()
    );
}

// A command whose end is broken is still to be ended (B2a).
const fn mark_broken(_kind: Option<MarkKind>) {}

// By its kind alone: an OSC holds what a program wrote.
fn osc_not_whole(why: NotWhole) {
    log::debug!("an OSC is not read, as it did not come whole: {why:?}");
}

// The rows that have left the screen's top are taken out of it and
// kept as lines. The screen says when they must be (`RowsWait`),
// and what a feed leaves above the screen is kept after it
// (`Output::feed`), so the screen holds above it only the start
// of the line that goes on onto it.
fn keep_waiting(feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
    scrollback.keep(&feed.lift());
}

// What a program's clear does to the lines kept, on the main
// screen. A clear told with the alternate screen in front changes
// nothing kept: that screen has nothing above it.
//
// A clear of the screen puts the floor after every line there is:
// the pane shows nothing from before the clear, however tall it is
// made, and what was above it is kept, a scroll away. An erase of
// the whole screen moved its rows off its top, and those are kept
// first, under the floor with the rest. The column mode's clear
// blanked the rows where they were and moved none: there the floor
// alone keeps the lines above from being drawn over a screen their
// program has just cleared.
//
// An erase of the scrollback empties the lines kept: the screen
// has already let go of the rows that waited above it. True where
// the lines kept were wiped.
fn cleared(what: Cleared, feed: &mut Feed<'_>, scrollback: &mut Scrollback) -> bool {
    if feed.screen().in_front() == Screen::Alternate {
        return false;
    }
    match what {
        Cleared::Screen => {
            keep_waiting(feed, scrollback);
            scrollback.floor_here();
            false
        }
        Cleared::Scrollback => {
            scrollback.wipe();
            true
        }
    }
}

// The screen and what waited above it are gone, and the lines kept
// go with them. Every mode is as at the start, which is the
// screen's to hold.
fn reset(scrollback: &mut Scrollback) {
    scrollback.wipe();
}

// Nothing is lifted while the alternate screen is in front, which
// the screen holds itself: a lift there gives no row. Blocks will
// have more to do here (B2a).
const fn switched(_to: Screen) {}

// A batch's changes are shown as one, a mark inside it among them
// (B2a): the screen never holds a batch's bytes back itself.
const fn batched(_batch: Batch) {}
