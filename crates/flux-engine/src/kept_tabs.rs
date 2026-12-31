use std::fmt::Debug;
use std::mem;
use std::time::Instant;

use flux_mux::Layout;
use flux_session::Saver;

use crate::constants::{
    TABS_HELD_BY_ANOTHER, TABS_NO_FOLDER, TABS_NOT_RESTORED, TABS_NOT_SAVED, TABS_SAVE_DELAY,
};

// What a person is told of the tabs kept for the next start. Whoever
// met it said why in the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabsNews {
    // No fault: a second Flux was started beside the first.
    HeldByAnother,
    NoFolder,
    NotRestored,
    NotSaved,
}

impl TabsNews {
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::HeldByAnother => TABS_HELD_BY_ANOTHER,
            Self::NoFolder => TABS_NO_FOLDER,
            Self::NotRestored => TABS_NOT_RESTORED,
            Self::NotSaved => TABS_NOT_SAVED,
        }
    }

    #[must_use]
    pub const fn is_a_fault(self) -> bool {
        !matches!(self, Self::HeldByAnother)
    }
}

// What `KeptTabs` asks of the saved session: a trait, so its rules are
// tested with a stand-in that only notes what it was asked. Each is
// false where nothing will come of it.
pub trait SavedSession: Debug {
    fn save(&self, tabs: Layout) -> bool;

    // No tab is left: there is nothing to come back to.
    fn forget(&self) -> bool;

    // Flux has lived through the tabs it took at its start.
    fn survived(&self) -> bool;
}

impl SavedSession for Saver {
    fn save(&self, tabs: Layout) -> bool {
        Self::save(self, tabs)
    }

    fn forget(&self) -> bool {
        Self::forget(self)
    }

    fn survived(&self) -> bool {
        Self::survived(self)
    }
}

// The tabs as Flux is to open with them next, ported from the old
// Flux. Its rules:
//
// - Saved as they change, and not only at a quit, so a crash or a kill
//   costs a second at most. What changed them need not say so: the
//   picture of them is looked at after every change, and saved where it
//   differs from the last one handed over.
// - A change waits `TABS_SAVE_DELAY`, and those that come while it waits
//   are saved with it: the edge of a split dragged across is one save.
// - The first is not put off. Tabs taken at the start were moved aside
//   to be loaded, and must be back under their name at once.
// - A quit saves at once. Flux that got as far as a quit survived the
//   tabs it took, whether or not it drew a frame.
#[derive(Debug)]
pub struct KeptTabs {
    // None where this Flux keeps none: another Flux holds the session, its
    // folder cannot be used, or the thread that saves has ended.
    session: Option<Box<dyn SavedSession>>,
    handed: Last,
    due: Option<Instant>,
    // Tabs were taken at the start, and no frame has been drawn of them.
    unproven: bool,
}

// What the session was last handed.
#[derive(Debug, PartialEq)]
enum Last {
    Nothing,
    Tabs(Layout),
    // No tab was left.
    Forgotten,
}

impl Last {
    fn of(tabs: Option<Layout>) -> Self {
        tabs.map_or(Self::Forgotten, Self::Tabs)
    }
}

impl KeptTabs {
    #[must_use]
    pub const fn none() -> Self {
        Self {
            session: None,
            handed: Last::Nothing,
            due: None,
            unproven: false,
        }
    }

    // `restored`: the window opens with tabs the session held.
    #[must_use]
    pub fn new(session: Box<dyn SavedSession>, restored: bool) -> Self {
        Self {
            session: Some(session),
            handed: Last::Nothing,
            due: None,
            unproven: restored,
        }
    }

    // After anything that may have changed the tabs. `tabs` gives the
    // picture of them as they now are, and is asked only where one is
    // kept.
    pub fn look<T>(&mut self, tabs: T, quitting: bool, now: Instant)
    where
        T: FnOnce() -> Option<Layout>,
    {
        if self.session.is_none() {
            return;
        }
        if quitting {
            self.proven();
        }
        let tabs = Last::of(tabs());
        if tabs == self.handed {
            return;
        }
        if quitting || self.handed == Last::Nothing {
            self.hand_over(tabs);
            return;
        }
        if self.due.is_none() {
            self.due = Some(now + TABS_SAVE_DELAY);
        }
    }

    // What the clock has made due. Tabs changed and put back as they
    // were in the wait are not saved again.
    pub fn tick<T>(&mut self, tabs: T, now: Instant)
    where
        T: FnOnce() -> Option<Layout>,
    {
        if self.due.is_none_or(|due| due > now) {
            return;
        }
        self.due = None;
        let tabs = Last::of(tabs());
        if tabs != self.handed {
            self.hand_over(tabs);
        }
    }

    #[must_use]
    pub const fn next_wake(&self) -> Option<Instant> {
        self.due
    }

    // A frame was drawn.
    pub fn drawn(&mut self) {
        self.proven();
    }

    fn proven(&mut self) {
        if mem::take(&mut self.unproven)
            && let Some(session) = &self.session
            && !session.survived()
        {
            self.session = None;
        }
    }

    fn hand_over(&mut self, tabs: Last) {
        self.due = None;
        let Some(session) = &self.session else {
            return;
        };
        let taken = match &tabs {
            Last::Tabs(tabs) => session.save(tabs.clone()),
            Last::Forgotten => session.forget(),
            Last::Nothing => return,
        };
        if taken {
            self.handed = tabs;
        } else {
            // Its thread has ended, which its own line in the log says:
            // it is asked no more.
            self.session = None;
        }
    }
}
