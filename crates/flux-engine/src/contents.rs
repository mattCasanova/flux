use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::mem;
use std::path::Path;
use std::time::Instant;

use flux_font::{CellSize, Measure};
use flux_keys::KeyboardReport;
use flux_math::{PixelSize, Rect, TerminalSize};
use flux_mux::{Mux, PaneId, Tab, TabId};
use flux_paneframe::ProgramNotice;
use flux_terminal::TerminalSetup;
use flux_views::{MainArea, PaneSize, TerminalStyle};

use crate::branches::{BranchAsked, BranchRead};
use crate::history::ForHistory;
use crate::keep_with::KeepWith;
use crate::kept::{Kept, Unfilled};
use crate::live::PaneRules;
use crate::page::Page;
use crate::pane_content::{PaneContent, Telling};
use crate::program_copies::ProgramCopy;
use crate::scrolling::Scrolling;
use crate::shell::{MakeShell, ShellStart};
use crate::typing::{Typed, Typing};

pub(crate) mod beside;
pub(crate) mod blocks;
pub(crate) mod changes;
pub(crate) mod completions;
pub(crate) mod frames;
pub(crate) mod live;
pub(crate) mod menus;
pub(crate) mod mouse;
pub(crate) mod pages;
pub(crate) mod selected;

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
    rules: PaneRules,
    maker: Box<dyn MakeShell>,
    panes: HashMap<PaneId, PaneContent>,
    // The settings pages, each in a pane no shell fills (`pages.rs`).
    pages: HashMap<PaneId, Page>,
    // The panes a frame was asked for and there was none, so that
    // each is said once and not at every draw. Asking only reads, so
    // this alone is changed behind a `&self`.
    missed: RefCell<HashSet<PaneId>>,
    was: Option<(TabId, PaneId)>,
    // The pane last told it has the keyboard, if one was.
    told_it_has_keyboard: Option<PaneId>,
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
    // it: the layout's cells and heights, with the cell's pixels joined on.
    fn sizes(self, tab: &Tab, room: Rect) -> impl Iterator<Item = (PaneId, TerminalSize)> {
        MainArea::pane_sizes(tab, room, self.points)
            .into_iter()
            .map(
                move |PaneSize {
                          pane,
                          grid,
                          heights,
                      }| {
                    let size = TerminalSize {
                        grid,
                        cell_pixels: self.pixels,
                        heights,
                    };
                    (pane, size)
                },
            )
    }
}

impl Contents {
    pub(crate) fn new(
        (terminal, scrollback_lines, rules): (TerminalStyle, usize, PaneRules),
        maker: Box<dyn MakeShell>,
    ) -> Self {
        Self {
            terminal,
            scrollback_lines,
            rules,
            maker,
            panes: HashMap::new(),
            pages: HashMap::new(),
            missed: RefCell::new(HashSet::new()),
            was: None,
            told_it_has_keyboard: None,
        }
    }

    pub(crate) const fn terminal(&self) -> TerminalStyle {
        self.terminal
    }

    pub(crate) const fn scrollback_lines(&self) -> usize {
        self.scrollback_lines
    }

