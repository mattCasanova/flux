use std::ops::Range;

use flux_blocks::{Column, Place, Selection};
use flux_paneframe::{Selecting, Spot};
use flux_screenbuffer::Screen;

// What a person has selected of what a pane shows, held by where it is in
// what was written: so it stays on its text as more comes, as the view moves
// and at another width. It goes where its text goes: with its line, past the
// budget or wiped, and where a program writes something else in its place,
// which only rows on a screen can come to.
#[derive(Debug)]
pub(crate) struct Selected {
    selection: Selection,
    // Of the alternate screen it is a place among that screen's rows alone.
    screen: Screen,
    // None while it takes nothing, as after a press alone.
    taken: Option<Taken>,
}

#[derive(Debug)]
struct Taken {
    range: Range<Place>,
    on_screen: Option<OnScreen>,
}

// The part of it that was on the screen as it was selected.
struct OnScreen {
    from: Place,
    text: String,
}

// It is what a program printed.
impl std::fmt::Debug for OnScreen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("hidden")
    }
}

impl Selected {
    // None where there is none after it.
    pub(crate) fn by(
        was: Option<Self>,
        what: Selecting,
        place: impl Fn(Spot) -> Option<Place>,
        screen: Screen,
        column: &Column<'_>,
    ) -> Option<Self> {
        let selection = match what {
            Selecting::Begins { at, by } => Selection::begun(place(at)?, by),
            Selecting::GoesTo(spot) => {
                let was = was.filter(|was| was.screen == screen)?.selection;
                place(spot).map_or(was, |to| was.to(to))
            }
            Selecting::Ends => return None,
        };
        let range = column.selected(selection);
        Some(Self {
            selection,
            screen,
            taken: range.map(|range| Taken::of(range, column)),
        })
    }

    pub(crate) const fn screen(&self) -> Screen {
        self.screen
    }

    pub(crate) fn range(&self) -> Option<&Range<Place>> {
        self.taken.as_ref().map(|taken| &taken.range)
    }

    // Whether it is there still, looked at as the screen has changed.
    pub(crate) fn stays(&mut self, column: &Column<'_>) -> bool {
        let taken = self.taken.as_mut();
        taken.is_none_or(|taken| taken.stays(column))
    }
}

impl Taken {
    fn of(range: Range<Place>, column: &Column<'_>) -> Self {
        let from = range.start.max(column.first_not_kept());
        let on_screen = (from < range.end).then(|| OnScreen {
            from,
            text: column.text(&(from..range.end)),
        });
        Self { range, on_screen }
    }

    // A line that is kept is never another, so once all of it is, no text is
    // looked at again.
    fn stays(&mut self, column: &Column<'_>) -> bool {
        if !column.has(self.range.start) {
            return false;
        }
        let Some(OnScreen { from, text }) = &self.on_screen else {
            return true;
        };
        let is_the_same = column.text(&(*from..self.range.end)) == *text;
        if self.range.end <= column.first_not_kept() {
            self.on_screen = None;
        }
        is_the_same
    }
}
