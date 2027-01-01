use std::fmt::Debug;
use std::mem;
use std::time::Instant;

use flux_input::{Input, Press};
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
// tested with a stand-in that only notes what it was asked. Each of the
// first three is false where nothing will come of it.
pub trait SavedSession: Debug {
    fn save(&self, tabs: Layout) -> bool;

    // No tab is left: there is nothing to come back to.
    fn forget(&self) -> bool;

    // Flux has lived through the tabs it took at its start.
    fn survived(&self) -> bool;

    // True, once, where the last save failed: what was handed over is
    // not on disk.
    fn unsaved(&self) -> bool;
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

    fn unsaved(&self) -> bool {
        Self::unsaved(self)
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
// - A quit saves at once.
// - Tabs taken at the start are on disk as they were taken, and stay so
//   until a person does something and the tabs then change. The shells
//   are new, so until then nothing closes a pane but a shell that could
//   not start or that ended as it started, by a broken file of its
//   settings, say. That is not a tab the person closed: it is not saved
//   over the tabs taken, and a start at which every shell fails removes
//   nothing.
// - Flux survived the tabs it took once a frame of them was shown, once
//   a change to them is saved, or at a quit, whichever is first.
// - A save that failed is handed over again, after the same wait and at
//   a quit, though the tabs are as they were.
#[derive(Debug)]
pub struct KeptTabs {
    // None where this Flux keeps none: another Flux holds the session, its
    // folder cannot be used, or the thread that saves has ended.
    session: Option<Box<dyn SavedSession>>,
    handed: Last,
    due: Option<Instant>,
    // Tabs were taken at the start, and Flux has not yet survived them.
    unproven: bool,
    // False from a start with tabs taken until a person does something:
    // what becomes of the tabs until then is none of their doing.
    theirs: bool,
    // The session stopped taking what it was handed, and nobody has been
    // told.
    gave_up: bool,
}

// What the session was last handed.
#[derive(Debug, PartialEq)]
enum Last {
    Nothing,
    Tabs(Layout),
    // No tab was left.
    Forgotten,
    // Tabs that are not on disk: the save failed.
    Unsaved,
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
            theirs: true,
            gave_up: false,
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
            theirs: !restored,
            gave_up: false,
        }
    }

    // Before the router takes an input. `tabs` as in `look`, and asked
    // only at the first thing a person does to tabs that were taken.
    pub fn before<T>(&mut self, input: &Input, tabs: T)
    where
        T: FnOnce() -> Option<Layout>,
    {
        let a_persons = match input {
            Input::Key(_) | Input::Composed(_) | Input::Dropped(_) | Input::QuitRequested => true,
            Input::Button { press, .. } => *press == Press::Pressed,
            Input::Modifiers(_)
            | Input::Composing(_)
            | Input::PointerMoved(_)
            | Input::PointerLeft
            | Input::Wheel(_)
            | Input::FocusGained
            | Input::FocusLost
            | Input::Shown
            | Input::Hidden
            | Input::Scale(_) => false,
        };
        if a_persons {
            self.before_a_pick(tabs);
        }
    }

    // Before the router takes a pick from the menu bar, which only a
    // person makes. The tabs as they are now are what is on disk as far
    // as a person is concerned: only what differs from here on is saved.
    pub fn before_a_pick<T>(&mut self, tabs: T)
    where
        T: FnOnce() -> Option<Layout>,
    {
        if !self.theirs && self.session.is_some() {
            self.theirs = true;
            self.handed = Last::of(tabs());
        }
    }

    // After anything that may have changed the tabs. `tabs` gives the
    // picture of them as they now are, and is asked only where one is
    // kept.
    pub fn look<T>(&mut self, tabs: T, quitting: bool, now: Instant)
    where
        T: FnOnce() -> Option<Layout>,
    {
        let Some(session) = &self.session else {
            return;
        };
        if session.unsaved() {
            self.handed = Last::Unsaved;
        }
        if quitting {
            self.proven();
        }
        if !self.theirs {
            return;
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

    // A frame was shown: one drawn into nothing is no proof.
    pub fn shown(&mut self) {
        self.proven();
    }

    // True, once, where the session has stopped taking the tabs: a
    // person is to be told that they are not kept.
    pub const fn gave_up(&mut self) -> bool {
        mem::replace(&mut self.gave_up, false)
    }

    fn proven(&mut self) {
        if mem::take(&mut self.unproven)
            && let Some(session) = &self.session
            && !session.survived()
        {
            self.give_up();
        }
    }

    fn hand_over(&mut self, tabs: Last) {
        self.due = None;
        // A change to the tabs that is saved is one Flux lived to save.
        self.proven();
        let Some(session) = &self.session else {
            return;
        };
        let taken = match &tabs {
            Last::Tabs(tabs) => session.save(tabs.clone()),
            Last::Forgotten => session.forget(),
            Last::Nothing | Last::Unsaved => return,
        };
        if taken {
            self.handed = tabs;
        } else {
            self.give_up();
        }
    }

    // Its thread has ended, which its own line in the log says: it is
    // asked no more.
    fn give_up(&mut self) {
        self.session = None;
        self.gave_up = true;
    }
}
