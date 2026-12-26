use std::mem;

use flux_drawlist::Icon;
use flux_input::{Composing, KeyInput, Modifiers};
use flux_math::Rect;
use flux_paneframe::By;

use crate::hit::Hit;
use crate::line_edit::{Answer, Holds, LineEdit};
use crate::view::Context;

mod draw;

// One line to type in, and one object: it holds what was typed, where
// the caret is and whether the keys go to it; it takes the keys; and
// it draws itself (`draw.rs`). Whoever owns it gives it its keys and
// its place. The editing is `line_edit.rs`'s.
#[derive(Clone, Debug, PartialEq)]
pub struct TextField {
    // Before its words, where it has one.
    icon: Option<Icon>,
    placeholder: &'static str,
    // What a point on it is: each field is a place of its own.
    hit: Hit,
    line: LineEdit,
    // Whether the keys go to it: only then does it take one, or draw
    // its caret.
    focused: bool,
}

impl TextField {
    #[must_use]
    pub const fn new(icon: Icon, placeholder: &'static str, hit: Hit) -> Self {
        Self::with(Some(icon), placeholder, hit)
    }

    // Words alone, from its left edge.
    #[must_use]
    pub const fn bare(placeholder: &'static str, hit: Hit) -> Self {
        Self::with(None, placeholder, hit)
    }

    const fn with(icon: Option<Icon>, placeholder: &'static str, hit: Hit) -> Self {
        Self {
            icon,
            placeholder,
            hit,
            line: LineEdit::new(Holds::OneLine),
            focused: false,
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        self.line.typed().text()
    }

    #[must_use]
    pub const fn focused(&self) -> bool {
        self.focused
    }

    // The keys come to it. True when they were not here already.
    pub const fn focus(&mut self) -> bool {
        !mem::replace(&mut self.focused, true)
    }

    // The keys leave it, and what was typed stays; what was being
    // composed does not. True when they were here.
    pub fn blur(&mut self) -> bool {
        let _dropped = self.line.stop_composing();
        mem::replace(&mut self.focused, false)
    }

    // Text an input method is putting together. A field without the keys
    // takes none. True when what is shown changed.
    pub fn compose(&mut self, composing: &Composing) -> bool {
        self.focused && self.line.compose(composing)
    }

    pub fn composed(&mut self, text: &str) -> bool {
        self.focused && self.line.composed(text)
    }

    // What is pasted goes in at the caret as text an input method
    // made does: less what one line cannot hold, so the lines of a
    // paste are joined, and with what was being composed ended. A
    // field without the keys takes none. True when what is shown
    // changed.
    pub fn paste(&mut self, text: &str) -> bool {
        self.composed(text)
    }

    // What the system is to keep an input method's list clear of:
    // the text being composed, or the caret where there is none.
    // None without the keys.
    #[must_use]
    pub fn caret_area(&self, bounds: Rect, context: Context<'_>) -> Option<Rect> {
        self.focused
            .then(|| draw::caret_area(self, bounds, context))
    }

    // A field without the keys takes none.
    pub fn key(&mut self, key: &KeyInput, modifiers: Modifiers) -> Answer {
        if self.focused {
            self.line.key(key, modifiers)
        } else {
            Answer::Nothing
        }
    }

    // Each is true when what is shown changed.
    pub fn undo(&mut self) -> bool {
        self.focused && self.line.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.focused && self.line.redo()
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.line.typed().selected_text().filter(|_| self.focused)
    }

    pub fn cut(&mut self) -> Option<String> {
        if self.focused {
            self.line.typed_mut().cut()
        } else {
            None
        }
    }

    // At the caret, less what one line cannot hold. True when any of
    // it went in.
    pub fn insert(&mut self, typed: &str) -> bool {
        self.line.insert(typed)
    }

    pub fn backspace(&mut self) {
        self.line.typed_mut().backspace();
    }

    pub fn delete_forward(&mut self) {
        self.line.typed_mut().delete_forward();
    }

    pub fn move_left(&mut self) {
        self.line.typed_mut().move_left();
    }

    pub fn move_right(&mut self) {
        self.line.typed_mut().move_right();
    }

    pub fn home(&mut self) {
        self.line.typed_mut().home();
    }

    pub fn end(&mut self) {
        self.line.typed_mut().end();
    }

    // All of it, to be typed over.
    pub fn select_all(&mut self) {
        let end = self.text().len();
        let _selected = self.line.typed_mut().select(0, end, By::Character);
    }

    pub fn clear(&mut self) {
        self.line.typed_mut().clear();
    }
}
