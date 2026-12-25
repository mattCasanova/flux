use std::borrow::Cow;
use std::ops::Range;

use flux_cells::Cell;
use flux_history::History;
use flux_input::{Composing, Key, KeyInput, Modifiers, NamedKey, Press};
use flux_math::{GridSize, PaneHeights, RowsTall};
use flux_paneframe::By;

use crate::constants::{CTRL_C, CTRL_D, CTRL_L, MOST_BOX_ROWS, PROMPT_COLUMNS};
use crate::line_edit::{Answer, Holds, LineEdit, control_letter};

mod beside;
mod draw;
mod laid;
mod walk;
mod wrapped;

pub use beside::{Ink, Painted};
pub use draw::input_box_height;
pub(crate) use draw::{BoxView, points_tall};
use laid::{Kept, Laid, OnARow};
use walk::Walk;

// Which cells a line of text takes in a terminal, with no control character
// in it. The terminal's own to say, so a line stands in the box as it will
// in the column once it has run.
pub type CellsOf = fn(&str) -> Vec<Cell>;

// The box a command for the shell is typed in, of one line or several, at a
// pane's foot, and one object: it holds the text and the caret, takes the
// keys and draws itself (`draw.rs`). Whether they are its to take is whose it
// is to say, as that turns on the shell; and so are its pane's columns, of
// which it is wrapped at those its mark leaves (`wrapped.rs`).
#[derive(Clone, Debug)]
pub struct InputBox {
    line: LineEdit,
    // The column that Up and Down keep to over shorter rows, from the first of
    // them to the next other key.
    column: Option<usize>,
    // The first byte in view, where its rows are more than it shows: it is
    // another only where the caret would else be out of view.
    top: usize,
    // As it was last fitted.
    kept: Option<Kept>,
    // While its text is one of the commands run before.
    walk: Option<Walk>,
    cells_of: CellsOf,
}

// Those its mark takes of a pane's: none in one too narrow for it and text.
const fn columns_before_the_text(columns: u16) -> u16 {
    if columns < PROMPT_COLUMNS + GridSize::LEAST_COLUMNS {
        0
    } else {
        PROMPT_COLUMNS
    }
}

// What a key did at the box, for whoever has the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxKey {
    // The text, or where its caret is, is another.
    Edited,
    Nothing,
    // Up, which starts a walk back through the history: whoever has that is
    // to see whether there is more of it. The text is another but where there
    // was nothing to go back to.
    WalkBegins { is_edited: bool },
    // The text is to be run, all of it.
    Submit,
    // Tab: the word at the caret is to be completed, by whoever can look up
    // what to, and put in with `replace`.
    Completes,
    // The key is the shell's: an interrupt, which empties the box too, an end
    // of input where the box is empty, or a clear of the screen. By the one
    // byte a terminal sends for it.
    ToTheShell(u8),
}

// What became of a paste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxPaste {
    Edited,
    Nothing,
    // There is no room for all of it, and none went in.
    TooLong,
}

impl InputBox {
    #[must_use]
    pub const fn new(cells_of: CellsOf) -> Self {
        Self {
            line: LineEdit::new(Holds::Lines),
            column: None,
            top: 0,
            kept: None,
            walk: None,
            cells_of,
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        self.line.typed().text()
    }

    // In bytes of the text, at the start of a character.
    #[must_use]
    pub fn caret(&self) -> usize {
        self.line.typed().before_caret().len()
    }

    // Wrapped for a pane of this size, and its view of itself moved where the
    // caret would be out of it: asked after each change of the box or the pane,
    // and quick where there was none. It says how much taller than for one row
    // the pane's foot is to be: a row for each of its own, up to the most there
    // are or half the pane.
    pub fn fit(&mut self, size: GridSize, heights: PaneHeights) -> RowsTall {
        let half = size.room(heights.over).half();
        let most = half.less(heights.input_box).whole_rows();
        let columns = size.columns - columns_before_the_text(size.columns);
        let kept = match self.kept.take() {
            Some(kept) if kept.is_of(&self.line, columns) => kept,
            _ => Kept::of(&self.line, columns, self.cells_of),
        };
        let more = kept.wrapped.rows.len().saturating_sub(1);
        let grows = more.min(most).min(MOST_BOX_ROWS - 1);
        self.top = kept.top_byte(self.top, grows + 1);
        self.kept = Some(kept);
        RowsTall::of_rows(grows)
    }

    // In a pane of so many columns. A place in it is one of the text's own.
    fn kept(&self, columns: u16) -> Cow<'_, Kept> {
        let columns = columns - columns_before_the_text(columns);
        match &self.kept {
            Some(kept) if kept.is_of(&self.line, columns) => Cow::Borrowed(kept),
            _ => Cow::Owned(Kept::of(&self.line, columns, self.cells_of)),
        }
    }

    fn laid(&self, columns: u16, count: usize) -> Laid {
        self.kept(columns).laid(self.top, count)
    }

    fn byte_at(&self, at: (u16, u16), columns: u16, count: usize) -> usize {
        self.kept(columns).byte_at(at, self.top, count)
    }

