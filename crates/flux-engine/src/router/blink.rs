use std::time::Instant;

use flux_mux::PaneId;

use super::{State, keys};
use crate::constants::CURSOR_TURN;

// A blinking cursor's turns (`[cursor] blink`), the old Flux's: on for one
// and off for the next, counted from the last key, so it is never hidden
// while a person types. Whether it blinks at all is the terminal's style,
// which the settings make; this is only where in its turns it is.
#[derive(Debug, Default)]
pub(super) struct Blink {
    // The start of a turn it is on in. None until a key or a tick says
    // what time it is: a state is made with no moment.
    since: Option<Instant>,
    // When it next turns over, by the last look.
    next: Option<Instant>,
    // The pane that was typed at when the last change ended.
    typed_at: Option<PaneId>,
}

impl Blink {
    fn counts_from(&mut self, now: Instant) {
        self.since = Some(now);
        self.next = Some(now + CURSOR_TURN);
    }

    // On in the turn that starts the count, off in the next.
    fn is_on(&self, now: Instant) -> bool {
        let Some(since) = self.since else {
            return true;
        };
        let turns = now.saturating_duration_since(since).as_millis() / CURSOR_TURN.as_millis();
        turns.is_multiple_of(2)
    }
}

// A cursor blinks where the settings say so and a pane is typed at: with
// the keys elsewhere, or the window behind another, none is drawn that
// could.
fn blinks(state: &State) -> bool {
    state.contents.terminal().cursor_blinks() && keys::has_keyboard(state).is_some()
}

pub(super) fn is_on(state: &State, now: Instant) -> bool {
    !blinks(state) || state.blink.is_on(now)
}

// After any change: where typing goes to another pane, or comes back to
// one, its cursor shows at once, as at a key. A window given the keyboard
// again would else wait out what is left of a turn it was not drawn in.
pub(super) fn keep(state: &mut State, now: Instant) {
    let typed_at = keys::has_keyboard(state);
    if typed_at != state.blink.typed_at {
        state.blink.typed_at = typed_at;
        state.blink.counts_from(now);
    }
}

// A key was pressed: the cursor shows at once and its count starts again.
// True when it was not drawn, for a key that changes nothing else on
// screen.
pub(super) fn key(state: &mut State, now: Instant) -> bool {
    let was_off = !is_on(state, now);
    state.blink.counts_from(now);
    was_off
}

// True when the cursor turned over.
pub(super) fn tick(state: &mut State, now: Instant) -> bool {
    if !blinks(state) {
        return false;
    }
    let Some(next) = state.blink.next else {
        state.blink.counts_from(now);
        return false;
    };
    if now < next {
        return false;
    }
    // On its beat, however late this tick came. A tick two turns late
    // draws what was drawn, once.
    let mut after = next;
    while after <= now {
        after += CURSOR_TURN;
    }
    state.blink.next = Some(after);
    true
}

// At once where no count has started, so the first tick starts it.
pub(super) fn next_turn(state: &State, now: Instant) -> Option<Instant> {
    blinks(state).then(|| state.blink.next.unwrap_or(now))
}
