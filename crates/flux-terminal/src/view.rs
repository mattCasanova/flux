use flux_blocks::{Beside, BlockId, Column, Scrollback, ViewTop};
use flux_math::RowsUp;
use flux_paneframe::{PaneFrame, Picking, Selecting};
use flux_screenbuffer::{Screen, ScreenBuffer};

use crate::frame::{Under, alternate_frame};
use crate::input_box::Laid;
use crate::picked;
use crate::selected::Selected;
use crate::shown::Shown;

// Which of all a pane's `Output` keeps the pane shows, and what is
// picked out of that. The view is at rest, where it follows what the
// program writes, or scrolled to a place above that, where it stays
// while the program writes on: the place is a line's, so what is in
// view does not move.
//
// Each of the three is a place among the lines kept, so whoever
// moves one has made the lines first, and each is looked at again
// after every change to the screen (`Output`, which owns this and
// does both).
#[derive(Debug, Default)]
pub(crate) struct View {
    // Where the view's top is while it is scrolled, and none at
    // rest. It is a place among the main screen's lines, and is
    // kept behind the alternate screen, which has nothing to
    // scroll through.
    scrolled: Option<ViewTop>,
    selected: Option<Selected>,
    // The block a person picked out, while it is there (`picked.rs`).
    picked: Option<BlockId>,
}

// What a view is of: the screen, the lines kept of what left it, and
// how the pane is laid out, as they are now.
pub(crate) struct Of<'a> {
    pub(crate) screen: &'a ScreenBuffer,
    pub(crate) scrollback: &'a Scrollback,
    pub(crate) laid: Laid,
}