    // Where in view each part painted is, on each row it is on. None while a
    // text is being composed, as the places are then another text's.
    fn painted(&self, parts: &[Painted], columns: u16, count: usize) -> Vec<OnARow> {
        if self.line.composing().is_some() {
            return Vec::new();
        }
        self.kept(columns).painted(parts, self.top, count)
    }

    // Whether anything may be offered after its text: a command being typed,
    // with the caret at its end.
    #[must_use]
    pub fn may_be_offered(&self) -> bool {
        self.walk.is_none()
            && self.line.composing().is_none()
            && self.line.typed().selection().is_none()
            && !self.text().is_empty()
            && self.caret() == self.text().len()
    }

    // Whether the box can hold what is offered, and it goes on from a whole
    // character: an accent that combines is of the last one typed.
    #[must_use]
    pub fn takes(&self, offered: &str) -> bool {
        let first: String = offered.chars().take(1).collect();
        let is_a_line_end = matches!(&*first, "\n" | "\t");
        Holds::Lines.takes(offered) && (is_a_line_end || !(self.cells_of)(&first).is_empty())
    }

    // At its end, as one edit. True when what is shown changed.
    pub fn take_offered(&mut self, offered: &str) -> bool {
        let end = self.text().len();
        self.replace(end..end, offered)
    }

    fn place_in_view(&self, at: usize, columns: u16, count: usize) -> (u16, u16) {
        self.kept(columns).place_in_view(at, self.top, count)
    }

    // The history is every pane's, and lent with the key.
    pub fn key(
        &mut self,
        key: &KeyInput,
        held: Modifiers,
        history: &History,
        columns: u16,
    ) -> BoxKey {
        if key.press != Press::Pressed {
            return BoxKey::Nothing;
        }
        let column = self.column.take();
        let none = Modifiers::default();
        let is_alone = self.line.composing().is_none() && held == none;
        let selects = self.line.composing().is_none()
            && held
                == Modifiers {
                    shift: true,
                    ..none
                };
        match key.logical {
            Key::Named(NamedKey::ArrowUp) if is_alone || selects => {
                if self.goes_to_a_row(|row| row.checked_sub(1), column, columns, selects) {
                    BoxKey::Edited
                } else if selects {
                    self.selects_to(0)
                } else {
                    walk::back(self, history)
                }
            }
            Key::Named(NamedKey::ArrowDown) if is_alone || selects => {
                if self.goes_to_a_row(|row| row.checked_add(1), column, columns, selects) {
                    BoxKey::Edited
                } else if selects {
                    self.selects_to(self.text().len())
                } else {
                    walk::forward(self, history)
                }
            }
            // Held since it did something else: closed a menu, or put a name in.
            Key::Named(NamedKey::Escape | NamedKey::Tab) if key.repeat => BoxKey::Nothing,
            Key::Named(NamedKey::Escape) if is_alone => {
                if walk::leave(self) || self.line.typed_mut().deselect() {
                    BoxKey::Edited
                } else {
                    BoxKey::Nothing
                }
            }
            Key::Named(NamedKey::Tab) if is_alone => BoxKey::Completes,
            _ => self.key_in_the_text(key, held),
        }
    }

    #[must_use]
    pub const fn is_walking(&self) -> bool {
        self.walk.is_some()
    }

    #[must_use]
    pub const fn is_composing(&self) -> bool {
        self.line.composing().is_some()
    }

    // The place in the history of the command in it, in a walk.
    #[must_use]
    pub fn stood_on(&self) -> Option<usize> {
        self.walk.as_ref()?.place
    }

    // Whether it can hold a command as it is.
    #[must_use]
    pub fn holds(command: &str) -> bool {
        walk::is_held(command)
    }

    // For whoever shows the history as a list and moves through it there. A
    // walk begins with it where none is under way; with no place the text is no
    // command, and shows what nothing was found for.
    pub fn stand_on(&mut self, place: Option<usize>, text: &str) -> bool {
        self.column = None;
        walk::stand_on(self, place, text)
    }

    // Each ends the walk: with the command stood on in the place of what was
    // being typed, or with that as it was. False where there is none.
    pub fn keep_what_is_stood_on(&mut self) -> bool {
        self.column = None;
        walk::keep(self)
    }

    pub fn leave_the_walk(&mut self) -> bool {
        self.column = None;
        walk::leave(self)
    }

    fn selects_to(&mut self, end: usize) -> BoxKey {
        if self.line.typed_mut().goes(end, true) {
            BoxKey::Edited
        } else {
            BoxKey::Nothing
        }
    }

    // To the caret's column there, or the last before it. False where there is
    // no such row.
    fn goes_to_a_row(
        &mut self,
        to: impl FnOnce(usize) -> Option<usize>,
        column: Option<usize>,
        columns: u16,
        selects: bool,
    ) -> bool {
        let caret = self.line.typed().before_caret().len();
        let kept = self.kept(columns);
        let wrapped = &kept.wrapped;
        let Some(from) = wrapped.place_of(caret) else {
            return false;
        };
        let column = column.unwrap_or(from.column);
        let there = to(from.row).and_then(|row| wrapped.nearest(row, column));
        drop(kept);
        let Some(place) = there else {
            return false;
        };
        self.column = Some(column);
        self.line.typed_mut().goes(place.at, selects)
    }

