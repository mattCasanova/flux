use std::path::{Path, PathBuf};

use flux_math::{Point, Rect, Size};

use crate::constants::{MAX_PANES_PER_TAB, MAX_TABS};
use crate::divider::{Divider, DividerMove};
use crate::error::{BadLayout, NoSplit, TabsFull};
use crate::layout::{self, Layout};
use crate::pane::{Pane, PaneId};
use crate::tab::{Tab, TabId};
use crate::toward::Toward;
use crate::tree::Axis;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    Previous,
}

// Which of the tabs beside one: all of them, or those before it in the
// list, or those after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Others {
    All,
    Above,
    Below,
}

impl Others {
    const fn holds(self, at: usize, of: usize) -> bool {
        match self {
            Self::All => at != of,
            Self::Above => at < of,
            Self::Below => at > of,
        }
    }
}

// Every tab, in the sidebar's order, and which one is in front. The
// rules are the old Flux's for one flat list. Its groups change all
// three: a new tab goes to the end of the open group, next and
// previous stay inside it, and a closed tab gives way to its own
// group's last. So groups replace these methods; they do not wrap
// them. It starts with one tab and is empty only once the last has
// closed, when Flux quits.
#[derive(Clone, Debug, PartialEq)]
pub struct Mux {
    tabs: Vec<Tab>,
    current: usize,
    next_id: u64,
    next_pane: u64,
}

impl Mux {
    #[must_use]
    pub fn new(folder: Option<PathBuf>) -> Self {
        let mut mux = Self {
            tabs: Vec::new(),
            current: 0,
            next_id: 0,
            next_pane: 0,
        };
        mux.add(folder);
        mux
    }

    // The tabs a picture holds, each pane new: whoever fills panes
    // starts a shell in each, as for any pane it has not met.
    pub fn restored(pictured: &Layout) -> Result<Self, BadLayout> {
        pictured.check()?;
        let mut mux = Self {
            tabs: Vec::new(),
            current: pictured.current,
            next_id: 0,
            next_pane: 0,
        };
        for tab in &pictured.tabs {
            let id = TabId(mux.next_id);
            mux.next_id += 1;
            mux.tabs.push(layout::tab_of(id, tab, &mut mux.next_pane));
        }
        Ok(mux)
    }

    // A picture of the tabs as they stand. None where the last has
    // closed: there is nothing to come back to.
    #[must_use]
    pub fn layout(&self) -> Option<Layout> {
        (!self.tabs.is_empty()).then(|| Layout {
            current: self.current,
            tabs: self.tabs.iter().map(layout::of_tab).collect(),
        })
    }

    #[must_use]
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    // Its place in `tabs`.
    #[must_use]
    pub const fn current(&self) -> usize {
        self.current
    }

