use crate::constants::MOST_UNDONE;

// What was in a line before each edit of it, to go back to and forward again.
// A word typed with the blanks after it is one edit, a run of deletes is one,
// and all else is each its own: the old Flux's rule.
#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Undo {
    back: Vec<Was>,
    forward: Vec<Was>,
    // What the edit that is under way is, for the next to be of it or not.
    open: Option<Kind>,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Was {
    pub(super) text: String,
    pub(super) caret: usize,
}

impl Was {
    pub(super) fn of(text: &str, caret: usize) -> Self {
        Self {
            text: text.to_owned(),
            caret,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    OfAWord,
    Blank,
    Backward,
    Forward,
    Whole,
}

impl Kind {
    pub(super) fn typed(text: &str) -> Self {
        let mut characters = text.chars();
        match (characters.next(), characters.next()) {
            (Some(blank), None) if blank.is_whitespace() => Self::Blank,
            (Some(_), None) => Self::OfAWord,
            _ => Self::Whole,
        }
    }

    const fn goes_on_from(self, before: Self) -> bool {
        matches!(
            (before, self),
            (Self::OfAWord, Self::OfAWord | Self::Blank)
                | (Self::Blank, Self::Blank)
                | (Self::Backward, Self::Backward)
                | (Self::Forward, Self::Forward)
        )
    }
}

impl Undo {
    pub(super) const fn none() -> Self {
        Self {
            back: Vec::new(),
            forward: Vec::new(),
            open: None,
        }
    }

    // As an edit is about to be made.
    pub(super) fn record(&mut self, kind: Kind, text: &str, caret: usize) {
        self.forward.clear();
        if !self.open.is_some_and(|before| kind.goes_on_from(before)) {
            if self.back.len() >= MOST_UNDONE {
                self.back.remove(0);
            }
            self.back.push(Was::of(text, caret));
        }
        self.open = Some(kind);
    }

    // The caret was put elsewhere.
    pub(super) const fn end_the_edit(&mut self) {
        self.open = None;
    }

    pub(super) fn undo(&mut self, now: impl FnOnce() -> Was) -> Option<Was> {
        let was = self.back.pop()?;
        self.forward.push(now());
        self.open = None;
        Some(was)
    }

    pub(super) fn redo(&mut self, now: impl FnOnce() -> Was) -> Option<Was> {
        let was = self.forward.pop()?;
        self.back.push(now());
        self.open = None;
        Some(was)
    }

    // What was typed before all of this is in front of each of them too, so
    // that no going back loses it.
    pub(super) fn put_in_front(&mut self, text: &str) {
        for was in self.back.iter_mut().chain(&mut self.forward) {
            was.text.insert_str(0, text);
            was.caret += text.len();
        }
    }
}