    // Enter alone submits, and with Shift, whatever else is held, it is a
    // line's end, as in the old Flux. The text is a person's own once they
    // edit it, wherever it came from.
    fn key_in_the_text(&mut self, key: &KeyInput, held: Modifiers) -> BoxKey {
        let is_composing = self.line.composing().is_some();
        let did = match control_letter(key, held).filter(|_| !is_composing) {
            Some('c') => {
                self.clear();
                return BoxKey::ToTheShell(CTRL_C);
            }
            Some('d') if self.text().is_empty() => return BoxKey::ToTheShell(CTRL_D),
            Some('d') if self.line.typed_mut().delete_forward() => Answer::Edited,
            Some('d') => Answer::Nothing,
            Some('l') => return BoxKey::ToTheShell(CTRL_L),
            _ => self.line.key(key, held),
        };
        match did {
            Answer::Enter if held.shift && !self.line.insert("\n") => BoxKey::Nothing,
            Answer::Enter if held.shift => {
                self.walk = None;
                BoxKey::Edited
            }
            Answer::Edited => {
                self.walk = None;
                BoxKey::Edited
            }
            Answer::Moved => BoxKey::Edited,
            // Nor does an Enter that is held run a line: it was pressed for
            // something else.
            Answer::Enter if held == Modifiers::default() && !key.repeat => {
                self.walk = None;
                BoxKey::Submit
            }
            Answer::Enter | Answer::Escape | Answer::Nothing => BoxKey::Nothing,
        }
    }

    pub fn compose(&mut self, composing: &Composing) -> bool {
        self.line.compose(composing)
    }

    pub fn composed(&mut self, text: &str) -> bool {
        self.column = None;
        let ended = self.line.stop_composing();
        let is_edited = self.line.insert(text);
        if is_edited {
            self.walk = None;
        }
        is_edited || ended
    }

    // The keys are no longer its: text half made is dropped.
    pub fn stop_composing(&mut self) -> bool {
        self.line.stop_composing()
    }

    // Other text in the place of a part of its own, in bytes, as one edit, with
    // the caret after it. True when what is shown changed.
    pub fn replace(&mut self, over: Range<usize>, by: &str) -> bool {
        self.column = None;
        let ended = self.line.stop_composing();
        let did = self.line.replace(over, by);
        if did == Answer::Edited {
            self.walk = None;
        }
        did != Answer::Nothing || ended
    }

    // At the caret, with its line ends as Shift+Enter's. All of it, or, where
    // that would be more than the box is typed full with, none.
    pub fn paste(&mut self, text: &str) -> BoxPaste {
        let lines = text.replace("\r\n", "\n").replace('\r', "\n");
        if self.line.is_too_full_for(&lines) {
            BoxPaste::TooLong
        } else if self.composed(&lines) {
            BoxPaste::Edited
        } else {
            BoxPaste::Nothing
        }
    }

    // What was typed before there was a box to type in: before what is being
    // typed, which a walk through the history has put away. It is a line's most
    // at most, and the two may be more: nothing of either is lost for that. All
    // of it runs, and keys only take from it until it is under the most. True
    // when what is shown changed.
    pub fn put_in_front(&mut self, text: &str) -> bool {
        match &mut self.walk {
            Some(walk) => {
                walk.put_in_front(text);
                false
            }
            None => self.line.put_in_front(text),
        }
    }

    // What was in it can be had again (`undo`).
    pub fn clear(&mut self) {
        self.line.typed_mut().clear();
        self.walk = None;
    }

    // Its text is the shell's now: nothing of it is left to go back to.
    pub fn is_taken(&mut self) {
        self.line = LineEdit::new(Holds::Lines);
        self.walk = None;
    }

    // Each is true when what is shown changed. A walk is undone to what was
    // being typed, and a command walked to has nothing to go forward to: the
    // walk goes on, as ending it there would lose what was being typed.
    pub fn undo(&mut self) -> bool {
        self.leave_the_walk() || self.line.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.walk.is_none() && self.line.redo()
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.line.typed().selected_text()
    }

    // The byte a press with Shift selects from.
    #[must_use]
    pub fn began(&self) -> usize {
        self.line.typed().began()
    }

    pub fn cut(&mut self) -> Option<String> {
        let cut = self.line.typed_mut().cut();
        if cut.is_some() {
            self.walk = None;
        }
        cut
    }

    pub fn deselect(&mut self) -> bool {
        self.line.typed_mut().deselect()
    }

    // From one byte of its text to another, by a pointer. What is being
    // composed is dropped, as its place is not the text's.
    pub fn select(&mut self, from: usize, to: usize, by: By) -> bool {
        self.column = None;
        let ended = self.line.stop_composing();
        self.line.typed_mut().select(from, to, by) || ended
    }
}
