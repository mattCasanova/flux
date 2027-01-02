use std::path::Path;

use flux_math::{Point, Rect, Size};

use crate::constants::{EVEN, NO_FOLDER_TITLE, ZOOMED_MARK};
use crate::divider::{Divider, DividerMove, Pull, divider_at, pull_in};
use crate::pane::{Pane, PaneId};
use crate::toward::{Toward, nearest};
use crate::tree::{Axis, Gap, Node, halves, neighbor};

// A tab's own, kept while others open, close and move: its place in
// the list is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabId(pub(crate) u64);

// Its panes, how its room is shared among them, and which has the
// focus. It starts with one pane and always has one: its last pane
// closing closes the tab, which is the mux's to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    id: TabId,
    // In the order they were opened. `tree` says where each is.
    panes: Vec<Pane>,
    tree: Node,
    focus: PaneId,
    // The pane that has the tab's whole room, the others hidden behind
    // it. Read through `zoomed`, which checks it against the tree.
    zoomed: Option<PaneId>,
}

impl Tab {
    pub(crate) fn new(id: TabId, pane: Pane) -> Self {
        let focus = pane.id();
        Self {
            id,
            panes: vec![pane],
            tree: Node::Pane(focus),
            focus,
            zoomed: None,
        }
    }

    // A tab as a picture had it: the picture's own checks have held.
    pub(crate) const fn from_parts(id: TabId, panes: Vec<Pane>, tree: Node, focus: PaneId) -> Self {
        Self {
            id,
            panes,
            tree,
            focus,
            zoomed: None,
        }
    }

    pub(crate) const fn tree(&self) -> &Node {
        &self.tree
    }

    #[must_use]
    pub const fn id(&self) -> TabId {
        self.id
    }

    #[must_use]
    pub const fn pane_count(&self) -> usize {
        self.panes.len()
    }

    #[must_use]
    pub fn pane(&self, id: PaneId) -> Option<&Pane> {
        self.panes.iter().find(|pane| pane.id() == id)
    }

