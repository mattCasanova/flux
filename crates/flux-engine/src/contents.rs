use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use flux_font::{CellPixels, CellSize, Font, Measure};
use flux_math::{PixelSize, Rect, TerminalSize};
use flux_mux::{Mux, PaneId, Tab, TabId};
use flux_paneframe::PaneFrame;
use flux_views::{Frames, MainArea};

use crate::pane_content::{PaneContent, Telling};
use crate::shell::{MakeShell, NoShell, ShellStart};
use crate::typing::Typing;

// What fills each pane, kept by the pane's id, outside the mux. The
// font the terminal's text is drawn in is here too, as a shell's size
// comes from that font's cell: its cells from the cell in points,
// by the layout, and with them the cell in pixels, for its PTY.
//
// Panes come and go in many places (the start, a new tab, a split, a
// closed tab, a closed pane), and none of them makes or drops a
// shell: `keep` does both, from what the mux then holds.
#[derive(Debug)]
pub(crate) struct Contents {
    font: Font,
    maker: Box<dyn MakeShell>,
    panes: HashMap<PaneId, PaneContent>,
    // The panes a frame was asked for and there was none, so that
    // each is said once and not at every draw. Asking only reads, so
    // this alone is changed behind a `&self`.
    missed: RefCell<HashSet<PaneId>>,
    was: Option<(TabId, PaneId)>,
}

// What one `keep` came to. A pane it could not fill is handed back
// with why: the mux is not `keep`'s to change, so whoever called
// closes the pane, or has the reason said in it, and keeps again.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    // Whether what a pane on screen shows changed.
    pub(crate) changed: bool,
    pub(crate) unfilled: Vec<Unfilled>,
}

#[derive(Debug)]
pub(crate) struct Unfilled {
    pub(crate) pane: PaneId,
    pub(crate) size: TerminalSize,
    pub(crate) why: NoShell,
}

// The terminal's cell on the screen of the moment, both ways, each
// field named for its unit: in points, which the layout counts a
// pane's cells by, and in the pixels it is drawn with, which a
// shell is told with those cells. Both are asked once a keep, of
// the one font size, and the pixels are handed on as they came:
// nothing here works one out from the other.
#[derive(Clone, Copy, Debug)]
struct ScreenCell {
    points: CellSize,
    pixels: PixelSize,
}

impl ScreenCell {
    // What each pane of a tab holds in a room, as its shell is told
    // it: the layout's cells, with the cell's pixels joined on.
    fn sizes(self, tab: &Tab, room: Rect) -> impl Iterator<Item = (PaneId, TerminalSize)> {
        MainArea::grid_sizes(tab, room, self.points)
            .into_iter()
            .map(move |(pane, grid)| {
                let size = TerminalSize {
                    grid,
                    cell_pixels: self.pixels,
                };
                (pane, size)
            })
    }
}

impl Contents {
    pub(crate) fn new(font: Font, maker: Box<dyn MakeShell>) -> Self {
        Self {
            font,
            maker,
            panes: HashMap::new(),
            missed: RefCell::new(HashSet::new()),
            was: None,
        }
    }

    pub(crate) const fn font(&self) -> Font {
        self.font
    }

    pub(crate) fn cell(&self, text: &dyn Measure) -> CellSize {
        text.cell(self.font.size)
    }

    // Brought back in step with the mux and with the layout, the
    // panes lying in `room`. First a pane with nothing yet is given
    // its content, and that of a pane that is gone is dropped. Then,
    // if every pane has something, each is told whether it is on
    // screen (its tab is in front) where that has changed, and each
    // pane of the tab in front whose place holds another number of
    // cells than its shell was last told, or whose cells are another
    // number of pixels (a screen of another scale), is told the new
    // size, both in one telling. A pane that is not on screen is
    // told its size when its tab next comes in front.
    //
    // Where a pane could not be filled, no shell is told anything:
    // the pane is about to be closed, and a shell beside it would be
    // told a size, or one behind it that it is hidden, for a layout
    // that never comes to be. The keep after it is closed tells them.
    pub(crate) fn keep(
        &mut self,
        tabs: &Mux,
        room: Rect,
        text: &dyn Measure,
        pixels: &dyn CellPixels,
    ) -> Kept {
        let cell = ScreenCell {
            points: self.cell(text),
            pixels: pixels.cell_pixels(self.font.size),
        };
        let mut kept = Kept::default();
        let mut open = HashSet::new();
        for (index, tab) in tabs.tabs().iter().enumerate() {
            let panes = tab.pane_ids();
            // Only a tab with a pane that has nothing yet is laid
            // out here. A tab behind is too: its pane's shell starts
            // at what the pane would hold in front.
            if panes.iter().any(|pane| !self.panes.contains_key(pane)) {
                let on_screen = index == tabs.current();
                for sized in cell.sizes(tab, room) {
                    self.fill(tab, sized, on_screen, &mut kept);
                }
            }
            open.extend(panes);
        }
        self.panes.retain(|pane, _| {
            let stays = open.contains(pane);
            if !stays {
                log::debug!("{pane:?} is gone: what filled it is dropped");
            }
            stays
        });
        self.missed.get_mut().retain(|pane| open.contains(pane));
        if kept.unfilled.is_empty() {
            kept.changed |= self.tell(tabs, room, cell);
            self.was = tabs.current_tab().map(|tab| (tab.id(), tab.focus()));
        }
        kept
    }