impl Of<'_> {
    fn under(&self) -> Under {
        Under::of(self.screen, self.laid.clone())
    }

    // All there is to select in: of the alternate screen its rows, which are
    // lines from the first of them on.
    fn in_the_column<R>(&self, ask: impl FnOnce(&Column<'_>) -> R) -> R {
        match self.screen.in_front() {
            Screen::Main => {
                let under = self.under();
                ask(&under.column(self.scrollback))
            }
            Screen::Alternate => {
                let rows = self.screen.rows();
                ask(&Scrollback::new(0).column(&rows, self.screen.size().columns))
            }
        }
    }

    // Asked of the blocks, which are the main screen's: behind the
    // alternate one its rows are out of reach, and none is read.
    pub(crate) fn of_a_block<R>(&self, ask: impl FnOnce(&Column<'_>) -> Option<R>) -> Option<R> {
        (self.screen.in_front() == Screen::Main)
            .then(|| self.in_the_column(ask))
            .flatten()
    }
}

impl View {
    // Whether the pane shows the rest alone, with nothing picked out
    // of it: no place among the lines kept is held here.
    pub(crate) const fn holds_no_place(&self) -> bool {
        self.scrolled.is_none() && self.selected.is_none() && self.picked.is_none()
    }

    // The view goes `by` rows, up through the lines kept where
    // that is more than none. It stops at the oldest row there is,
    // and going down it comes to rest where the rest is reached.
    // True when the view moved. On the alternate screen there is
    // nothing to scroll through, and nothing moves.
    pub(crate) fn scroll(&mut self, of: &Of<'_>, by: RowsUp) -> bool {
        if of.screen.in_front() == Screen::Alternate {
            return false;
        }
        let was = self.scrolled;
        let under = of.under();
        let column = under.column(of.scrollback);
        if let Some(to) = column.moved(was.unwrap_or_else(|| under.rest(&column)), by) {
            self.scrolled = under.scrolled_to(&column, to);
        }
        self.scrolled != was
    }

    // The view is put back at rest, whichever screen is in front.
    // True where it was not.
    pub(crate) const fn rest(&mut self) -> bool {
        self.scrolled.take().is_some()
    }

    // What a pane shows. The alternate screen is the frame, and has no
    // strips. On the main one it is the view, at rest or scrolled
    // (`frame.rs`).
    pub(crate) fn frame(&self, of: &Of<'_>) -> PaneFrame {
        let picked = self.picked.filter(|_| of.screen.in_front() == Screen::Main);
        self.shown(of).frame.with_picked(picked)
    }

    // True where the pane shows another block picked, or its view moved to
    // show the one picked. Behind the alternate screen there is none to pick.
    pub(crate) fn pick(&mut self, of: &Of<'_>, what: Picking) -> bool {
        if of.screen.in_front() == Screen::Alternate {
            return false;
        }
        let was = (self.picked, self.scrolled);
        let under = of.under();
        let column = under.column(of.scrollback);
        let now = picked::after(&column, self.picked, what);
        let top = now
            .shows
            .and_then(|block| picked::top_to_show(&self.frame(of), &column, block));
        if let Some(top) = top {
            self.scrolled = under.scrolled_to(&column, top);
        }
        // A step down past the newest is the way back to the prompt.
        if what == Picking::Beside(Beside::Below) && now.picked.is_none() {
            self.scrolled = None;
        }
        self.picked = now.picked;
        (self.picked, self.scrolled) != was
    }

    fn shown(&self, of: &Of<'_>) -> Shown {
        let in_front = of.screen.in_front();
        let selected = self.selected.as_ref();
        let selected = selected.filter(|selected| selected.screen() == in_front);
        let taken = selected.and_then(Selected::range);
        match (in_front, self.scrolled) {
            (Screen::Main, Some(top)) => {
                let under = of.under();
                under.scrolled_frame(&under.column(of.scrollback), top, taken)
            }
            (Screen::Main, None) => {
                Under::frame_at_rest(of.screen, of.laid.clone(), of.scrollback, taken)
            }
            (Screen::Alternate, _) => alternate_frame(of.screen, taken),
        }
    }

    // True where the pane shows another selection.
    pub(crate) fn select(&mut self, of: &Of<'_>, what: Selecting) -> bool {
        let shown = self.shown(of);
        let place = |spot| shown.place_at(spot);
        let was = self.selected.take();
        let range = |selected: Option<&Selected>| selected.and_then(Selected::range).cloned();
        let before = range(was.as_ref());
        let in_front = of.screen.in_front();
        self.selected = of.in_the_column(|column| Selected::by(was, what, place, in_front, column));
        range(self.selected.as_ref()) != before
    }

    // None where nothing is.
    pub(crate) fn selected_text(&self, of: &Of<'_>) -> Option<String> {
        let selected = self.selected.as_ref()?;
        if selected.screen() != of.screen.in_front() {
            return None;
        }
        let range = selected.range()?;
        let text = of.in_the_column(|column| column.text(range));
        Some(text).filter(|text| !text.is_empty())
    }

    // After a change to the screen: each is still a place that is
    // there, or is let go.
    pub(crate) fn hold(&mut self, of: &Of<'_>) {
        self.hold_the_view(of);
        self.hold_the_selection(of);
        self.hold_the_pick(of);
    }

    // A view scrolled stays where it is while its place is above
    // the rest, and is at rest once it is not: the screen was made
    // taller, or its program erased what was under the view. It is
    // not looked at behind the alternate screen: the main screen's
    // rows are out of reach there, and the view is as it was once
    // that screen is back.
    fn hold_the_view(&mut self, of: &Of<'_>) {
        let Some(top) = self.scrolled else {
            return;
        };
        if of.screen.in_front() == Screen::Alternate {
            return;
        }
        let under = of.under();
        self.scrolled = under.scrolled_to(&under.column(of.scrollback), top);
    }

    // One on the main screen is as it was behind the other. One on that goes
    // with it.
    fn hold_the_selection(&mut self, of: &Of<'_>) {
        let in_front = of.screen.in_front();
        let Some(mut selected) = self.selected.take() else {
            return;
        };
        let stays = if selected.screen() == in_front {
            of.in_the_column(|column| selected.stays(column))
        } else {
            in_front == Screen::Alternate
        };
        if stays {
            self.selected = Some(selected);
        }
    }

    // One whose block has gone, past the budget or wiped, is none. Behind
    // the alternate screen it is as it was.
    fn hold_the_pick(&mut self, of: &Of<'_>) {
        let Some(picked) = self.picked else {
            return;
        };
        if of.of_a_block(|column| column.top_of(picked)).is_none()
            && of.screen.in_front() == Screen::Main
        {
            self.picked = None;
        }
    }
}