    pub(crate) fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.panes.iter_mut().find(|pane| pane.id() == id)
    }

    // The pane the keys go to.
    #[must_use]
    pub fn focus(&self) -> PaneId {
        if self.tree.holds(self.focus) {
            return self.focus;
        }
        let first = self.tree.first_pane();
        log::error!(
            "tab {:?} focuses {:?}, which is none of its panes: {first:?} is taken as the focus",
            self.id,
            self.focus
        );
        first
    }

    #[must_use]
    pub fn focused(&self) -> Option<&Pane> {
        let focus = self.focus();
        let pane = self.pane(focus);
        if pane.is_none() {
            log::error!(
                "tab {:?} has {focus:?} in its room and knows nothing of it",
                self.id
            );
        }
        pane
    }

    // Until a person can name a tab, it is called by the pane that
    // has its focus. A zoomed tab says so, as the old Flux's did: its
    // other panes are nowhere else to be seen.
    #[must_use]
    pub fn title(&self, home: Option<&Path>) -> String {
        let name = self
            .focused()
            .map_or_else(|| NO_FOLDER_TITLE.to_owned(), |pane| pane.title(home));
        if self.is_zoomed() {
            format!("{name}{ZOOMED_MARK}")
        } else {
            name
        }
    }

    #[must_use]
    pub fn is_zoomed(&self) -> bool {
        self.zoomed().is_some()
    }

    // Whether a pane of the tab's has a place in its room: all do, but
    // those a zoomed pane hides.
    #[must_use]
    pub fn shows(&self, pane: PaneId) -> bool {
        self.zoomed().is_none_or(|alone| alone == pane)
    }

    fn zoomed(&self) -> Option<PaneId> {
        let id = self.zoomed?;
        if self.tree.holds(id) {
            return Some(id);
        }
        log::error!(
            "tab {:?} is zoomed on {id:?}, which is none of its panes: it is taken as not zoomed",
            self.id
        );
        None
    }

    // The old Flux's: the pane in focus has the tab's whole room, and
    // the same again puts the others back. False in a tab of one pane,
    // which has nothing to hide.
    pub(crate) fn toggle_zoom(&mut self) -> bool {
        if self.zoomed.take().is_some() {
            return true;
        }
        if self.panes.len() < 2 {
            return false;
        }
        self.zoomed = Some(self.focus());
        true
    }

    // Its panes, left to right and top to bottom, for whoever keeps
    // something by a pane's id and needs no room to lay them out in.
    #[must_use]
    pub fn pane_ids(&self) -> Vec<PaneId> {
        self.tree.ids()
    }

    // Where each pane that is shown is in `room`, left to right and top
    // to bottom: a zoomed pane alone, with all of it. A hidden pane has
    // no place, so its shell is told no new size for a room nobody sees.
    #[must_use]
    pub fn places(&self, room: Rect) -> Vec<(PaneId, Rect)> {
        match self.zoomed() {
            Some(alone) => vec![(alone, room)],
            None => self.tree.places(room),
        }
    }

    #[must_use]
    pub fn gaps(&self, room: Rect) -> Vec<Gap> {
        if self.is_zoomed() {
            return Vec::new();
        }
        self.tree.gaps(room)
    }

    // The gap at `at`, for a press there to take hold of.
    #[must_use]
    pub fn divider_at(&self, at: Point, room: Rect) -> Option<Divider> {
        if self.is_zoomed() {
            return None;
        }
        divider_at(&self.tree, room, at)
    }

    // The gap held goes to `to`, as far as leaves each pane `floor`.
    pub(crate) fn move_divider(
        &mut self,
        held: Divider,
        to: Point,
        room: Rect,
        floor: Size,
    ) -> DividerMove {
        if self.is_zoomed() {
            return DividerMove::Gone;
        }
        pull_in(&mut self.tree, room, &Pull { held, to, floor })
    }

    // Where the pane in focus is in `room`, as it is shown.
    #[must_use]
    pub fn focus_place(&self, room: Rect) -> Option<Rect> {
        place_of(self.focus(), self.places(room))
    }

    // Whether the pane in focus, cut in half along `axis`, leaves
    // each half `floor` along it. Across it a split changes nothing.
    // Asked of the room the pane has among the others, zoomed or not:
    // a split ends a zoom.
    pub(crate) fn has_room_to_split(&self, axis: Axis, room: Rect, floor: Size) -> bool {
        place_of(self.focus(), self.tree.places(room)).is_some_and(|place| {
            let (first, second) = halves(place, axis, EVEN);
            let least = axis.extent(floor);
            axis.extent(first.size) >= least && axis.extent(second.size) >= least
        })
    }

    // The old Flux's: the pane in focus gives half its room to the
    // new one, which takes the focus. A zoom ends: what is new must
    // be seen.
    pub(crate) fn split(&mut self, axis: Axis, new: Pane) {
        self.zoomed = None;
        let target = self.focus();
        self.tree.split(target, axis, new.id());
        self.focus = new.id();
        self.panes.push(new);
    }

    // The focus goes to the nearest pane that way, as the panes lie
    // in `room`. The old Flux's: a zoom ends first, so the others come
    // back and the focus moves among them, and it ends toward an edge
    // too. False when nothing changed.
    pub(crate) fn focus_toward(&mut self, toward: Toward, room: Rect) -> bool {
        let was_zoomed = self.zoomed.take().is_some();
        let Some(next) = nearest(&self.tree.places(room), self.focus(), toward) else {
            return was_zoomed;
        };
        self.focus = next;
        true
    }

    // False when the pane has the focus already, or is not this
    // tab's. A zoom on another pane ends: the focus is never on a pane
    // that is hidden.
    pub(crate) fn focus_on(&mut self, id: PaneId) -> bool {
        if id == self.focus || !self.tree.holds(id) {
            return false;
        }
        self.focus = id;
        self.zoomed = None;
        true
    }

    pub(crate) fn holds(&self, id: PaneId) -> bool {
        self.tree.holds(id)
    }

    // The pane in focus goes, and the focus with it to the pane after
    // it, else the one before. False when it is the tab's only pane,
    // which stays: the tab closes then.
    pub(crate) fn close_focused(&mut self) -> bool {
        self.close(self.focus())
    }

    // The same of any pane of the tab's. The focus moves only when
    // it was that pane's. False for a pane that is not the tab's.
    pub(crate) fn close(&mut self, leaving: PaneId) -> bool {
        let Some(heir) = neighbor(&self.tree.ids(), leaving) else {
            return false;
        };
        let had_the_focus = self.focus() == leaving;
        self.tree.remove(leaving);
        self.panes.retain(|pane| pane.id() != leaving);
        if had_the_focus {
            self.focus = heir;
        }
        // A hidden pane going leaves a zoom as it is, but for the last
        // of them, which leaves nothing to zoom over.
        if self.zoomed == Some(leaving) || self.panes.len() < 2 {
            self.zoomed = None;
        }
        true
    }
}