    // The tab that was in front and the pane that had the focus
    // when every pane was last filled: where the person was before
    // whatever opened a pane that could not be. It is here, and not
    // the state's, as only this knows when every pane was filled.
    pub(crate) const fn was(&self) -> Option<(TabId, PaneId)> {
        self.was
    }

    // Each pane is told whether it is on screen, and each on screen
    // its size. True when what a pane on screen shows changed: a
    // pane told the cells it had, of other pixels, shows what it
    // did.
    fn tell(&mut self, tabs: &Mux, room: Rect, cell: ScreenCell) -> bool {
        let mut changed = false;
        for (index, tab) in tabs.tabs().iter().enumerate() {
            let on_screen = index == tabs.current();
            for pane in tab.pane_ids() {
                if let Some(content) = self.panes.get_mut(&pane) {
                    changed |= content.show(on_screen);
                }
            }
            if !on_screen {
                continue;
            }
            for (pane, size) in cell.sizes(tab, room) {
                let Some(content) = self.panes.get_mut(&pane) else {
                    continue;
                };
                match content.tell(size) {
                    Telling::Same => {}
                    Telling::Told { new_frame } => {
                        log::debug!("{pane:?} is now {size:?}");
                        changed |= new_frame;
                    }
                }
            }
        }
        changed
    }

    fn fill(
        &mut self,
        tab: &Tab,
        (pane, size): (PaneId, TerminalSize),
        on_screen: bool,
        kept: &mut Kept,
    ) {
        let Entry::Vacant(empty) = self.panes.entry(pane) else {
            return;
        };
        log::debug!("a shell for {pane:?}, of {size:?}");
        let start = ShellStart {
            pane,
            folder: folder_of(tab, pane),
            size,
        };
        match PaneContent::start(self.maker.as_mut(), start, on_screen) {
            Ok(content) => {
                empty.insert(content);
                kept.changed |= on_screen;
            }
            Err(why) => kept.unfilled.push(Unfilled { pane, size, why }),
        }
    }

    // A pane no shell could be started for is filled with the
    // reason, in the shell's place.
    pub(crate) fn say_in(&mut self, unfilled: &Unfilled) {
        let Unfilled { pane, size, why } = unfilled;
        self.panes.insert(*pane, PaneContent::saying(*size, why));
    }

    // The answer to a pane's wake: what its shell has that is new is
    // taken, and the frame kept, whether or not the pane is on
    // screen. True when what is drawn changed. A pane that closed
    // while its wake was on its way has nothing to take.
    pub(crate) fn take(&mut self, pane: PaneId) -> bool {
        let Some(content) = self.panes.get_mut(&pane) else {
            log::debug!("{pane:?} is gone: nothing of it is taken");
            return false;
        };
        content.take() && content.shown()
    }

    // True when what is drawn changed, which is what fills the
    // pane's to say. `keep` gives every open pane its content before
    // anything can be typed, so a pane typed to with none is a way
    // of changing the tabs that did not end in `keep`. It is said
    // once a pane, here or where its frame is asked for, and never
    // with what was typed.
    pub(crate) fn type_in(&mut self, pane: PaneId, typing: Typing<'_>) -> bool {
        let Some(content) = self.panes.get_mut(&pane) else {
            if self.missed.get_mut().insert(pane) {
                log::error!(
                    "{pane:?} is typed to and nothing fills it: what is typed goes nowhere, and this is said once"
                );
            }
            return false;
        };
        content.type_in(typing)
    }
}