    pub(crate) const fn rules(&self) -> PaneRules {
        self.rules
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
    // told its size when its tab next comes in front. And the pane
    // that has the keyboard is told so, and the one that had it
    // that it lost it, where that is another pane than the last.
    //
    // Where a pane could not be filled, or a pane's shell is known
    // by then to have ended (at news of it before this keep, or at
    // its first take in it), no shell is told anything: the pane is
    // about to be closed, and a shell beside it would be told a
    // size, or one behind it that it is hidden, for a layout that
    // never comes to be. The keep after it is closed tells them.
    //
    // Whatever command was first seen to run by then, at a take in the
    // change this keep ends or in the keep itself, is stamped.
    //
    // Last, every pane whose shell has ended is handed back, however
    // the end was learned: by then, or in the telling, at the take
    // after a new size, at the take of a pane shown again or at the
    // take before a pane's program is told of the keyboard. So it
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
            if panes.iter().any(|pane| self.is_empty(*pane)) {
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
        self.pages.retain(|pane, _| open.contains(pane));
        self.missed.get_mut().retain(|pane| open.contains(pane));
        let a_pane_is_to_close = !kept.unfilled.is_empty() || !self.ended(tabs).is_empty();
        if !a_pane_is_to_close {
            kept.changed |= self.tell(tabs, room, cell);
            kept.changed |= self.tell_who_has_the_keyboard(with.has_keyboard);
            self.was = tabs.current_tab().map(|tab| (tab.id(), tab.focus()));
        }
        self.panes
            .values_mut()
            .for_each(|content| content.stamp(with.now));
        kept.ended = self.ended(tabs);
        kept
    }

    // Neither a content nor a page.
    fn is_empty(&self, pane: PaneId) -> bool {
        !self.panes.contains_key(&pane) && !self.pages.contains_key(&pane)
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
                    // A pane a zoomed one hides is as one of a tab behind:
                    // nobody sees it, so it wakes nobody for what it reads.
                    changed |= content.show(on_screen && tab.shows(pane));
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
        // A page's pane has no shell.
        if self.pages.contains_key(&pane) {
            return;
        }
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
    pub(crate) fn type_in(&mut self, pane: PaneId, typing: Typing<'_>) -> Typed<bool> {
        if let Some(page) = self.pages.get_mut(&pane) {
            return pages::type_in(page, typing);
        }
        let Some(content) = self.panes.get_mut(&pane) else {
            if self.missed.get_mut().insert(pane) {
                log::error!(
                    "{pane:?} is typed to and nothing fills it: what is typed goes nowhere, and this is said once"
                );
            }
            return Typed::nothing();
        };
        let shown = content.shown();
        content.type_in(typing).map(|new| new && shown)
    }

    // Told at each keep that tells the shells, it is news only
    // where another pane has the keyboard than the last told: the
    // one that had it is told it lost it, and the one that has it
    // that it gained it, each to say so to its program if that
    // asked. So no place that moves the focus says so. A pane that
    // has closed since is told nothing. True when what is drawn
    // changed, which is when the take before a telling found
    // something written.
    fn tell_who_has_the_keyboard(&mut self, now: Option<PaneId>) -> bool {
        let was = mem::replace(&mut self.told_it_has_keyboard, now);
        if was == now {
            return false;
        }
        let mut changed = false;
        for (pane, report) in [(was, KeyboardReport::Lost), (now, KeyboardReport::Gained)] {
            if let Some(content) = pane.and_then(|pane| self.panes.get_mut(&pane)) {
                changed |= content.report_keyboard(report) && content.shown();
            }
        }
        changed
    }

    // A turn of the wheel over a pane: true when what is drawn
    // changed, which is when the pane's view moved. A pane with
    // nothing in it is the same slip as one typed to, said the same
    // once.
    pub(crate) fn scroll(&mut self, pane: PaneId, scrolling: Scrolling) -> bool {
        let Some(content) = self.panes.get_mut(&pane) else {
            if self.missed.get_mut().insert(pane) {
                log::error!(
                    "{pane:?} is scrolled and nothing fills it: the wheel moves nothing, and this is said once"
                );
            }
            return false;
        };
        content.scroll(scrolling) && content.shown()
    }

    // Where each pane's shell says it is, of those that say so.
    pub(crate) fn folders(&self) -> impl Iterator<Item = (PaneId, &Path)> {
        let panes = self.panes.iter();
        panes.filter_map(|(pane, content)| Some((*pane, content.folder()?)))
    }

    // Asked for again at the next keep, each of them.
    pub(crate) fn branches_may_be_others(&mut self) {
        let panes = self.panes.values_mut();
        panes.for_each(PaneContent::branch_may_be_another);
    }

    // Each pane's newest prompt, where it is another than the last.
    pub(crate) fn branches_to_ask(&mut self) -> Vec<BranchAsked> {
        let panes = self.panes.values_mut();
        panes.filter_map(PaneContent::branch_to_ask).collect()
    }

    // In the panes' order. What each has is given once.
    pub(crate) fn for_history(&mut self, tabs: &Mux) -> ForHistory {
        let mut asked = ForHistory::default();
        for pane in tabs.tabs().iter().flat_map(Tab::pane_ids) {
            if let Some(content) = self.panes.get_mut(&pane) {
                content.for_history(&mut asked);
            }
        }
        asked
    }

    // What the programs of each pane are to have written to the clipboard
    // at `now`, in the panes' order: where two write at once, the last
    // pane's stays.
    pub(crate) fn copies_due(&mut self, tabs: &Mux, now: Instant) -> Vec<ProgramCopy> {
        let allowed = self.rules.programs_copy;
        let panes = tabs.tabs().iter().flat_map(Tab::pane_ids);
        let due = |pane| self.panes.get_mut(&pane)?.copies_mut()?.due(allowed, now);
        panes.filter_map(due).collect()
    }

    // A branch that was asked for. True when what is drawn changed. The
    // pane may have closed since.
    pub(crate) fn branch_is(&mut self, read: BranchRead) -> bool {
        let Some(content) = self.panes.get_mut(&read.pane) else {
            log::debug!("{:?} is gone: a branch read for it is dropped", read.pane);
            return false;
        };
        content.branch_is(read) && content.shown()
    }

    // True when what a pane says in its tab's row is another than at the
    // last look, whichever take found it. Each is asked, as each forgets
    // it then.
    pub(crate) fn rows_changed(&mut self) -> bool {
        let changed = self.panes.values_mut().map(PaneContent::row_changed);
        changed.filter(|changed| *changed).count() > 0
    }

    // A notice a program in the pane put up while its tab was behind, once.
    pub(crate) fn notice_to_say(&mut self, pane: PaneId) -> Option<ProgramNotice> {
        self.panes.get_mut(&pane)?.notice_to_say()
    }

    // Whether any tab's row has a bar that slides: frames are owed while
    // one is drawn.
    pub(crate) fn a_bar_slides(&self) -> bool {
        self.panes.values().any(PaneContent::bar_slides)
    }

    // The next moment the time of a command in view reads another.
    pub(crate) fn next_tick(&self) -> Option<Instant> {
        self.panes.values().filter_map(PaneContent::next_tick).min()
    }

    // True when one does. Each pane is asked, as each keeps its own.
    pub(crate) fn tick(&mut self, now: Instant) -> bool {
        let ticks = self.panes.values_mut().map(|content| content.tick(now));
        ticks.filter(|ticked| *ticked).count() > 0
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
    use std::time::Instant;

    use flux_color::Color;
    use flux_input::{Composed, Modifiers};
    use flux_math::{GridSize, Rect, Size};
    use flux_mux::{Axis, Mux, PaneId, Tab, TabId};
    use flux_paneframe::PaneFrame;
    use flux_terminal::TerminalSetup;
    use flux_testlog::logged;

    use flux_testscene::{HalfItsSize, KEYBOARD, TERMINAL_FONT, default_theme, typed};
    use flux_theme::Theme;
    use flux_views::{Frames as _, TerminalStyle};
    use log::Level;

    use super::Contents;
    use crate::keep_with::KeepWith;
    use crate::kept::Kept;
    use crate::live::PaneRules;
    use crate::shell::{EngineShell, MakeShell, NoShell, ShellStart};
    use crate::test_card::TestCards;
    use crate::typing::{ReadBy, Typed, Typing};

    const TERMINAL: TerminalStyle = TerminalStyle::new(TERMINAL_FONT);
    const LINES_KEPT: usize = 100;
    const RULES: PaneRules = PaneRules {
        colors_the_line: true,
        offers_hidden: true,
        programs_copy: true,
    };
    const SETTINGS: (TerminalStyle, usize, PaneRules) = (TERMINAL, LINES_KEPT, RULES);

    // 96 columns of 8 points and 35 rows of 16.
    const ROOM: Rect = Rect::new(230.0, 34.0, 770.0, 566.0);

    fn contents() -> Contents {
        Contents::new(SETTINGS, Box::new(TestCards))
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
            has_keyboard: None,
            now: Instant::now(),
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
                    history: &flux_history::History::new(),
                    date: std::time::SystemTime::UNIX_EPOCH,
                    by: ReadBy {
                        home: None,
                        rules: RULES,
                    },
                },
            );
            let text = contents.type_in(stranger, Typing::Composed(&composed));
            (a_key, text)
        });
        assert_eq!(changed, (Typed::nothing(), Typed::nothing()));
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
        let mut contents = Contents::new(SETTINGS, Box::new(NotesSetups(Rc::clone(&started))));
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
        let mut contents = Contents::new(SETTINGS, Box::new(StartsOnly(2)));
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
