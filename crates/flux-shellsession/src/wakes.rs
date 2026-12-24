use std::sync::atomic::{AtomicU8, Ordering};

// Whether the pane is on screen.
const SHOWN: u8 = 1;
// A wake is out and no frame has been taken since.
const WOKEN: u8 = 1 << 1;
// The screen changed while the pane was not on screen.
const MISSED: u8 = 1 << 2;

// When the loop is woken for a shell, and when it is not. Each of
// these says whether the wake is to be called now; none calls it.
//
// Wakes are merged: once one is out, no other is until a frame is
// taken. A pane that is not on screen is woken for no change to its
// screen, only for something that happened: its shell ended, or its
// facts are others than the last take gave.
//
// Shown again, it is woken if its screen changed meanwhile, and
// also if a wake was out when it was hidden and no frame was taken
// since: whoever was woken may have taken none, the pane being
// hidden, and would never come. Where the loop still holds that
// first wake the two are merged there. One wake too many is a take
// that finds nothing; one too few is a screen that stays stale.
//
// The reader's thread and the one that draws both ask, so the three
// facts are one number, changed in one step each time.
#[derive(Debug)]
pub(crate) struct Wakes {
    state: AtomicU8,
}

impl Wakes {
    pub(crate) const fn new() -> Self {
        Self {
            state: AtomicU8::new(SHOWN),
        }
    }

    #[must_use]
    pub(crate) fn changed(&self) -> bool {
        let before = self.change(|state| {
            if state & SHOWN == 0 {
                state | MISSED
            } else {
                state | WOKEN
            }
        });
        before & SHOWN != 0 && before & WOKEN == 0
    }

    #[must_use]
    pub(crate) fn happened(&self) -> bool {
        self.change(|state| state | WOKEN) & WOKEN == 0
    }

    // Called under the lock the frame is taken under, as `changed` is
    // under the one it is fed under: a change that lands after the take
    // must wake again, or it is shown only when something else wakes
    // the loop.
    pub(crate) fn taken(&self) {
        self.change(|state| state & !(WOKEN | MISSED));
    }

    #[must_use]
    pub(crate) fn show(&self, shown: bool) -> bool {
        if !shown {
            self.change(|state| state & !SHOWN);
            return false;
        }
        let before = self.change(|state| {
            if owed_when_shown(state) {
                (state & !MISSED) | SHOWN | WOKEN
            } else {
                state | SHOWN
            }
        });
        owed_when_shown(before)
    }

    // The state before the change.
    fn change<C: Fn(u8) -> u8>(&self, to: C) -> u8 {
        self.state.update(Ordering::SeqCst, Ordering::SeqCst, to)
    }
}

// A pane already shown is owed nothing by being shown again: the
// wake that is out for it will be answered by a take.
const fn owed_when_shown(state: u8) -> bool {
    state & SHOWN == 0 && state & (MISSED | WOKEN) != 0
}

#[cfg(test)]
mod tests {
    use super::Wakes;

    #[test]
    fn the_first_change_wakes_and_no_other_does_until_a_frame_is_taken() {
        let wakes = Wakes::new();
        assert!(wakes.changed());
        assert!(!wakes.changed());
        assert!(!wakes.changed());
        wakes.taken();
        assert!(wakes.changed());
        assert!(!wakes.changed());
    }

    #[test]
    fn a_pane_not_shown_is_not_woken_for_a_change_to_its_screen() {
        let wakes = Wakes::new();
        assert!(!wakes.show(false));
        for _ in 0..100_u32 {
            assert!(!wakes.changed());
        }
    }

    #[test]
    fn shown_again_it_is_woken_once_if_its_screen_changed_meanwhile() {
        let wakes = Wakes::new();
        assert!(!wakes.show(false));
        assert!(!wakes.changed());
        assert!(wakes.show(true));
        assert!(!wakes.show(true), "once");
        assert!(!wakes.changed(), "and that wake is merged with the next");
        wakes.taken();
        assert!(wakes.changed());
    }

    #[test]
    fn shown_again_with_nothing_changed_it_is_not_woken() {
        let wakes = Wakes::new();
        assert!(!wakes.show(false));
        assert!(!wakes.show(true));
        assert!(wakes.changed(), "and a change now wakes it");
    }

    #[test]
    fn a_frame_taken_while_not_shown_has_seen_what_changed() {
        let wakes = Wakes::new();
        assert!(!wakes.show(false));
        assert!(!wakes.changed());
        wakes.taken();
        assert!(!wakes.show(true));
    }

    #[test]
    fn something_that_happened_wakes_a_pane_whether_or_not_it_is_shown() {
        let hidden = Wakes::new();
        assert!(!hidden.show(false));
        assert!(!hidden.changed());
        assert!(hidden.happened());
        assert!(!hidden.happened(), "merged until a frame is taken");

        let shown = Wakes::new();
        assert!(shown.happened());
        assert!(!shown.changed(), "one wake for both");
        shown.taken();
        assert!(shown.happened());
    }

    // A step wakes; the pane is hidden before that wake is answered;
    // whoever was woken takes nothing, as the pane is hidden. Shown
    // again with nothing more read, the screen still holds what
    // nobody took.
    #[test]
    fn hidden_with_a_wake_out_and_unanswered_it_is_woken_when_shown_again() {
        let wakes = Wakes::new();
        assert!(wakes.changed());
        assert!(!wakes.show(false));
        assert!(wakes.show(true));
        assert!(!wakes.show(true), "once");
        assert!(!wakes.changed(), "and that wake is merged with the next");
    }

    #[test]
    fn hidden_with_a_wake_out_and_more_read_meanwhile_it_is_woken_when_shown_again() {
        let wakes = Wakes::new();
        assert!(wakes.changed());
        assert!(!wakes.show(false));
        assert!(!wakes.changed());
        assert!(wakes.show(true));
        assert!(!wakes.show(true), "once");
    }

    #[test]
    fn a_wake_answered_by_a_take_while_hidden_leaves_nothing_owed_when_shown() {
        let wakes = Wakes::new();
        assert!(wakes.changed());
        assert!(!wakes.show(false));
        wakes.taken();
        assert!(!wakes.show(true));
    }

    #[test]
    fn a_pane_that_is_shown_is_not_woken_by_being_shown() {
        let wakes = Wakes::new();
        assert!(wakes.changed());
        assert!(!wakes.show(true), "the wake that is out will be answered");
    }
}