// `keep` gives every open pane its content before anything is drawn,
// so a pane asked for with none is a way of changing the tabs that
// did not end in `keep`.
impl Frames for Contents {
    fn frame(&self, pane: PaneId) -> Option<&PaneFrame> {
        let content = self.panes.get(&pane);
        if content.is_none() && self.missed.borrow_mut().insert(pane) {
            log::error!(
                "{pane:?} is drawn and nothing fills it: it is drawn empty, and this is said once"
            );
        }
        content.map(PaneContent::frame)
    }
}

fn folder_of(tab: &Tab, pane: PaneId) -> Option<&Path> {
    let Some(known) = tab.pane(pane) else {
        log::error!(
            "tab {:?} has {pane:?} in its room and knows nothing of it: its shell starts with no folder",
            tab.id()
        );
        return None;
    };
    known.folder()
}

#[cfg(test)]
mod tests {
    use flux_input::{Composed, Modifiers};
    use flux_math::{GridSize, Rect, Size};
    use flux_mux::{Axis, Mux, PaneId, Tab, TabId};
    use flux_paneframe::PaneFrame;
    use flux_testlog::logged;
    use flux_testscene::{HalfItsSize, KEYBOARD, TERMINAL_FONT, typed};
    use flux_views::Frames as _;
    use log::Level;

    use super::{Contents, Kept};
    use crate::shell::{EngineShell, MakeShell, NoShell, ShellStart};
    use crate::test_card::TestCards;
    use crate::typing::Typing;

    // 96 columns of 8 points and 35 rows of 16.
    const ROOM: Rect = Rect::new(230.0, 34.0, 770.0, 566.0);

    fn contents() -> Contents {
        Contents::new(TERMINAL_FONT, Box::new(TestCards))
    }

    // On the made-up plain screen.
    fn keep(contents: &mut Contents, mux: &Mux, room: Rect) -> Kept {
        contents.keep(mux, room, &HalfItsSize, &HalfItsSize)
    }

    fn panes(mux: &Mux) -> Vec<PaneId> {
        mux.tabs().iter().flat_map(Tab::pane_ids).collect()
    }

    fn size_shown(contents: &Contents, pane: PaneId) -> Option<(u16, u16)> {
        contents
            .frame(pane)
            .map(PaneFrame::size)
            .map(|GridSize { columns, rows }| (columns, rows))
    }

    // One mux has a second pane and the other has not, so the id is
    // one these contents were never shown.
    #[test]
    fn a_pane_asked_for_that_nothing_fills_is_none_and_is_said_once() {
        let mut split = Mux::new(None);
        let stranger = split
            .split(Axis::Across, ROOM, Size::new(0.0, 0.0))
            .unwrap_or_else(|error| panic!("{error}"));
        let kept = Mux::new(None);
        let mut contents = contents();
        assert!(keep(&mut contents, &kept, ROOM).changed);
        let known = panes(&kept)[0];
        let (found, lines) = logged(|| {
            let first = contents.frame(stranger).is_some();
            let again = contents.frame(stranger).is_some();
            let the_known = contents.frame(known).is_some();
            (first, again, the_known)
        });
        assert_eq!(found, (false, false, true));
        assert_eq!(
            lines,
            [(
                Level::Error,
                format!(
                    "{stranger:?} is drawn and nothing fills it: it is drawn empty, and this is said once"
                )
            )]
        );
    }

    #[test]
    fn a_pane_typed_to_that_nothing_fills_is_said_once_and_never_with_what_was_typed() {
        let mut split = Mux::new(None);
        let stranger = split
            .split(Axis::Across, ROOM, Size::new(0.0, 0.0))
            .unwrap_or_else(|error| panic!("{error}"));
        let mut contents = contents();
        assert!(keep(&mut contents, &Mux::new(None), ROOM).changed);
        let key = typed("s");
        let composed = Composed {
            text: "secret".to_owned(),
        };
        let (changed, lines) = logged(|| {
            let held = Modifiers::default();
            let a_key = contents.type_in(
                stranger,
                Typing::Key {
                    key: &key,
                    held,
                    keyboard: KEYBOARD,
                },
            );
            let text = contents.type_in(stranger, Typing::Composed(&composed));
            (a_key, text)
        });
        assert_eq!(changed, (false, false));
        assert_eq!(
            lines,
            [(
                Level::Error,
                format!(
                    "{stranger:?} is typed to and nothing fills it: what is typed goes nowhere, and this is said once"
                )
            )]
        );
    }

