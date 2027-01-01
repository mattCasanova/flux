use std::time::Instant;

use flux_clipboard::Held;
use flux_input::Dropped;
use flux_notices::Notice;

use super::{Handed, State, keys, pointer, refusal};
use crate::constants::{
    FILES_NOT_TAKEN, NAME_NOT_TYPED, PASTE_NOT_SENT, PASTE_TOO_LONG, PICTURE_ONLY,
};
use crate::typing::{Outcome, Pasted};

// What the clipboard holds is read, handed to whoever has the keys,
// and what came of it said on screen. That is all: who takes it,
// what it is typed as and whether files are taken at all are the
// taker's to say (`keys.rs`, and what fills a pane).
//
// The clipboard is read here, on the thread that draws, when the
// action runs: an exception to the rule that work which waits on
// something outside Flux is not done on that thread, with its
// reason and its cost in this crate's `CLAUDE.md` ("Paste"), for
// Matt to rule on.
//
// Nothing pasted is in the log, at any level, and no line says how
// much there was: it is what the person copied.
pub(super) fn paste(state: &mut State, now: Instant) {
    let held = match state.clipboard.read() {
        Ok(held) => held,
        Err(unread) => {
            return refusal::refuse(state, "nothing is pasted", &flux_log::chain(&unread), now);
        }
    };
    let pasted = match &held {
        Held::Files(files) => Pasted::Files(files),
        Held::Text(text) => Pasted::Text(text),
        // The old Flux's: Flux pastes no picture, and says which
        // key does.
        Held::Picture => {
            log::info!("the clipboard holds a picture and no text: nothing is pasted");
            return state
                .notices
                .say(Notice::info(PICTURE_ONLY.to_owned()), now);
        }
        Held::Nothing => return log::debug!("the clipboard holds nothing to paste"),
    };
    hand(state, pasted, now);
}

// The old Flux's: a file dropped on the window is a file pasted, its path
// typed where a key would go. Let go over a pane, it is that pane's, which
// has the keys first as for a press on it (Matt, 2027-01-01). With no place
// said, or one that is no pane's, it is the pane in focus that has it.
pub(super) fn dropped(state: &mut State, dropped: &Dropped, handed: Handed<'_>) {
    if let Some(at) = dropped.at {
        pointer::let_go_of_a_file(state, at, handed);
    }
    hand(
        state,
        Pasted::Files(std::slice::from_ref(&dropped.file)),
        handed.now,
    );
}

fn hand(state: &mut State, pasted: Pasted<'_>, now: Instant) {
    match keys::paste(state, pasted).outcome {
        Outcome::Nothing | Outcome::Taken => {}
        // A paste is one send, whole or not at all. One a shell did
        // not take is said on screen: the person saw nothing
        // arrive. A key refused is the log's alone, as the next key
        // says the same.
        Outcome::Refused => refusal::refuse(state, "nothing is pasted", &PASTE_NOT_SENT, now),
        Outcome::TooLong => {
            log::info!("nothing is pasted: it is too long for the box");
            refusal::show(state, &PASTE_TOO_LONG, now);
        }
        Outcome::FilesNotTaken => {
            log::info!("files are not pasted: what has the keys takes none");
            refusal::show(state, &FILES_NOT_TAKEN, now);
        }
        Outcome::NamesLeftOut => {
            log::info!("a file is not pasted: its name is not text, or holds a control character");
            refusal::show(state, &NAME_NOT_TYPED, now);
        }
    }
}
