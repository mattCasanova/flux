use std::path::{Path, PathBuf};

use flux_complete::{Around, Edit};

use super::{PaneBox, at_tab};
use crate::completing::{Came, Summoned, detail};
use crate::completion::CompletionFound;
use crate::entry_says::Said;
use crate::picking::Pick;

// What became of a Tab, of a press on the strip, of an answer to either, or
// of a key or a press at the menu that is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Completed {
    Nothing,
    // What the box shows is another.
    Shown,
    // And its line is to be run, as at an Enter.
    Runs,
    // A button of the strip has nothing to offer: what it typed is gone.
    Unoffered(Pick),
}

impl Completed {
    pub(crate) const fn is_shown(self) -> bool {
        !matches!(self, Self::Nothing)
    }
}

// A Tab. True where the word is completed by now: else it may be once
// what is to ask is answered.
pub(crate) fn tab(pane_box: &mut PaneBox, around: &Around) -> bool {
    let at = at_tab(&pane_box.input_box, around);
    if let Some(edit) = pane_box.completing.press(at, Summoned::ByTab) {
        return puts_in(pane_box, &edit);
    }
    let came = pane_box
        .completing
        .hears_its_names(pane_box.beside.names(), at);
    comes(pane_box, came).is_shown()
}

// A press on a button of the strip: its line is typed, over nothing or over
// a line a button typed, and what it takes is asked for. Where that cannot
// be asked, as of a shell that has said no folder, the line goes again.
pub(crate) fn summon(pane_box: &mut PaneBox, pick: Pick, around: &Around) -> Completed {
    let _was_walking = pane_box.input_box.keep_what_is_stood_on();
    let all = 0..pane_box.input_box.text().len();
    let _typed = pane_box.input_box.replace(all, pick.line());
    let at = at_tab(&pane_box.input_box, around);
    let at_once = pane_box.completing.press(at, Summoned::ByButton(pick));
    if at_once.is_none() && pane_box.completing.waits() {
        return Completed::Shown;
    }
    pane_box.completing.stop();
    comes(pane_box, Came::Unoffered(pick))
}

// An answer to what a Tab or a button asked.
pub(crate) fn answered(
    pane_box: &mut PaneBox,
    CompletionFound { asked, found }: &CompletionFound,
    around: &Around,
) -> Completed {
    let at = at_tab(&pane_box.input_box, around);
    let came = pane_box.completing.hears(asked.number, found.as_ref(), at);
    comes(pane_box, came)
}

// By its number, as a press on a row does. The menu closes.
pub(crate) fn pick(pane_box: &mut PaneBox, index: usize) -> Completed {
    if pane_box.completing.menu().is_none() {
        let picked = pane_box.recalling.pick(index, &mut pane_box.input_box);
        return shown_if(picked);
    }
    let came = pane_box.completing.pick(index);
    let is_picked = came != Came::Nothing;
    match comes(pane_box, came) {
        Completed::Nothing => shown_if(is_picked),
        other @ (Completed::Shown | Completed::Runs | Completed::Unoffered(_)) => other,
    }
}

pub(super) fn comes(pane_box: &mut PaneBox, came: Came) -> Completed {
    match came {
        Came::Nothing => Completed::Nothing,
        Came::Menu => Completed::Shown,
        Came::Edit(edit) => shown_if(puts_in(pane_box, &edit)),
        Came::Runs(edit) => {
            let _is_another = puts_in(pane_box, &edit);
            Completed::Runs
        }
        Came::Left => {
            pane_box.input_box.clear();
            Completed::Shown
        }
        Came::Unoffered(pick) => {
            pane_box.input_box.clear();
            Completed::Unoffered(pick)
        }
    }
}

const fn shown_if(is_shown: bool) -> Completed {
    if is_shown {
        Completed::Shown
    } else {
        Completed::Nothing
    }
}

fn puts_in(pane_box: &mut PaneBox, edit: &Edit) -> bool {
    pane_box.input_box.replace(edit.over.clone(), &edit.text)
}

// What the disk is to be asked of the row the menu stands on, for the card
// beside it; and its answer, true where the card is another.

pub(crate) fn detail_to_ask(pane_box: &mut PaneBox) -> Option<PathBuf> {
    detail::to_ask(&mut pane_box.completing)
}

pub(crate) fn detail_is(pane_box: &mut PaneBox, path: &Path, said: Said) -> bool {
    detail::is(&mut pane_box.completing, path, said)
}
