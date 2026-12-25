use std::ops::Range;

use flux_paneframe::By;

use super::selecting::unit_at;
use super::undo::{Kind, Undo, Was};

// The text of a line being typed, with its caret, what is selected of it and
// what it was before: every way there is to edit it, whatever it may hold.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Typed {
    text: String,
    // In bytes, and always at the start of a character.
    caret: usize,
    // Where a selection began, while there is one: the caret is its end.
    anchor: Option<usize>,
    undo: Undo,
}

impl Typed {
    pub(super) const fn nothing() -> Self {
        Self {
            text: String::new(),
            caret: 0,
            anchor: None,
            undo: Undo::none(),
        }
    }

    pub(super) fn of(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            caret: text.len(),
            ..Self::nothing()
        }
    }

    // What is shown of it, with none of what it was before.
    pub(super) fn as_shown(&self) -> Self {
        Self {
            text: self.text.clone(),
            undo: Undo::none(),
            ..*self
        }
    }

    pub(super) fn is_shown_as(&self, other: &Self) -> bool {
        self.caret == other.caret && self.anchor == other.anchor && self.text == other.text
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn before_caret(&self) -> &str {
        self.at_caret().0
    }

    pub(crate) fn after_caret(&self) -> &str {
        self.at_caret().1
    }

    // The one way its text is edited: other text in the place of a part, and
    // the caret after that. True where there was any of either.
    pub(super) fn change(&mut self, kind: Kind, over: Range<usize>, by: &str) -> bool {
        if over.is_empty() && by.is_empty() {
            return false;
        }
        self.undo.record(kind, &self.text, self.caret);
        self.caret = over.start + by.len();
        self.anchor = None;
        self.text.replace_range(over, by);
        true
    }

    // In the place of what is selected, where anything is.
    pub(super) fn insert(&mut self, text: &str) -> bool {
        self.settle();
        match self.selection() {
            Some(range) => self.change(Kind::Whole, range, text),
            None => self.change(Kind::typed(text), self.caret..self.caret, text),
        }
    }

    // The caret stays on its character. It is no edit to go back over.
    pub(super) fn put_in_front(&mut self, text: &str) {
        self.settle();
        self.text.insert_str(0, text);
        self.caret += text.len();
        self.anchor = self.anchor.map(|anchor| anchor + text.len());
        self.undo.put_in_front(text);
    }

    // Each edit is true where the text is another. Each takes what is selected,
    // where anything is.
    pub(crate) fn backspace(&mut self) -> bool {
        self.settle();
        self.delete(Kind::Backward, self.one_back()..self.caret)
    }

    pub(crate) fn delete_forward(&mut self) -> bool {
        self.settle();
        self.delete(Kind::Forward, self.caret..self.one_on())
    }

    // At its line's end it is the end that goes, and the next line joins it.
    pub(super) fn delete_to_end(&mut self) -> bool {
        self.settle();
        let end = self.line_end();
        if end == self.caret {
            self.delete_forward()
        } else {
            self.delete(Kind::Whole, self.caret..end)
        }
    }

    pub(super) fn delete_to_start(&mut self) -> bool {
        self.settle();
        self.delete(Kind::Whole, self.line_start()..self.caret)
    }

    // Back over the blanks before the caret and the word before those, a
    // word being all between two blanks.
    pub(super) fn delete_word(&mut self) -> bool {
        self.settle();
        let word = self.before_caret().trim_end();
        let start = word
            .char_indices()
            .rfind(|(_, character)| character.is_whitespace())
            .map_or(0, |(at, blank)| at + blank.len_utf8());
        self.delete(Kind::Whole, start..self.caret)
    }

    fn delete(&mut self, kind: Kind, range: Range<usize>) -> bool {
        self.delete_the_selection() || self.change(kind, range, "")
    }

    pub(crate) fn move_left(&mut self) -> bool {
        self.goes(self.one_back(), false)
    }

    pub(crate) fn move_right(&mut self) -> bool {
        self.goes(self.one_on(), false)
    }

    pub(crate) fn home(&mut self) -> bool {
        self.goes(self.line_start(), false)
    }

    pub(crate) fn end(&mut self) -> bool {
        self.goes(self.line_end(), false)
    }

    pub(super) fn one_back(&self) -> usize {
        let before = self.before_caret();
        let last = before.chars().next_back();
        before.len() - last.map_or(0, char::len_utf8)
    }

    pub(super) fn one_on(&self) -> usize {
        let next = self.after_caret().chars().next();
        self.before_caret().len() + next.map_or(0, char::len_utf8)
    }

    pub(super) fn line_start(&self) -> usize {
        self.before_caret().rfind('\n').map_or(0, |end| end + 1)
    }

    pub(super) fn line_end(&self) -> usize {
        let to_the_end = self.after_caret().find('\n');
        to_the_end.map_or(self.text.len(), |ahead| self.caret + ahead)
    }

    pub(crate) fn clear(&mut self) -> bool {
        self.change(Kind::Whole, 0..self.text.len(), "")
    }

    // What is selected is from where it began to the caret, whichever is first.
    // An edit takes its place, and a move of the caret without Shift ends it.
    pub(crate) fn selection(&self) -> Option<Range<usize>> {
        let anchor = self.anchor?;
        let (start, end) = (anchor.min(self.caret), anchor.max(self.caret));
        (start < end).then_some(start..end)
    }

    // Where a press with Shift selects from.
    pub(crate) fn began(&self) -> usize {
        self.anchor.unwrap_or(self.caret)
    }

    pub(crate) fn selected_text(&self) -> Option<&str> {
        self.text.get(self.selection()?)
    }

    // What was selected, which is then gone from it.
    pub(crate) fn cut(&mut self) -> Option<String> {
        let text = self.selected_text()?.to_owned();
        self.delete_the_selection().then_some(text)
    }

    pub(super) fn delete_the_selection(&mut self) -> bool {
        self.selection()
            .is_some_and(|range| self.change(Kind::Whole, range, ""))
    }

    // True when any was.
    pub(crate) fn deselect(&mut self) -> bool {
        let was = self.selection().is_some();
        self.anchor = None;
        was
    }

    // From one byte of it to another, and all of the word or the line that
    // each is in. True when what is shown changed.
    pub(crate) fn select(&mut self, from: usize, to: usize, by: By) -> bool {
        let before = (self.selection(), self.caret);
        let (began, now) = (unit_at(&self.text, from, by), unit_at(&self.text, to, by));
        let (anchor, caret) = if to < from {
            (began.end, now.start)
        } else {
            (began.start, now.end)
        };
        self.anchor = Some(anchor);
        self.caret = caret;
        self.undo.end_the_edit();
        (self.selection(), self.caret) != before
    }

    // The caret goes to a byte, and what is selected with it where `extends`.
    pub(crate) fn goes(&mut self, to: usize, extends: bool) -> bool {
        let before = (self.selection(), self.caret);
        self.anchor = extends.then(|| self.anchor.unwrap_or(self.caret));
        self.caret = to;
        self.undo.end_the_edit();
        (self.selection(), self.caret) != before
    }

    // True where there was anything to go to.
    pub(super) fn undo(&mut self) -> bool {
        let was = self.undo.undo(|| Was::of(&self.text, self.caret));
        self.is_again(was)
    }

    pub(super) fn redo(&mut self) -> bool {
        let was = self.undo.redo(|| Was::of(&self.text, self.caret));
        self.is_again(was)
    }

    fn is_again(&mut self, was: Option<Was>) -> bool {
        let Some(Was { text, caret }) = was else {
            return false;
        };
        self.text = text;
        self.caret = caret;
        self.anchor = None;
        true
    }

    // The caret is always at the start of a character. Were it not (a
    // bug in this file), the end of the line is used, so no edit can
    // cut a character in two.
    fn at_caret(&self) -> (&str, &str) {
        self.text.split_at_checked(self.caret).unwrap_or_else(|| {
            log::error!(
                "the caret is at byte {} of a {}-byte line, which is not the start of a character; the end of the line is used",
                self.caret,
                self.text.len()
            );
            (self.text.as_str(), "")
        })
    }

    fn settle(&mut self) {
        self.caret = self.before_caret().len();
    }
}
