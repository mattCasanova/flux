use flux_screenbuffer::{Batch, Cleared, Happened, NotWhole, OscEnd, Screen, ScreenBuffer};

// Feeds the screen what a program wrote and acts on each thing that
// happens in it, the screen then as it was at that thing's byte.
// This is the one place that can: whoever holds a terminal is given
// only what it must do itself, the bytes to write back to the
// program, in the order they came.
//
// Every kind of thing is named, so a kind the screen comes to tell
// stops the build here and is not dropped unseen.
pub(crate) fn feed(screen: &mut ScreenBuffer, bytes: &[u8]) -> Vec<u8> {
    let mut answers = Vec::new();
    let mut feed = screen.feed(bytes);
    while let Some(happened) = feed.step() {
        match happened {
            Happened::Osc { payload, ended } => osc(&payload, ended),
            Happened::OscNotWhole(why) => osc_not_whole(why),
            Happened::Cleared(what) => cleared(what),
            Happened::Reset => reset(),
            Happened::Switched(to) => switched(to),
            Happened::Batch(batch) => batched(batch),
            Happened::Replied(answer) => answers.extend(answer),
        }
    }
    answers
}

// Nothing reads an OSC yet. A shell's mark starts or ends a block
// and lifts its rows off the screen (step T2c); a question about a
// color is answered here, among the screen's own answers and ended
// as it was asked (T5a); a copy to the clipboard (T6d) and a title
// (T9) are told to whoever holds the terminal.
const fn osc(_payload: &[u8], _ended: OscEnd) {}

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
