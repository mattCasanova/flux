use std::time::Instant;

use flux_keys::Action;

use crate::constants::SAME_PRESS;

// The old Flux's: a chord that is also a menu line's key reaches Flux
// as a key, as a pick in the menu bar, or as both, as the system
// sees fit. Its action must run once. This keeps the last action a
// key ran and the last the menu bar ran, and when, and each asks
// here before it runs one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MenuLink {
    by_key: Option<(Action, Instant)>,
    by_menu: Option<(Action, Instant)>,
}

impl MenuLink {
    pub(crate) const fn new() -> Self {
        Self {
            by_key: None,
            by_menu: None,
        }
    }

    // False when the menu bar has just run `action` for the same
    // press. Else the key's run is noted, and true.
    pub(crate) fn key_may_run(&mut self, action: Action, now: Instant) -> bool {
        if just_ran(self.by_menu, action, now) {
            return false;
        }
        self.by_key = Some((action, now));
        true
    }

    // False when its key has just run `action`: the system sent
    // both. Else the menu's run is noted, and true.
    pub(crate) fn menu_may_run(&mut self, action: Action, now: Instant) -> bool {
        if just_ran(self.by_key, action, now) {
            return false;
        }
        self.by_menu = Some((action, now));
        true
    }
}

fn just_ran(last: Option<(Action, Instant)>, action: Action, now: Instant) -> bool {
    last.is_some_and(|(ran, at)| ran == action && now.saturating_duration_since(at) < SAME_PRESS)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use flux_keys::Action;

    use super::MenuLink;
    use crate::constants::SAME_PRESS;

    const SOON: Duration = Duration::from_millis(5);

    #[test]
    fn a_press_sent_as_a_key_and_then_as_a_pick_runs_once() {
        let pressed = Instant::now();
        let mut link = MenuLink::new();
        assert!(link.key_may_run(Action::NewTab, pressed));
        assert!(!link.menu_may_run(Action::NewTab, pressed + SOON));
    }

    #[test]
    fn a_press_sent_as_a_pick_and_then_as_a_key_runs_once() {
        let pressed = Instant::now();
        let mut link = MenuLink::new();
        assert!(link.menu_may_run(Action::NewTab, pressed));
        assert!(!link.key_may_run(Action::NewTab, pressed + SOON));
    }

    #[test]
    fn another_action_at_the_same_moment_is_a_press_of_its_own() {
        let pressed = Instant::now();
        let mut link = MenuLink::new();
        assert!(link.key_may_run(Action::NewTab, pressed));
        assert!(link.menu_may_run(Action::SplitRight, pressed + SOON));
        assert!(link.key_may_run(Action::ClosePane, pressed + SOON));
    }

    #[test]
    fn the_same_action_a_moment_later_is_another_press() {
        let pressed = Instant::now();
        let mut link = MenuLink::new();
        assert!(link.key_may_run(Action::NewTab, pressed));
        let just_inside = pressed + SAME_PRESS.saturating_sub(Duration::from_millis(1));
        assert!(!link.menu_may_run(Action::NewTab, just_inside));
        assert!(link.menu_may_run(Action::NewTab, pressed + SAME_PRESS));
    }

    // A key held down repeats, and a line can be picked twice with
    // the mouse: neither is the system sending one press twice.
    #[test]
    fn two_keys_running_or_two_picks_running_are_two_presses() {
        let pressed = Instant::now();
        let mut keys = MenuLink::new();
        assert!(keys.key_may_run(Action::NewTab, pressed));
        assert!(keys.key_may_run(Action::NewTab, pressed + SOON));
        let mut picks = MenuLink::new();
        assert!(picks.menu_may_run(Action::NewTab, pressed));
        assert!(picks.menu_may_run(Action::NewTab, pressed + SOON));
    }

    // A pick turned away is not noted, so it cannot turn away the
    // next key in its turn.
    #[test]
    fn a_pick_turned_away_does_not_turn_away_the_next_key() {
        let pressed = Instant::now();
        let mut link = MenuLink::new();
        assert!(link.key_may_run(Action::NewTab, pressed));
        assert!(!link.menu_may_run(Action::NewTab, pressed + SOON));
        assert!(link.key_may_run(Action::NewTab, pressed + SOON + SOON));
    }
}