    #[must_use]
    pub fn current_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.current)
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    // At the end of the list and in front, starting where the tab in
    // front is, as a new shell opens beside the one in use.
    pub fn new_tab(&mut self) -> Result<TabId, TabsFull> {
        if self.tabs.len() >= MAX_TABS {
            return Err(TabsFull);
        }
        let folder = self.folder_in_focus();
        Ok(self.add(folder))
    }

    // The old Flux's: the pane in focus, of the tab in front, gives
    // half its room to a new one, on its right or below, which starts
    // in its folder and takes the focus. Refused where each half,
    // as the panes lie in `room`, would be under `floor`: a pane too
    // small to use is not made.
    pub fn split(&mut self, axis: Axis, room: Rect, floor: Size) -> Result<PaneId, NoSplit> {
        let folder = self.folder_in_focus();
        let id = PaneId(self.next_pane);
        let Some(tab) = self.tabs.get_mut(self.current) else {
            return Err(NoSplit::NoTab);
        };
        if tab.pane_count() >= MAX_PANES_PER_TAB {
            return Err(NoSplit::TabFull);
        }
        if !tab.has_room_to_split(axis, room, floor) {
            return Err(NoSplit::TooSmall);
        }
        tab.split(axis, Pane::new(id, folder));
        self.next_pane += 1;
        Ok(id)
    }

    // The pane in focus, of the tab in front, goes; a tab's only pane
    // takes its tab with it. True when no tab is left.
    pub fn close_pane(&mut self) -> bool {
        let closed = self
            .tabs
            .get_mut(self.current)
            .is_some_and(Tab::close_focused);
        if closed {
            return false;
        }
        self.close_tab(self.current)
    }

    // A pane of any tab goes, by its id, as the pane in focus does:
    // its room goes to the other side of its split, the focus, if it
    // had it, to the pane after it, else the one before, and a tab's
    // only pane takes its tab with it. An id no tab holds changes
    // nothing. True when no tab is left.
    pub fn close_pane_by_id(&mut self, id: PaneId) -> bool {
        let Some(index) = self.tabs.iter().position(|tab| tab.holds(id)) else {
            return self.is_empty();
        };
        let closed = self.tabs.get_mut(index).is_some_and(|tab| tab.close(id));
        if closed {
            return false;
        }
        self.close_tab(index)
    }

    // In the tab in front: the pane in focus has the whole room and the
    // others are hidden, or they are put back. True when it changed:
    // a tab of one pane has nothing to hide.
    pub fn toggle_zoom(&mut self) -> bool {
        self.tabs
            .get_mut(self.current)
            .is_some_and(Tab::toggle_zoom)
    }

    // Whether one pane is all there is: the only pane of the only
    // tab, whose closing leaves no tab.
    #[must_use]
    pub const fn holds_one_pane(&self) -> bool {
        matches!(self.tabs.as_slice(), [only] if only.pane_count() == 1)
    }

    // The tab in front and the pane in focus are put back as they
    // were: `tab` comes in front, and `pane` is given its focus. A
    // tab that has gone changes nothing, and with the tab there, a
    // pane that is no longer its leaves that tab's focus where it
    // is: what closing a pane or a tab came to stands.
    pub fn put_back(&mut self, tab: TabId, pane: PaneId) {
        let Some(index) = self.tabs.iter().position(|open| open.id() == tab) else {
            return;
        };
        self.current = index;
        if let Some(back_in_front) = self.tabs.get_mut(index) {
            let _moved = back_in_front.focus_on(pane);
        }
    }

    // In the tab in front, whose panes lie in `room`: the focus goes
    // to the nearest pane that way, and a zoom ends. True when either
    // changed.
    pub fn focus_toward(&mut self, toward: Toward, room: Rect) -> bool {
        self.tabs
            .get_mut(self.current)
            .is_some_and(|tab| tab.focus_toward(toward, room))
    }

    // A pane of the tab in front is given the focus. True when it
    // moved.
    pub fn focus_pane(&mut self, id: PaneId) -> bool {
        self.tabs
            .get_mut(self.current)
            .is_some_and(|tab| tab.focus_on(id))
    }

    // A gap of the tab in front, taken hold of with
    // `Tab::divider_at`, goes to `to`, as far as leaves each pane
    // `floor`. `Gone` when that tab no longer has the gap: it closed,
    // another came in front, or a pane beside the gap went.
    pub fn move_divider(
        &mut self,
        held: Divider,
        to: Point,
        room: Rect,
        floor: Size,
    ) -> DividerMove {
        self.tabs
            .get_mut(self.current)
            .map_or(DividerMove::Gone, |tab| {
                tab.move_divider(held, to, room, floor)
            })
    }

    // A pane of any tab is in this folder now: it is called by it, and
    // a pane opened from it starts there. An id no tab holds changes
    // nothing. True when it was in another.
    pub fn pane_is_in(&mut self, id: PaneId, folder: &Path) -> bool {
        self.tabs
            .iter_mut()
            .find_map(|tab| tab.pane_mut(id))
            .is_some_and(|pane| pane.is_in(folder))
    }

    fn folder_in_focus(&self) -> Option<PathBuf> {
        self.current_tab()?.focused()?.folder().map(PathBuf::from)
    }

    // True when another tab came in front.
    pub const fn select_tab(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() || index == self.current {
            return false;
        }
        self.current = index;
        true
    }

    // True when another tab came in front.
    pub const fn select_last_tab(&mut self) -> bool {
        let count = self.tabs.len();
        count > 0 && self.select_tab(count - 1)
    }

    // Round the list and back to its other end. True when another
    // tab came in front.
    pub const fn cycle_tab(&mut self, step: Step) -> bool {
        let count = self.tabs.len();
        if count < 2 {
            return false;
        }
        self.current = match step {
            Step::Next => (self.current + 1) % count,
            Step::Previous => (self.current + count - 1) % count,
        };
        true
    }

    // The tab that takes a closed one's place in the list comes in
    // front, else the new last; closing another leaves the one in
    // front there. True when no tab is left.
    pub fn close_tab(&mut self, index: usize) -> bool {
        if index < self.tabs.len() {
            self.tabs.remove(index);
            if index < self.current {
                self.current -= 1;
            } else {
                self.current = self.current.min(self.tabs.len().saturating_sub(1));
            }
        }
        self.is_empty()
    }

    // A tab goes by its id, as one does by its place. An id no tab holds
    // changes nothing. True when no tab is left.
    pub fn close_tab_by_id(&mut self, id: TabId) -> bool {
        match self.place_of(id) {
            Some(place) => self.close_tab(place),
            None => self.is_empty(),
        }
    }

    // How many tabs there are beside one, said by its id as its place in
    // the list is not its own. None beside a tab that has gone.
    #[must_use]
    pub fn others(&self, of: TabId, which: Others) -> usize {
        let Some(place) = self.place_of(of) else {
            return 0;
        };
        let places = 0..self.tabs.len();
        places.filter(|at| which.holds(*at, place)).count()
    }

    // Those go, and it stays, so a tab is always left. The tab in front
    // stays there where it is kept; else the one they were closed beside
    // comes in front. True when any closed.
    pub fn close_others(&mut self, of: TabId, which: Others) -> bool {
        let Some(place) = self.place_of(of) else {
            return false;
        };
        let in_front = self.current_tab().map(Tab::id);
        let before = self.tabs.len();
        let mut at = 0;
        self.tabs.retain(|_| {
            let goes = which.holds(at, place);
            at += 1;
            !goes
        });
        let kept = in_front.and_then(|id| self.place_of(id));
        self.current = kept.or_else(|| self.place_of(of)).unwrap_or_default();
        self.tabs.len() != before
    }

    fn place_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id() == id)
    }

    fn add(&mut self, folder: Option<PathBuf>) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        let pane = Pane::new(PaneId(self.next_pane), folder);
        self.next_pane += 1;
        self.tabs.push(Tab::new(id, pane));
        self.current = self.tabs.len() - 1;
        id
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use flux_math::{Rect, Size};

    use super::{Mux, Step};
    use crate::error::NoSplit;
    use crate::pane::PaneId;
    use crate::tab::{Tab, TabId};
    use crate::toward::Toward;
    use crate::tree::Axis;

    const HOME: &str = "/Users/someone";

    fn mux() -> Mux {
        Mux::new(Some(PathBuf::from(HOME)))
    }

    fn with_tabs(count: usize) -> Mux {
        let mut mux = mux();
        for _ in 1..count {
            mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
        }
        mux
    }

    fn ids(mux: &Mux) -> Vec<u64> {
        mux.tabs().iter().map(|tab| tab.id().0).collect()
    }

    fn in_front(mux: &Mux) -> Option<u64> {
        mux.current_tab().map(|tab| tab.id().0)
    }

    fn folder(tab: &Tab) -> Option<&Path> {
        tab.focused().and_then(|pane| pane.folder())
    }

    const ROOM: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
    // No floor: a split is held by the count alone.
    const ANY: Size = Size::new(0.0, 0.0);

    // The panes of the tab in front, left to right and top to bottom.
    fn panes(mux: &Mux) -> Vec<u64> {
        mux.current_tab()
            .map_or_default(|tab| tab.places(ROOM).iter().map(|(id, _)| id.0).collect())
    }

    fn focus(mux: &Mux) -> Option<u64> {
        mux.current_tab().map(|tab| tab.focus().0)
    }

    fn split(mux: &mut Mux, times: usize) {
        for _ in 0..times {
            mux.split(Axis::Across, ROOM, ANY)
                .unwrap_or_else(|error| panic!("{error}"));
        }
    }

    #[test]
    fn a_mux_starts_with_one_tab_in_front_in_the_folder_given() {
        let mux = mux();
        assert_eq!(ids(&mux), [0]);
        assert_eq!(mux.current(), 0);
        assert!(!mux.is_empty());
        assert_eq!(mux.current_tab().and_then(folder), Some(Path::new(HOME)));
        assert_eq!((panes(&mux), focus(&mux)), (vec![0], Some(0)));
    }

    #[test]
    fn a_new_tab_goes_to_the_end_and_comes_in_front() {
        let mut mux = with_tabs(3);
        assert!(mux.select_tab(0));
        assert_eq!(mux.new_tab(), Ok(TabId(3)));
        assert_eq!(ids(&mux), [0, 1, 2, 3]);
        assert_eq!(in_front(&mux), Some(3));
    }

    #[test]
    fn a_new_tab_starts_where_the_tab_in_front_is() {
        let mut mux = Mux::new(Some(PathBuf::from("/Users/someone/src/flux")));
        assert_eq!(mux.new_tab(), Ok(TabId(1)));
        let folders: Vec<_> = mux.tabs().iter().map(folder).collect();
        assert_eq!(folders, [Some(Path::new("/Users/someone/src/flux")); 2]);
        let mut nowhere = Mux::new(None);
        assert_eq!(nowhere.new_tab(), Ok(TabId(1)));
        assert_eq!(folder(&nowhere.tabs()[1]), None);
    }

    #[test]
    fn a_split_puts_a_new_pane_beside_the_one_in_focus_and_gives_it_the_focus() {
        let mut mux = mux();
        assert_eq!(mux.split(Axis::Across, ROOM, ANY), Ok(PaneId(1)));
        assert_eq!((panes(&mux), focus(&mux)), (vec![0, 1], Some(1)));
        assert_eq!(mux.split(Axis::Down, ROOM, ANY), Ok(PaneId(2)));
        assert_eq!((panes(&mux), focus(&mux)), (vec![0, 1, 2], Some(2)));
        assert_eq!(ids(&mux), [0], "a split opens no tab");
    }

    #[test]
    fn a_panes_id_is_its_own_across_every_tab_and_never_used_again() {
        let mut mux = with_tabs(2);
        assert_eq!(mux.split(Axis::Across, ROOM, ANY), Ok(PaneId(2)));
        assert!(!mux.close_pane());
        assert_eq!(mux.split(Axis::Across, ROOM, ANY), Ok(PaneId(3)));
        assert_eq!(panes(&mux), [1, 3]);
    }

    #[test]
    fn closing_a_pane_hands_its_room_and_the_focus_to_its_neighbor() {
        let mut mux = mux();
        split(&mut mux, 2);
        assert!(!mux.close_pane());
        assert_eq!((panes(&mux), focus(&mux)), (vec![0, 1], Some(1)));
        assert_eq!(ids(&mux), [0], "the tab stays");
    }

    #[test]
    fn closing_a_tabs_only_pane_closes_the_tab() {
        let mut mux = with_tabs(2);
        assert!(!mux.close_pane());
        assert_eq!(ids(&mux), [0]);
        assert_eq!(in_front(&mux), Some(0));
        assert!(
            mux.close_pane(),
            "the last pane of the last tab: none is left"
        );
        assert!(mux.is_empty());
    }

    #[test]
    fn the_focus_moves_among_the_panes_of_the_tab_in_front_and_no_other() {
        let mut mux = with_tabs(2);
        assert!(mux.select_tab(0));
        split(&mut mux, 1);
        assert!(mux.focus_toward(Toward::Left, ROOM));
        assert_eq!(focus(&mux), Some(0));
        assert!(!mux.focus_toward(Toward::Left, ROOM), "none lies that way");
        assert!(mux.focus_pane(PaneId(2)));
        assert_eq!(focus(&mux), Some(2));
        assert!(!mux.focus_pane(PaneId(1)), "a pane of the other tab");
        assert!(mux.select_tab(1));
        assert!(!mux.focus_toward(Toward::Left, ROOM), "one pane");
        assert!(mux.select_tab(0));
        assert_eq!(focus(&mux), Some(2), "a tab keeps its focus");
    }

    #[test]
    fn the_thirty_third_pane_of_a_tab_is_refused_and_nothing_changes() {
        let mut mux = mux();
        split(&mut mux, 31);
        let before = mux.clone();
        assert_eq!(mux.split(Axis::Down, ROOM, ANY), Err(NoSplit::TabFull));
        assert_eq!(mux, before);
        assert_eq!(mux.new_tab(), Ok(TabId(1)));
        assert_eq!(
            mux.split(Axis::Down, ROOM, ANY),
            Ok(PaneId(33)),
            "another tab has room"
        );
    }

    // ROOM is 1000 wide: halves of 493, then of 239.5.
    #[test]
    fn a_split_that_would_leave_panes_under_the_floor_is_refused_and_nothing_changes() {
        let mut mux = mux();
        let floor = Size::new(240.0, 100.0);
        assert_eq!(mux.split(Axis::Across, ROOM, floor), Ok(PaneId(1)));
        let before = mux.clone();
        assert_eq!(mux.split(Axis::Across, ROOM, floor), Err(NoSplit::TooSmall));
        assert_eq!(mux, before);
        assert_eq!(
            mux.split(Axis::Down, ROOM, floor),
            Ok(PaneId(2)),
            "down, there is room"
        );
        let wider = Rect::new(0.0, 0.0, 1100.0, 600.0);
        assert!(mux.focus_pane(PaneId(0)));
        assert_eq!(
            mux.split(Axis::Across, wider, floor),
            Ok(PaneId(3)),
            "in a wider room the same pane has the room"
        );
    }

    #[test]
    fn selecting_a_tab_brings_it_in_front() {
        let mut mux = with_tabs(3);
        assert!(mux.select_tab(0));
        assert_eq!(in_front(&mux), Some(0));
    }

    #[test]
    fn selecting_the_tab_in_front_or_one_that_is_not_there_changes_nothing() {
        let mut mux = with_tabs(3);
        assert!(!mux.select_tab(2));
        assert!(!mux.select_tab(3));
        assert_eq!(in_front(&mux), Some(2));
    }

    #[test]
    fn next_and_previous_go_round_the_list_and_back_to_its_other_end() {
        let mut mux = with_tabs(3);
        assert!(mux.cycle_tab(Step::Next));
        assert_eq!(in_front(&mux), Some(0), "past the last is the first");
        assert!(mux.cycle_tab(Step::Next));
        assert_eq!(in_front(&mux), Some(1));
        assert!(mux.cycle_tab(Step::Previous));
        assert!(mux.cycle_tab(Step::Previous));
        assert_eq!(in_front(&mux), Some(2), "before the first is the last");
    }

    #[test]
    fn with_one_tab_there_is_no_next_or_previous() {
        let mut mux = mux();
        assert!(!mux.cycle_tab(Step::Next));
        assert!(!mux.cycle_tab(Step::Previous));
        assert_eq!(in_front(&mux), Some(0));
    }

    #[test]
    fn closing_the_tab_in_front_brings_the_one_that_takes_its_place() {
        let mut mux = with_tabs(3);
        assert!(mux.select_tab(1));
        assert!(!mux.close_tab(1));
        assert_eq!(ids(&mux), [0, 2]);
        assert_eq!(in_front(&mux), Some(2));
    }

    #[test]
    fn closing_the_last_tab_in_the_list_brings_the_new_last() {
        let mut mux = with_tabs(3);
        assert!(!mux.close_tab(2));
        assert_eq!(in_front(&mux), Some(1));
    }

    #[test]
    fn closing_another_tab_leaves_the_one_in_front_there() {
        let mut before = with_tabs(3);
        assert!(!before.close_tab(0));
        assert_eq!(in_front(&before), Some(2), "one before it closed");
        let mut after = with_tabs(3);
        assert!(after.select_tab(0));
        assert!(!after.close_tab(2));
        assert_eq!(in_front(&after), Some(0), "one after it closed");
    }

    #[test]
    fn an_id_is_never_used_again() {
        let mut mux = with_tabs(2);
        assert!(!mux.close_tab(1));
        assert_eq!(mux.new_tab(), Ok(TabId(2)));
        assert_eq!(ids(&mux), [0, 2]);
    }

    #[test]
    fn a_new_tab_after_the_last_closed_is_alone_and_in_front() {
        let mut mux = mux();
        assert!(mux.close_tab(0));
        assert_eq!(mux.new_tab(), Ok(TabId(1)));
        assert_eq!(in_front(&mux), Some(1));
    }
}
