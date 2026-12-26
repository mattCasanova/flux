use flux_config::Config;
use flux_input::Wheel;
use flux_mux::{PaneId, TabId};
use flux_views::PageHit;

use super::Contents;
use crate::page::{Asked, Page};
use crate::typing::{Outcome, Pasted, Typed, Typing};

// The settings pages, each in a pane's place and kept by the pane's id,
// beside what fills the other panes: a pane has a content or a page and
// never both. A page wants nothing a shell's content has (a size told, a
// frame, an end), so it is no kind of that. `keep` drops a page with its
// pane, as it drops a content.

// The pane that holds the page, where one is open. Whoever opens one asks
// first, so there is one at most.
pub(crate) fn pane(contents: &Contents) -> Option<PaneId> {
    contents.pages.keys().next().copied()
}

pub(crate) fn holds(contents: &Contents, pane: PaneId) -> bool {
    contents.pages.contains_key(&pane)
}

// In a pane nothing fills yet: the keep that follows starts no shell in
// it. No pane with a shell is made a page's.
pub(crate) fn open(contents: &mut Contents, pane: PaneId, shown: Page) {
    if contents.panes.contains_key(&pane) {
        log::error!(
            "{pane:?} has a shell and is asked to hold the settings page: it keeps its shell"
        );
        return;
    }
    contents.pages.insert(pane, shown);
}

// The page came to the front from another tab.
pub(crate) fn came_from(contents: &mut Contents, tab: Option<TabId>) {
    let pages = contents.pages.values_mut();
    pages.for_each(|shown| shown.came_from(tab));
}

// What each page asked for since the last keep. One that has not the keys
// leaves the field it was typed in first, which may ask for what was typed
// there: so a page whose pane has closed is asked before it is dropped.
pub(crate) fn asked(contents: &mut Contents, has_the_keys: Option<PaneId>) -> Vec<Asked> {
    let pages = contents.pages.iter_mut();
    let asked = pages.flat_map(|(pane, shown)| {
        if has_the_keys != Some(*pane) {
            shown.lost_the_keys();
        }
        shown.take_asked()
    });
    asked.collect()
}

// Each page is told what the window has, and how many of its rows fit.
// True when a row says another value.
pub(crate) fn show(contents: &mut Contents, settings: &Config, rows_that_fit: usize) -> bool {
    let pages = contents.pages.values_mut();
    let shown = pages.map(|page| page.show(settings.clone(), rows_that_fit));
    shown.filter(|changed| *changed).count() > 0
}

// True when there was a page to press.
pub(crate) fn press(contents: &mut Contents, pane: PaneId, hit: PageHit) -> bool {
    let shown = contents.pages.get_mut(&pane);
    shown.map(|shown| shown.press(hit)).is_some()
}

pub(crate) fn turn(contents: &mut Contents, pane: PaneId, wheel: Wheel) -> bool {
    let shown = contents.pages.get_mut(&pane);
    shown.is_some_and(|shown| shown.turn(wheel))
}

pub(crate) fn selected_text(contents: &Contents, pane: PaneId) -> Option<&str> {
    contents.pages.get(&pane)?.selected_text()
}

pub(crate) fn cut(contents: &mut Contents, pane: PaneId) -> Option<String> {
    contents.pages.get_mut(&pane)?.cut()
}

pub(crate) fn undo(contents: &mut Contents, pane: PaneId) -> bool {
    let shown = contents.pages.get_mut(&pane);
    shown.is_some_and(Page::undo)
}

pub(crate) fn redo(contents: &mut Contents, pane: PaneId) -> bool {
    let shown = contents.pages.get_mut(&pane);
    shown.is_some_and(Page::redo)
}

// What is typed in a page's pane. The page is the engine's own and reads
// no key as a program would. A paste is typed as text an input method
// made is, and files are no setting's value.
pub(super) fn type_in(page: &mut Page, typing: Typing<'_>) -> Typed<bool> {
    let new = match typing {
        Typing::Key { key, held, .. } => page.key(key, held),
        Typing::Composing(composing) => page.compose(composing),
        Typing::Composed(composed) => page.composed(&composed.text),
        Typing::Paste(Pasted::Text(text)) => page.composed(text),
        Typing::Paste(Pasted::Files(_)) => {
            return Typed {
                new: false,
                outcome: Outcome::FilesNotTaken,
            };
        }
    };
    Typed {
        new,
        outcome: Outcome::Taken,
    }
}
