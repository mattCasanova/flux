use flux_palette::Palette;
use flux_screenbuffer::{Batch, Cleared, Happened, NotWhole, OscEnd, Screen, ScreenBuffer};

use crate::answers::Answers;
use crate::color_question::{self, Answer};

// Feeds the screen what a program wrote and acts on each thing that
// happens in it, the screen then as it was at that thing's byte.
// This is the one place that can: whoever holds a terminal is given
// only what it must do itself, the bytes to write back to the
// program, in the order they came.
//
// Every kind of thing is named, so a kind the screen comes to tell
// stops the build here and is not dropped unseen.
pub(crate) fn feed(screen: &mut ScreenBuffer, palette: &Palette, bytes: &[u8]) -> Vec<u8> {
    let mut answers = Answers::default();
    let mut feed = screen.feed(bytes);
    while let Some(happened) = feed.step() {
        match happened {
            Happened::Osc { payload, ended } => {
                answers.colors_answered(osc(&payload, ended, palette));
            }
            Happened::OscNotWhole(why) => osc_not_whole(why),
            Happened::Cleared(what) => cleared(what),
            Happened::Reset => reset(),
            Happened::Switched(to) => switched(to),
            Happened::Batch(batch) => batched(batch),
            Happened::Replied(reply) => answers.screen_answered(reply),
            Happened::RowsWait => rows_wait(),
        }
    }
    answers.into_bytes()
}

// What a program is to be answered for an OSC. A question about a
// color is the one kind answered: from the palette the terminal was
// made with, ended as it was asked, and at the place the OSC is
// told, so a program that asks its cursor's place, a color and then
// what the terminal is reads the three answers in that order.
//
// This is handed the program's bytes, so it is not handed the
// answers: it gives back `Answer`s, which hold none of them
// (`answers.rs`). No other OSC is read yet. A shell's mark starts or
// ends a block and lifts its rows off the screen (step T2c); a copy
// to the clipboard (T6d) and a title (T9) are told to whoever holds
// the terminal, and neither is an answer.
fn osc(payload: &[u8], ended: OscEnd, palette: &Palette) -> Vec<Answer> {
    color_question::answers(payload, ended, palette)
}

// By its kind alone: an OSC holds what a program wrote.
fn osc_not_whole(why: NotWhole) {
    log::debug!("an OSC is not read, as it did not come whole: {why:?}");
}

// A clear of the screen ends what a block shows of it, and a clear
// of the scrollback drops the rows lifted so far (step T2c).
const fn cleared(_what: Cleared) {}

// As both clears at once, with every mode as at the start (T2c).
const fn reset() {}

// No row is lifted while the alternate screen is in front (T2c).
const fn switched(_to: Screen) {}

// A batch's changes are shown as one, a mark inside it among them
// (step T2c): the screen never holds a batch's bytes back itself.
const fn batched(_batch: Batch) {}

// The rows that have left the screen's top are lifted here and kept
// as lines (step LF3). Until then nothing lifts them: they stay in
// the screen, which shows them again when it is made larger, and
// past its bound the oldest goes.
//
// LF3's debt: once the terminal lifts each time it is told, a row
// that goes past the screen's bound with no lift before it is a
// should-not-happen. It is then to be counted and said in the log
// with the count, once an episode, and not once a row.
const fn rows_wait() {}
