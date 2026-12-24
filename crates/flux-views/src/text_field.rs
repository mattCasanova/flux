use flux_drawlist::Icon;
use flux_input::{Composing, Key, KeyInput, Modifiers, NamedKey, Press};
use flux_math::Rect;

use crate::constants::LINE_BREAKS;
use crate::hit::Hit;
use crate::view::Context;

mod composing;
mod draw;

use composing::Composition;

// One line to type in, and one object: it holds what was typed, where
// the caret is and whether the keys go to it; it takes the keys; and
// it draws itself (`draw.rs`). Whoever owns it gives it its keys and
// its place. The editing is the old Flux's line editing, less what
// only a shell's box needs (history, undo, completion). A character
// is a `char`, as it was there. What an input method is putting
// together is shown at the caret and is no part of the text
// (`composing.rs`): the old Flux had no input methods.
#[derive(Clone, Debug, PartialEq)]
pub struct TextField {
    icon: Icon,
    placeholder: &'static str,
    // What a point on it is: each field is a place of its own.
    hit: Hit,
    text: String,
    // In bytes, and always at the start of a character.
    caret: usize,
    // Whether the keys go to it: only then does it take one, or draw
    // its caret.
    focused: bool,
    composing: Composition,
}

// What a key did, for whoever owns the field to act on: only the owner
// knows what Enter means, or where the keys go after Escape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Edited,
    Enter,
    Escape,
    Nothing,
}