fn place_of(pane: PaneId, places: Vec<(PaneId, Rect)>) -> Option<Rect> {
    places
        .into_iter()
        .find(|(id, _)| *id == pane)
        .map(|(_, place)| place)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use flux_math::{Rect, Size};
    use flux_testlog::{at, logged};
    use log::Level;

    use super::{Tab, TabId};
    use crate::pane::{Pane, PaneId};
    use crate::toward::Toward;
    use crate::tree::{Axis, Node};

    const ROOM: Rect = Rect::new(0.0, 0.0, 1014.0, 614.0);
    const HOME: &str = "/Users/someone";

    fn pane(id: u64, folder: &str) -> Pane {
        Pane::new(PaneId(id), Some(PathBuf::from(folder)))
    }

    fn tab() -> Tab {
        Tab::new(TabId(0), pane(1, "/Users/someone/flux"))
    }

    fn ids(tab: &Tab) -> Vec<u64> {
        tab.places(ROOM).iter().map(|(id, _)| id.0).collect()
    }

    #[test]
    fn a_new_tab_has_one_pane_with_the_focus_and_the_whole_room() {
        let tab = tab();
        assert_eq!(tab.pane_count(), 1);
        assert_eq!(tab.focus(), PaneId(1));
        assert_eq!(tab.places(ROOM), [(PaneId(1), ROOM)]);
        assert_eq!(tab.gaps(ROOM), []);
        assert_eq!(tab.title(Some(Path::new(HOME))), "flux");
    }

    #[test]
    fn a_split_gives_the_new_pane_half_the_room_and_the_focus() {
        let mut tab = tab();
        tab.split(Axis::Across, pane(2, "/tmp"));
        assert_eq!(tab.pane_count(), 2);
        assert_eq!(tab.focus(), PaneId(2));
        assert_eq!(
            tab.places(ROOM),
            [
                (PaneId(1), Rect::new(0.0, 0.0, 500.0, 614.0)),
                (PaneId(2), Rect::new(514.0, 0.0, 500.0, 614.0)),
            ]
        );
        assert_eq!(tab.gaps(ROOM).len(), 1);
    }

    #[test]
    fn it_is_the_pane_in_focus_that_a_split_cuts() {
        let mut tab = tab();
        tab.split(Axis::Across, pane(2, "/tmp"));
        tab.split(Axis::Down, pane(3, "/tmp"));
        assert_eq!(
            tab.places(ROOM),
            [
                (PaneId(1), Rect::new(0.0, 0.0, 500.0, 614.0)),
                (PaneId(2), Rect::new(514.0, 0.0, 500.0, 300.0)),
                (PaneId(3), Rect::new(514.0, 314.0, 500.0, 300.0)),
            ]
        );
    }

    #[test]
    fn a_tab_is_called_by_the_pane_that_has_its_focus() {
        let mut tab = tab();
        tab.split(Axis::Across, pane(2, "/tmp"));
        assert_eq!(tab.title(Some(Path::new(HOME))), "tmp");
        assert!(tab.close_focused());
        assert_eq!(tab.title(Some(Path::new(HOME))), "flux");
    }

    #[test]
    fn closing_the_pane_in_focus_hands_the_focus_to_the_one_after_or_else_before() {
        let mut tab = tab();
        tab.split(Axis::Across, pane(2, "/tmp"));
        tab.split(Axis::Down, pane(3, "/tmp"));
        assert!(tab.close_focused(), "3, the last: the one before takes it");
        assert_eq!((tab.focus(), ids(&tab)), (PaneId(2), vec![1, 2]));
        tab.split(Axis::Down, pane(4, "/tmp"));
        tab.focus = PaneId(1);
        assert!(tab.close_focused(), "1, the first: the one after takes it");
        assert_eq!((tab.focus(), ids(&tab)), (PaneId(2), vec![2, 4]));
        assert_eq!(tab.pane_count(), 2);
        assert!(
            tab.pane(PaneId(1)).is_none(),
            "nothing is kept of a closed pane"
        );
    }

    // 1 on the left; on the right, 2 over 3, and 3 has the focus.
    fn three() -> Tab {
        let mut tab = tab();
        tab.split(Axis::Across, pane(2, "/tmp"));
        tab.split(Axis::Down, pane(3, "/tmp"));
        tab
    }

    #[test]
    fn the_focus_moves_to_the_pane_that_lies_the_way_asked() {
        let mut tab = three();
        assert!(tab.focus_toward(Toward::Up, ROOM));
        assert_eq!(tab.focus(), PaneId(2));
        assert!(tab.focus_toward(Toward::Left, ROOM));
        assert_eq!(tab.focus(), PaneId(1));
        assert!(tab.focus_toward(Toward::Right, ROOM));
        assert_eq!(tab.focus(), PaneId(2), "of two as near, the first");
        assert!(tab.focus_toward(Toward::Down, ROOM));
        assert_eq!(tab.focus(), PaneId(3));
    }

    #[test]
    fn with_no_pane_that_way_the_focus_stays() {
        let mut tab = three();
        assert!(!tab.focus_toward(Toward::Right, ROOM));
        assert!(!tab.focus_toward(Toward::Down, ROOM));
        assert_eq!(tab.focus(), PaneId(3));
        let mut alone = self::tab();
        assert!(!alone.focus_toward(Toward::Left, ROOM));
    }

    #[test]
    fn a_pane_is_given_the_focus_by_its_id() {
        let mut tab = three();
        assert!(tab.focus_on(PaneId(1)));
        assert_eq!(tab.focus(), PaneId(1));
        assert!(!tab.focus_on(PaneId(1)), "it has the focus already");
        assert!(!tab.focus_on(PaneId(9)), "not this tab's");
        assert_eq!(tab.focus(), PaneId(1));
    }

    #[test]
    fn a_split_cuts_the_pane_the_focus_was_moved_to() {
        let mut tab = three();
        assert!(tab.focus_on(PaneId(1)));
        tab.split(Axis::Down, pane(4, "/tmp"));
        assert_eq!(ids(&tab), [1, 4, 2, 3]);
        assert_eq!(tab.focus(), PaneId(4));
    }

    // ROOM is 1014 by 614: halves of 500 and 300, then 243 and 143.
    #[test]
    fn a_pane_has_room_to_split_while_each_half_is_the_floor_along_the_split() {
        let tab = tab();
        let fits =
            |axis, width, height| tab.has_room_to_split(axis, ROOM, Size::new(width, height));
        assert!(fits(Axis::Across, 500.0, 0.0), "just the floor");
        assert!(!fits(Axis::Across, 500.5, 0.0));
        assert!(fits(Axis::Down, 0.0, 300.0));
        assert!(!fits(Axis::Down, 0.0, 300.5));
        assert!(
            fits(Axis::Across, 500.0, 9_000.0),
            "a split across makes no pane shorter"
        );
        assert!(fits(Axis::Down, 9_000.0, 300.0));
    }

    #[test]
    fn it_is_the_pane_in_focus_that_must_have_the_room() {
        let mut tab = tab();
        tab.split(Axis::Across, pane(2, "/tmp"));
        let floor = Size::new(250.0, 0.0);
        assert!(
            !tab.has_room_to_split(Axis::Across, ROOM, floor),
            "243 each"
        );
        assert!(
            tab.has_room_to_split(Axis::Down, ROOM, floor),
            "still 500 wide"
        );
        tab.split(Axis::Down, pane(3, "/tmp"));
        assert!(!tab.has_room_to_split(Axis::Down, ROOM, Size::new(0.0, 150.0)));
        assert!(tab.focus_on(PaneId(1)));
        assert!(tab.has_room_to_split(Axis::Down, ROOM, Size::new(0.0, 150.0)));
    }

    #[test]
    fn a_closed_pane_gives_its_room_back() {
        let mut tab = tab();
        tab.split(Axis::Across, pane(2, "/tmp"));
        assert!(tab.close_focused());
        assert_eq!(tab.places(ROOM), [(PaneId(1), ROOM)]);
        assert_eq!(tab.gaps(ROOM), []);
    }

    #[test]
    fn a_tabs_only_pane_is_not_closed_here() {
        let mut tab = tab();
        assert!(!tab.close_focused(), "the tab closes, which is the mux's");
        assert_eq!(tab, self::tab());
    }

    // Should not happen: the focus is only ever set to a pane just
    // put in the tree, or to a closed pane's neighbor.
    #[test]
    fn a_focus_on_a_pane_the_tab_does_not_hold_is_logged_and_the_first_pane_stands_in() {
        let mut tab = tab();
        tab.split(Axis::Across, pane(2, "/tmp"));
        tab.focus = PaneId(9);
        let (focus, said) = logged(|| tab.focus());
        assert_eq!(focus, PaneId(1));
        assert_eq!(
            at(&said, Level::Error),
            [
                "tab TabId(0) focuses PaneId(9), which is none of its panes: PaneId(1) is taken as the focus"
            ]
        );
    }

    // Should not happen: a pane goes into the tree and the list
    // together, and leaves both together.
    #[test]
    fn a_pane_in_the_room_that_the_tab_knows_nothing_of_is_logged_and_the_tab_has_no_folders_name()
    {
        let tab = Tab {
            id: TabId(0),
            panes: Vec::new(),
            tree: Node::Pane(PaneId(1)),
            focus: PaneId(1),
            zoomed: None,
        };
        let (title, said) = logged(|| tab.title(None));
        assert_eq!(title, "shell");
        assert_eq!(
            at(&said, Level::Error),
            ["tab TabId(0) has PaneId(1) in its room and knows nothing of it"]
        );
    }

    // Should not happen: the pane zoomed on closing ends the zoom.
    #[test]
    fn a_zoom_on_a_pane_that_is_not_the_tabs_is_logged_and_all_its_panes_are_shown() {
        let mut tab = tab();
        tab.split(Axis::Across, pane(2, "/tmp"));
        tab.zoomed = Some(PaneId(9));
        let (shown, said) = logged(|| tab.places(ROOM).len());
        assert_eq!(shown, 2);
        assert_eq!(
            at(&said, Level::Error),
            [
                "tab TabId(0) is zoomed on PaneId(9), which is none of its panes: it is taken as not zoomed"
            ]
        );
    }
}
