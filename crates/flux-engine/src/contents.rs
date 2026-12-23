use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use flux_font::{CellPixels, CellSize, Measure};
use flux_math::{PixelSize, Rect, TerminalSize};
use flux_mux::{Mux, PaneId, Tab, TabId};
use flux_paneframe::PaneFrame;
use flux_terminal::TerminalSetup;
use flux_theme::Theme;
use flux_views::{Frames, MainArea, TerminalStyle};

use crate::pane_content::{PaneContent, Telling};
use crate::shell::{MakeShell, NoShell, ShellStart};
use crate::typing::Typing;

// What fills each pane, kept by the pane's id, outside the mux. How
// the terminal's text is drawn is here too, the one value of it the
// state holds: a shell's size comes from its font's cell (its cells
// from the cell in points, by the layout, and with them the cell in
// pixels, for its PTY), and the rest of it is handed whole to
// whoever draws.
//
// Panes come and go in many places (the start, a new tab, a split, a
// closed tab, a closed pane), and none of them makes or drops a
// shell: `keep` does both, from what the mux then holds.
#[derive(Debug)]
pub(crate) struct Contents {
    terminal: TerminalStyle,
    // How many lines each shell keeps of what has left its screen,
    // as the settings say: put in what each shell's terminal is
    // made with as it is started.
    scrollback_lines: usize,
    maker: Box<dyn MakeShell>,
    panes: HashMap<PaneId, PaneContent>,
    // The panes a frame was asked for and there was none, so that
    // each is said once and not at every draw. Asking only reads, so
    // this alone is changed behind a `&self`.
    missed: RefCell<HashSet<PaneId>>,
    was: Option<(TabId, PaneId)>,
}

// What one `keep` came to. A pane it could not fill is handed back
// with why, and so is each pane whose shell has ended: the mux is
// not `keep`'s to change.
//
// Whoever is handed either list owes two things, and then a keep
// again. A pane that could not be filled is closed, or has the
// reason said in it (`say_in`), which fills it. A pane whose shell
// has ended is closed: nothing else takes the end back. Until both
// are done no shell is told its size or whether it is on screen, as
// a keep that knows of such a pane tells nothing.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    // Whether what a pane on screen shows changed.
    pub(crate) changed: bool,
    pub(crate) unfilled: Vec<Unfilled>,
    // In the mux's order, so that closing them goes the same way at
    // every run.
    pub(crate) ended: Vec<PaneId>,
}

// What came of closing the panes a keep handed back for their
// shells' ends and keeping again: whether to go round once more.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Round {
    // Nothing is handed back.
    Settled,
    // Something is handed back that another round would not mend,
    // and it is said in the log: no round follows.
    Stuck,
    // Every pane that was closed is gone, and these have said since
    // that their shells ended too: they are to be closed, and the
    // panes kept again.
    More(Vec<PaneId>),
}

impl Kept {
    // `closed` is the panes that were closed before this keep. It
    // is `More` only where each of them is gone, so a round that
    // follows has fewer panes than the last, and the rounds end
    // whatever the mux did with a pane it was told to close.
    //
    // A pane handed back with nothing in it stops the rounds too:
    // each keep starts a process for such a pane, on the thread that
    // draws, and it was acted on once already. The panes whose
    // shells ended that are handed back with it stay open then, and
    // are handed back by the first keep of the next change.
    pub(crate) fn after_closing(self, closed: &[PaneId]) -> Round {
        let (open_yet, new): (Vec<PaneId>, Vec<PaneId>) = self
            .ended
            .into_iter()
            .partition(|pane| closed.contains(pane));
        for still in &self.unfilled {
            log::error!(
                "{:?} has no shell and was not closed for it: it is drawn empty",
                still.pane
            );
        }
        if !open_yet.is_empty() {
            log::error!("{open_yet:?} were closed, their shells having ended, and are open yet");
        }
        if self.unfilled.is_empty() && open_yet.is_empty() {
            return if new.is_empty() {
                Round::Settled
            } else {
                Round::More(new)
            };
        }
        if !new.is_empty() {
            log::error!(
                "{new:?} stay open until the next change, though their shells have ended: the panes are kept no more in this one"
            );
        }
        Round::Stuck
    }
}