    // No action opens a pane in a tab behind today; a saved layout
    // will. Its shell starts at what the pane would hold in front.
    #[test]
    fn a_pane_of_a_tab_behind_that_nothing_fills_yet_is_filled_at_the_size_it_would_have() {
        let mut mux = Mux::new(None);
        let _second = mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
        let mut contents = contents();
        assert!(keep(&mut contents, &mux, ROOM).changed);
        let panes = panes(&mux);
        assert_eq!(size_shown(&contents, panes[0]), Some((96, 35)), "behind");
        assert_eq!(size_shown(&contents, panes[1]), Some((96, 35)), "in front");
        let smaller = Rect::new(230.0, 34.0, 400.0, 160.0);
        assert!(keep(&mut contents, &mux, smaller).changed);
        assert_eq!(size_shown(&contents, panes[0]), Some((96, 35)), "untold");
        assert_eq!(size_shown(&contents, panes[1]), Some((50, 10)));
        assert!(!keep(&mut contents, &mux, smaller).changed, "nothing new");
    }

    // The first tab gains a pane and goes behind before anything is
    // kept, as no action can do: its new pane is filled, and the pane
    // it had is told nothing until the tab is in front.
    #[test]
    fn filling_a_pane_of_a_tab_behind_tells_the_tabs_other_panes_nothing() {
        let mut mux = Mux::new(None);
        let mut contents = contents();
        assert!(keep(&mut contents, &mux, ROOM).changed);
        let new = mux
            .split(Axis::Across, ROOM, Size::new(0.0, 0.0))
            .unwrap_or_else(|error| panic!("{error}"));
        let _second = mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
        assert!(keep(&mut contents, &mux, ROOM).changed);
        let panes = panes(&mux);
        assert_eq!(panes[1], new);
        assert_eq!(size_shown(&contents, panes[0]), Some((96, 35)), "untold");
        assert_eq!(size_shown(&contents, panes[1]), Some((47, 35)), "its half");
        assert_eq!(size_shown(&contents, panes[2]), Some((96, 35)));
        mux.select_tab(0);
        assert!(keep(&mut contents, &mux, ROOM).changed);
        assert_eq!(size_shown(&contents, panes[0]), Some((47, 35)), "in front");
    }

    // Starts so many shells and no more.
    #[derive(Debug)]
    struct StartsOnly(usize);

    impl MakeShell for StartsOnly {
        fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
            let Some(left) = self.0.checked_sub(1) else {
                return Err(NoShell::new("no more shells"));
            };
            self.0 = left;
            TestCards.make(start)
        }
    }

    fn place(mux: &Mux) -> Option<(TabId, PaneId)> {
        mux.current_tab().map(|tab| (tab.id(), tab.focus()))
    }

    // Two panes side by side, the first in focus, each with a shell;
    // then a tab whose shell does not start, and then a third pane
    // beside the two, with the first closed before anything is kept,
    // as no action can do.
    #[test]
    fn where_the_person_was_is_where_they_were_when_every_pane_was_last_filled() {
        let mut mux = Mux::new(None);
        let mut contents = Contents::new(TERMINAL_FONT, Box::new(StartsOnly(2)));
        assert_eq!(contents.was(), None, "nothing is kept yet");
        let _second = mux
            .split(Axis::Across, ROOM, Size::new(0.0, 0.0))
            .unwrap_or_else(|error| panic!("{error}"));
        let first = panes(&mux)[0];
        assert!(mux.focus_pane(first));
        assert!(keep(&mut contents, &mux, ROOM).unfilled.is_empty());
        let before = place(&mux);
        assert_eq!(contents.was(), before);

        let _tab = mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
        let kept = keep(&mut contents, &mux, ROOM);
        assert_eq!(kept.unfilled.len(), 1, "the new tab's pane");
        assert_ne!(place(&mux), before, "the mux has moved on");
        assert_eq!(contents.was(), before, "and this has not");

        assert!(!mux.close_pane_by_id(kept.unfilled[0].pane));
        assert!(!mux.close_pane_by_id(first));
        assert!(keep(&mut contents, &mux, ROOM).unfilled.is_empty());
        assert_eq!(contents.was(), place(&mux), "every pane is filled again");
        assert_ne!(contents.was(), before);
    }
}
