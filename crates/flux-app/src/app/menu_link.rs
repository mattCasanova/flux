//! The menu bar's end in the app: the actions picked there, and
//! what keeps a chord that is also a menu item's key from running
//! twice.

use std::sync::mpsc::Receiver;
use std::time::Instant;

use crate::keys::Action;

/// What ties the app to the system's menu bar. Empty where there is
/// no menu bar (Linux, tests).
#[derive(Default)]
pub(crate) struct MenuBarLink {
    /// Actions picked in the menu bar, waiting to be run. None where
    /// there is no menu bar.
    pub(crate) actions: Option<Receiver<Action>>,
    /// The menu bar itself, kept for as long as it should show.
    #[cfg(target_os = "macos")]
    pub(crate) bar: Option<crate::menu::mac::MenuBar>,
    /// The last action a key ran and the last one the menu bar ran,
    /// and when. A chord that is also a menu item's key must run its
    /// action once, whichever of the two the system delivers — or
    /// both.
    pub(crate) last_key_action: Option<(Action, Instant)>,
    /// See [`Self::last_key_action`].
    pub(crate) last_menu_action: Option<(Action, Instant)>,
}

/// How close together a key and a menu pick of the same action count
/// as one press delivered twice. Far shorter than key repeat.
const SAME_PRESS: std::time::Duration = std::time::Duration::from_millis(30);

/// `last` is `action`, run within [`SAME_PRESS`] before `now`.
fn just_ran(last: Option<(Action, Instant)>, action: Action, now: Instant) -> bool {
    last.is_some_and(|(ran, at)| ran == action && now.saturating_duration_since(at) < SAME_PRESS)
}

impl MenuBarLink {
    /// What was picked in the menu bar since the last look.
    pub(crate) fn picked(&self) -> Vec<Action> {
        match &self.actions {
            Some(actions) => actions.try_iter().collect(),
            None => Vec::new(),
        }
    }

    /// A key's chord asks to run `action` at `now`. False if the menu
    /// bar has just run it for the same press; otherwise the key's
    /// run is noted, and true.
    pub(crate) fn key_may_run(&mut self, action: Action, now: Instant) -> bool {
        if just_ran(self.last_menu_action, action, now) {
            return false;
        }
        self.last_key_action = Some((action, now));
        true
    }

    /// A menu item asks to run `action` at `now`. False if its key
    /// has just run it (the system delivered both); otherwise the
    /// menu's run is noted, and true.
    pub(crate) fn menu_may_run(&mut self, action: Action, now: Instant) -> bool {
        if just_ran(self.last_key_action, action, now) {
            return false;
        }
        self.last_menu_action = Some((action, now));
        true
    }
}