impl TextField {
    #[must_use]
    pub const fn new(icon: Icon, placeholder: &'static str, hit: Hit) -> Self {
        Self {
            icon,
            placeholder,
            hit,
            text: String::new(),
            caret: 0,
            focused: false,
            composing: Composition::none(),
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub const fn focused(&self) -> bool {
        self.focused
    }

    // The keys come to it. True when they were not here already.
    pub const fn focus(&mut self) -> bool {
        !std::mem::replace(&mut self.focused, true)
    }

    // The keys leave it, and what was typed stays; what was being
    // composed does not. True when they were here.
    pub fn blur(&mut self) -> bool {
        self.composing.end();
        std::mem::replace(&mut self.focused, false)
    }

    // Text an input method is putting together: shown at the caret
    // in place of any before it, and none of it typed. With no text
    // it ends. A field without the keys takes none. True when what is
    // shown changed.
    pub fn compose(&mut self, composing: &Composing) -> bool {
        self.focused && self.composing.set(composing)
    }

    // Text an input method made goes in as typed text does, and
    // nothing is being composed any more. True when what is shown
    // changed.
    pub fn composed(&mut self, text: &str) -> bool {
        if !self.focused {
            return false;
        }
        let ended = self.composing.end();
        self.insert(text) || ended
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

    fn before_caret(&self) -> &str {
        self.at_caret().0
    }

    fn after_caret(&self) -> &str {
        self.at_caret().1
    }

    // The old Flux's keys for a one-line field. Enter and Escape are
    // the owner's, with any modifiers. With Cmd or Ctrl held,
    // Backspace empties the field and no other key is the field's.
    // A held key repeats. A field without the keys takes none.
    pub fn key(&mut self, key: &KeyInput, modifiers: Modifiers) -> Answer {
        if !self.focused || key.press != Press::Pressed {
            return Answer::Nothing;
        }
        if self.composing.parts().is_some() {
            return self.key_while_composing(key);
        }
        let chord = modifiers.super_key || modifiers.control;
        let edit: fn(&mut Self) = match &key.logical {
            Key::Named(NamedKey::Enter) => return Answer::Enter,
            Key::Named(NamedKey::Escape) => return Answer::Escape,
            Key::Named(NamedKey::Backspace) if chord => Self::clear,
            Key::Character(_) | Key::Named(_) | Key::Dead(_) | Key::Unidentified if chord => {
                return Answer::Nothing;
            }
            Key::Named(NamedKey::Backspace) => Self::backspace,
            Key::Named(NamedKey::Delete) => Self::delete_forward,
            Key::Named(NamedKey::ArrowLeft) => Self::move_left,
            Key::Named(NamedKey::ArrowRight) => Self::move_right,
            Key::Named(NamedKey::Home) => Self::home,
            Key::Named(NamedKey::End) => Self::end,
            Key::Character(_) | Key::Named(_) | Key::Dead(_) | Key::Unidentified => {
                let typed = key.text.as_deref().is_some_and(|text| self.insert(text));
                return if typed {
                    Answer::Edited
                } else {
                    Answer::Nothing
                };
            }
        };
        let before = (self.text.len(), self.caret);
        edit(self);
        if before == (self.text.len(), self.caret) {
            Answer::Nothing
        } else {
            Answer::Edited
        }
    }

    // While an input method composes, the keys are its own, and
    // what it does with one comes as text composing or composed. A
    // key that comes all the same is one it left alone: a modifier's
    // own press, on a Mac, or a chord's key. None of those edits a
    // line with unfinished text at its caret. Escape is the one way
    // out the field gives: it drops what was being composed and
    // keeps the keys, as on a Mac, so a second Escape is the owner's.
    fn key_while_composing(&mut self, key: &KeyInput) -> Answer {
        if key.logical == Key::Named(NamedKey::Escape) && self.composing.end() {
            Answer::Edited
        } else {
            Answer::Nothing
        }
    }

    // At the caret, less what one line cannot hold. True when any of
    // it went in.
    pub fn insert(&mut self, typed: &str) -> bool {
        let kept: String = typed.chars().filter(|&c| fits_a_line(c)).collect();
        if kept.is_empty() {
            return false;
        }
        self.settle();
        self.text.insert_str(self.caret, &kept);
        self.caret += kept.len();
        true
    }

    pub fn backspace(&mut self) {
        self.settle();
        if let Some(last) = self.before_caret().chars().next_back() {
            let start = self.caret - last.len_utf8();
            self.text.replace_range(start..self.caret, "");
            self.caret = start;
        }
    }

    pub fn delete_forward(&mut self) {
        self.settle();
        if let Some(next) = self.at_caret().1.chars().next() {
            self.text
                .replace_range(self.caret..self.caret + next.len_utf8(), "");
        }
    }

    pub fn move_left(&mut self) {
        self.settle();
        if let Some(last) = self.before_caret().chars().next_back() {
            self.caret -= last.len_utf8();
        }
    }

    pub fn move_right(&mut self) {
        self.settle();
        if let Some(next) = self.at_caret().1.chars().next() {
            self.caret += next.len_utf8();
        }
    }

    pub const fn home(&mut self) {
        self.caret = 0;
    }

    pub const fn end(&mut self) {
        self.caret = self.text.len();
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.caret = 0;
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

fn fits_a_line(character: char) -> bool {
    !character.is_control() && !LINE_BREAKS.contains(&character)
}

#[cfg(test)]
mod tests {
    use flux_drawlist::Icon;
    use flux_input::{KeyInput, Modifiers, NamedKey};
    use flux_testlog::logged;
    use flux_testscene::{named, typed};

    use super::{Answer, TextField};
    use crate::hit::{Hit, SidebarHit};

    // With the keys, as a field must be to take one.
    fn field() -> TextField {
        let mut field = TextField::new(
            Icon::Search,
            "Search tabs...",
            Hit::Sidebar(SidebarHit::Search),
        );
        assert!(field.focus());
        field
    }

    const NONE: Modifiers = Modifiers {
        shift: false,
        control: false,
        alt: false,
        super_key: false,
    };
    const CMD: Modifiers = Modifiers {
        super_key: true,
        ..NONE
    };
    const CTRL: Modifiers = Modifiers {
        control: true,
        ..NONE
    };
    const SHIFT: Modifiers = Modifiers {
        shift: true,
        ..NONE
    };

    fn holding(text: &str) -> TextField {
        let mut edit = field();
        assert!(edit.insert(text));
        edit
    }

    // The text with a bar where the caret is.
    fn shown(edit: &TextField) -> String {
        format!("{}|{}", edit.before_caret(), edit.after_caret())
    }

    #[test]
    fn a_new_field_is_empty_with_its_caret_at_the_start_and_without_the_keys() {
        let new = TextField::new(Icon::Plus, "", Hit::Sidebar(SidebarHit::Search));
        assert_eq!(shown(&new), "|");
        assert!(!new.focused());
    }

    #[test]
    fn a_field_without_the_keys_takes_none() {
        let mut edit = holding("ab");
        assert!(edit.blur());
        for key in [
            typed("c"),
            named(NamedKey::Backspace),
            named(NamedKey::Escape),
        ] {
            assert_eq!(edit.key(&key, NONE), Answer::Nothing, "{key:?}");
        }
        assert_eq!(shown(&edit), "ab|");
    }

    #[test]
    fn focus_and_blur_say_whether_they_changed_anything_and_keep_what_was_typed() {
        let mut edit = holding("ab");
        assert!(!edit.focus(), "it had the keys");
        assert!(edit.blur());
        assert!(!edit.blur(), "they had gone");
        assert!(!edit.focused());
        assert!(edit.focus());
        assert_eq!(shown(&edit), "ab|");
    }

    #[test]
    fn typing_goes_in_at_the_caret_which_moves_past_it() {
        let mut edit = holding("flx");
        edit.move_left();
        assert_eq!(edit.key(&typed("u"), NONE), Answer::Edited);
        assert_eq!(shown(&edit), "flu|x");
    }

    #[test]
    fn the_space_bar_types_a_space() {
        let mut edit = holding("a");
        let space = KeyInput {
            text: Some(" ".to_owned()),
            ..named(NamedKey::Space)
        };
        assert_eq!(edit.key(&space, NONE), Answer::Edited);
        assert_eq!(shown(&edit), "a |");
    }

    #[test]
    fn what_one_line_cannot_hold_is_left_out() {
        let mut edit = field();
        assert!(edit.insert("a\nb\tc\u{2028}d\u{85}e\u{1b}"));
        assert_eq!(edit.text(), "abcde");
        assert!(!edit.insert("\r\n"));
        assert_eq!(edit.key(&typed("\u{3}"), NONE), Answer::Nothing);
        assert_eq!(shown(&edit), "abcde|");
    }

    #[test]
    fn a_key_that_types_nothing_is_not_the_fields() {
        let mut edit = holding("a");
        for key in [
            NamedKey::Shift,
            NamedKey::ArrowUp,
            NamedKey::Tab,
            NamedKey::F5,
        ] {
            assert_eq!(edit.key(&named(key), NONE), Answer::Nothing, "{key:?}");
        }
        assert_eq!(shown(&edit), "a|");
    }

    #[test]
    fn backspace_takes_the_character_before_the_caret() {
        let mut edit = holding("abc");
        edit.move_left();
        assert_eq!(edit.key(&named(NamedKey::Backspace), NONE), Answer::Edited);
        assert_eq!(shown(&edit), "a|c");
    }

    #[test]
    fn delete_takes_the_character_at_the_caret() {
        let mut edit = holding("abc");
        edit.home();
        assert_eq!(edit.key(&named(NamedKey::Delete), NONE), Answer::Edited);
        assert_eq!(shown(&edit), "|bc");
    }

    #[test]
    fn at_an_end_of_the_line_a_key_that_can_do_nothing_changes_nothing() {
        let mut edit = holding("ab");
        for key in [NamedKey::Delete, NamedKey::ArrowRight, NamedKey::End] {
            assert_eq!(edit.key(&named(key), NONE), Answer::Nothing, "{key:?}");
        }
        edit.home();
        for key in [NamedKey::Backspace, NamedKey::ArrowLeft, NamedKey::Home] {
            assert_eq!(edit.key(&named(key), NONE), Answer::Nothing, "{key:?}");
        }
        assert_eq!(shown(&edit), "|ab");
    }

    #[test]
    fn the_arrows_home_and_end_move_the_caret() {
        let mut edit = holding("abc");
        assert_eq!(edit.key(&named(NamedKey::ArrowLeft), NONE), Answer::Edited);
        assert_eq!(shown(&edit), "ab|c");
        assert_eq!(edit.key(&named(NamedKey::Home), NONE), Answer::Edited);
        assert_eq!(shown(&edit), "|abc");
        assert_eq!(edit.key(&named(NamedKey::ArrowRight), NONE), Answer::Edited);
        assert_eq!(shown(&edit), "a|bc");
        assert_eq!(edit.key(&named(NamedKey::End), NONE), Answer::Edited);
        assert_eq!(shown(&edit), "abc|");
    }

    #[test]
    fn a_character_of_several_bytes_is_moved_over_and_deleted_whole() {
        let mut edit = holding("aé日");
        edit.move_left();
        assert_eq!(shown(&edit), "aé|日");
        edit.backspace();
        assert_eq!(shown(&edit), "a|日");
        edit.delete_forward();
        assert_eq!(shown(&edit), "a|");
    }

    #[test]
    fn enter_and_escape_are_the_owners_with_any_modifiers_and_change_nothing() {
        let mut edit = holding("abc");
        for modifiers in [NONE, SHIFT, CMD, CTRL] {
            assert_eq!(edit.key(&named(NamedKey::Enter), modifiers), Answer::Enter);
            assert_eq!(
                edit.key(&named(NamedKey::Escape), modifiers),
                Answer::Escape
            );
        }
        assert_eq!(shown(&edit), "abc|");
    }

    #[test]
    fn with_cmd_or_ctrl_backspace_empties_the_field_and_no_other_key_is_its() {
        for chord in [CMD, CTRL] {
            let mut edit = holding("abc");
            assert_eq!(edit.key(&typed("a"), chord), Answer::Nothing);
            assert_eq!(
                edit.key(&named(NamedKey::ArrowLeft), chord),
                Answer::Nothing
            );
            assert_eq!(shown(&edit), "abc|");
            assert_eq!(edit.key(&named(NamedKey::Backspace), chord), Answer::Edited);
            assert_eq!(shown(&edit), "|");
            assert_eq!(
                edit.key(&named(NamedKey::Backspace), chord),
                Answer::Nothing
            );
        }
    }

    #[test]
    fn a_caret_inside_a_character_is_logged_and_taken_to_the_end_of_the_line() {
        let mut edit = holding("é");
        edit.caret = 1;
        let (before, lines) = logged(|| edit.before_caret().to_owned());
        assert_eq!(before, "é");
        assert_eq!(lines.len(), 1, "{lines:?}");
        let ((), _) = logged(|| edit.backspace());
        assert_eq!(shown(&edit), "|", "the whole character went");
    }
}