#[derive(Debug)]
pub(crate) struct Unfilled {
    pub(crate) pane: PaneId,
    pub(crate) size: TerminalSize,
    pub(crate) why: NoShell,
}

// What a keep is handed with the tabs and the room they lie in, one
// value with a name for each thing: who measures the cell in
// points, who says it in pixels, and the theme. It is made where
// the panes are kept (`router/panes.rs`), at each keep, of what the
// state then holds, so one thing more for a keep is a field here.
//
// The theme is the state's own, lent: these contents keep no color
// of it, so there is nothing to bring back in step when a theme is
// changed. What a shell's terminal is made with is one value, made
// where a shell is started and not at each keep: the palette of
// the theme lent, and the count of lines these contents hold. A
// shell that runs is not told a new theme: nothing changes one
// yet, and the step that does adds that telling, as `tell` tells a
// size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct KeepWith<'a> {
    pub(crate) text: &'a dyn Measure,
    pub(crate) pixels: &'a dyn CellPixels,
    pub(crate) theme: &'a Theme,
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
    pub(crate) fn new(
        terminal: TerminalStyle,
        scrollback_lines: usize,
        maker: Box<dyn MakeShell>,
    ) -> Self {
        Self {
            terminal,
            scrollback_lines,
            maker,
            panes: HashMap::new(),
            missed: RefCell::new(HashSet::new()),
            was: None,
        }
    }

    pub(crate) const fn terminal(&self) -> TerminalStyle {
        self.terminal
    }

    pub(crate) fn cell(&self, text: &dyn Measure) -> CellSize {
        text.cell(self.terminal.font().size)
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
    // Where a pane could not be filled, or a pane's shell is known
    // by then to have ended (at news of it before this keep, or at
    // its first take in it), no shell is told anything: the pane is
    // about to be closed, and a shell beside it would be told a
    // size, or one behind it that it is hidden, for a layout that
    // never comes to be. The keep after it is closed tells them.
    //
    // Last, every pane whose shell has ended is handed back, however
    // the end was learned: by then, or in the telling, at the take
    // after a new size or at the take of a pane shown again. So it
    // is asked of what fills each pane, after all of those, and
    // noted nowhere else.
    pub(crate) fn keep(&mut self, tabs: &Mux, room: Rect, with: KeepWith<'_>) -> Kept {
        let cell = ScreenCell {
            points: self.cell(with.text),
            pixels: with.pixels.cell_pixels(self.terminal.font().size),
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
                let setup = TerminalSetup::new(with.theme.palette())
                    .with_scrollback_lines(self.scrollback_lines);
                for (pane, size) in cell.sizes(tab, room) {
                    let start = ShellStart {
                        pane,
                        folder: folder_of(tab, pane),
                        size,
                        setup: &setup,
                    };
                    self.fill(start, on_screen, &mut kept);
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
        let a_pane_is_to_close = !kept.unfilled.is_empty() || !self.ended(tabs).is_empty();
        if !a_pane_is_to_close {
            kept.changed |= self.tell(tabs, room, cell);
            self.was = tabs.current_tab().map(|tab| (tab.id(), tab.focus()));
        }
        kept.ended = self.ended(tabs);
        kept
    }

    fn ended(&self, tabs: &Mux) -> Vec<PaneId> {
        tabs.tabs()
            .iter()
            .flat_map(Tab::pane_ids)
            .filter(|pane| self.panes.get(pane).is_some_and(PaneContent::ended))
            .collect()
    }

    // The tab that was in front and the pane that had the focus at
    // the last keep that told the shells: every pane was filled
    // then, and no shell was known to have ended, though one may
    // have said so in that telling. It is where the person was
    // before whatever opened a pane that could not be. It is here,
    // and not the state's, as only this knows when that was.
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

    fn fill(&mut self, start: ShellStart<'_>, on_screen: bool, kept: &mut Kept) {
        let ShellStart { pane, size, .. } = start;
        let Entry::Vacant(empty) = self.panes.entry(pane) else {
            return;
        };
        log::debug!("a shell for {pane:?}, of {size:?}");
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
    use std::cell::RefCell;
    use std::rc::Rc;

    use flux_color::Color;
    use flux_input::{Composed, Modifiers};
    use flux_math::{GridSize, Rect, Size, TerminalSize};
    use flux_mux::{Axis, Mux, PaneId, Tab, TabId};
    use flux_paneframe::PaneFrame;
    use flux_terminal::TerminalSetup;
    use flux_testlog::logged;

    use flux_testscene::{CELL_PIXELS, HalfItsSize, KEYBOARD, TERMINAL_FONT, default_theme, typed};
    use flux_theme::Theme;
    use flux_views::{Frames as _, TerminalStyle};
    use log::Level;

    use super::{Contents, KeepWith, Kept, Round, Unfilled};
    use crate::shell::{EngineShell, MakeShell, NoShell, ShellStart};
    use crate::test_card::TestCards;
    use crate::typing::Typing;

    const TERMINAL: TerminalStyle = TerminalStyle::new(TERMINAL_FONT);
    const LINES_KEPT: usize = 100;

    // 96 columns of 8 points and 35 rows of 16.
    const ROOM: Rect = Rect::new(230.0, 34.0, 770.0, 566.0);

    fn contents() -> Contents {
        Contents::new(TERMINAL, LINES_KEPT, Box::new(TestCards))
    }

    // On the made-up plain screen, in the default theme.
    fn keep(contents: &mut Contents, mux: &Mux, room: Rect) -> Kept {
        keep_in(contents, mux, room, &default_theme())
    }

    fn keep_in(contents: &mut Contents, mux: &Mux, room: Rect, theme: &Theme) -> Kept {
        let with = KeepWith {
            text: &HalfItsSize,
            pixels: &HalfItsSize,
            theme,
        };
        contents.keep(mux, room, with)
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

    // Notes what each shell's terminal is to be made with.
    #[derive(Debug)]
    struct NotesSetups(Rc<RefCell<Vec<TerminalSetup>>>);

    impl MakeShell for NotesSetups {
        fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
            self.0.borrow_mut().push(start.setup.clone());
            TestCards.make(start)
        }
    }

    // These contents keep no color of a theme: a theme changed is
    // one assignment where the state holds it, and the next shell
    // has it with nothing told here. The count of lines is the
    // contents' own, and goes with the colors in the one value.
    #[test]
    fn a_shell_is_started_with_the_colors_of_the_theme_its_keep_was_handed_and_the_count() {
        let started = Rc::new(RefCell::new(Vec::new()));
        let mut contents = Contents::new(
            TERMINAL,
            LINES_KEPT,
            Box::new(NotesSetups(Rc::clone(&started))),
        );
        let mut mux = Mux::new(None);
        let first = default_theme();
        let mut second = default_theme();
        second.background = Color::from_rgb(0x12, 0x34, 0x56);
        assert_ne!(first.palette(), second.palette());
        let made_of =
            |theme: &Theme| TerminalSetup::new(theme.palette()).with_scrollback_lines(LINES_KEPT);
        assert_ne!(
            made_of(&first),
            TerminalSetup::new(first.palette()),
            "the count is not the one a terminal has where nobody says"
        );

        let _first = keep_in(&mut contents, &mux, ROOM, &first);
        let _same = keep_in(&mut contents, &mux, ROOM, &second);
        assert_eq!(started.borrow().len(), 1, "one pane, one shell");
        assert_eq!(started.borrow()[0], made_of(&first));

        let _split = mux
            .split(Axis::Across, ROOM, Size::new(0.0, 0.0))
            .unwrap_or_else(|error| panic!("{error}"));
        let _kept = keep_in(&mut contents, &mux, ROOM, &second);
        assert_eq!(*started.borrow(), [made_of(&first), made_of(&second)]);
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
        let mut contents = Contents::new(TERMINAL, LINES_KEPT, Box::new(StartsOnly(2)));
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

    // Three panes of one mux, as only a mux makes a pane's id.
    fn three_panes() -> [PaneId; 3] {
        let mut mux = Mux::new(None);
        for axis in [Axis::Across, Axis::Down] {
            let _new = mux
                .split(axis, ROOM, Size::new(0.0, 0.0))
                .unwrap_or_else(|error| panic!("{error}"));
        }
        let panes = panes(&mux);
        [panes[0], panes[1], panes[2]]
    }

    fn handed_back(unfilled: &[PaneId], ended: &[PaneId]) -> Kept {
        let unfilled = unfilled
            .iter()
            .map(|pane| Unfilled {
                pane: *pane,
                size: TerminalSize {
                    grid: GridSize {
                        columns: 80,
                        rows: 24,
                    },
                    cell_pixels: CELL_PIXELS,
                },
                why: NoShell::new("no PTY is left"),
            })
            .collect();
        Kept {
            changed: false,
            unfilled,
            ended: ended.to_vec(),
        }
    }

    #[test]
    fn a_keep_that_hands_nothing_back_after_a_closing_is_settled_and_says_nothing() {
        let [a, b, _] = three_panes();
        let (round, lines) = logged(|| handed_back(&[], &[]).after_closing(&[a, b]));
        assert_eq!(round, Round::Settled);
        assert_eq!(lines, []);
    }

    #[test]
    fn panes_that_say_their_shells_ended_once_the_closed_are_gone_are_one_round_more() {
        let [a, b, c] = three_panes();
        let (round, lines) = logged(|| handed_back(&[], &[b, c]).after_closing(&[a]));
        assert_eq!(round, Round::More(vec![b, c]));
        assert_eq!(lines, []);
        let after_none = handed_back(&[], &[a]).after_closing(&[]);
        assert_eq!(after_none, Round::More(vec![a]), "none was closed before");
    }

    fn stay_open(panes: &[PaneId]) -> String {
        format!(
            "{panes:?} stay open until the next change, though their shells have ended: the panes are kept no more in this one"
        )
    }

    fn not_closed(pane: PaneId) -> String {
        format!("{pane:?} has no shell and was not closed for it: it is drawn empty")
    }

    // The mux closes any pane it holds, so nothing but made-up
    // values gets here: a pane closed and handed back again would
    // go round for ever.
    #[test]
    fn a_pane_that_was_closed_and_is_handed_back_again_stops_the_rounds_and_is_an_error() {
        let [a, b, c] = three_panes();
        let (round, lines) = logged(|| handed_back(&[], &[a, b, c]).after_closing(&[a, b]));
        assert_eq!(round, Round::Stuck);
        assert_eq!(
            lines,
            [
                (
                    Level::Error,
                    format!(
                        "{:?} were closed, their shells having ended, and are open yet",
                        [a, b]
                    )
                ),
                (Level::Error, stay_open(&[c]))
            ]
        );
    }

    // A pane with no shell is closed, or filled with the reason,
    // after the first keep: none is handed back by a later one.
    #[test]
    fn a_pane_handed_back_with_nothing_in_it_stops_the_rounds_and_is_an_error() {
        let [a, b, _] = three_panes();
        let (round, lines) = logged(|| handed_back(&[b], &[]).after_closing(&[a]));
        assert_eq!(round, Round::Stuck);
        assert_eq!(lines, [(Level::Error, not_closed(b))]);
    }

    #[test]
    fn panes_whose_shells_ended_stay_open_and_are_said_where_one_with_nothing_stops_the_rounds() {
        let [a, b, c] = three_panes();
        let (round, lines) = logged(|| handed_back(&[a, b], &[c]).after_closing(&[]));
        assert_eq!(round, Round::Stuck);
        assert_eq!(
            lines,
            [
                (Level::Error, not_closed(a)),
                (Level::Error, not_closed(b)),
                (Level::Error, stay_open(&[c]))
            ]
        );
    }
}
