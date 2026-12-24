use std::fmt::{self, Debug, Formatter};
use std::mem;
use std::ops::Range;

use flux_input::{Composing, Key, KeyInput, Modifiers, NamedKey, Press};

use crate::constants::LINE_BREAKS;

mod composing;

use composing::Composition;
pub(crate) use composing::Parts;

// One line being typed and its caret, for whatever on screen is typed in:
// the search field and a pane's box edit alike. The editing is the old
// Flux's line editing, less its history, undo and completion, and four of
// a shell's own keys. A character is a `char`, as it was there. What an
// input method is putting together is shown at the caret and is no part of
// the text (`composing.rs`): the old Flux had no input methods.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct LineEdit {
    text: String,
    // In bytes, and always at the start of a character.
    caret: usize,
    composing: Composition,
}

// What was typed is a person's: a line of the log that holds this holds no
// more than how much there is.
impl Debug for LineEdit {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

// What a key did, for whoever owns the line to act on: only the owner
// knows what Enter means, or where the keys go after Escape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    // Its text is another.
    Edited,
    // Its text is as it was, and what is shown is not: the caret moved, or
    // text half made was dropped.
    Moved,
    Enter,
    Escape,
    Nothing,
}

// What a key does to a line, each true where it did anything.
#[derive(Clone, Copy)]
enum Does {
    Edit(fn(&mut LineEdit) -> bool),
    Move(fn(&mut LineEdit) -> bool),
}

impl LineEdit {
    pub(crate) const fn new() -> Self {
        Self {
            text: String::new(),
            caret: 0,
            composing: Composition::none(),
        }
    }

    // With the caret at its end. None for a text that one line cannot hold
    // as it is.
    pub(crate) fn holding(text: &str) -> Option<Self> {
        holds(text).then(|| Self {
            text: text.to_owned(),
            caret: text.len(),
            composing: Composition::none(),
        })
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

    pub(crate) const fn composing(&self) -> Option<&Parts> {
        self.composing.parts()
    }

    // Shown at the caret in place of any before it, and none of it typed.
    // With no text it ends. True when what is shown changed.
    pub(crate) fn compose(&mut self, composing: &Composing) -> bool {
        self.composing.set(composing)
    }

    // Text an input method made goes in as typed text does, and
    // nothing is being composed any more. True when what is shown
    // changed.
    pub(crate) fn composed(&mut self, text: &str) -> bool {
        let ended = self.composing.end();
        self.insert(text) || ended
    }

    // True when anything was being composed: it is dropped.
    pub(crate) fn stop_composing(&mut self) -> bool {
        self.composing.end()
    }

    // The old Flux's keys for a one-line field. Enter and Escape are
    // the owner's, with any modifiers. With Cmd or Ctrl held,
    // Backspace empties the line, and with Ctrl a shell's own five edit
    // it; no other key is the line's then. A held key repeats.
    pub(crate) fn key(&mut self, key: &KeyInput, modifiers: Modifiers) -> Answer {
        if key.press != Press::Pressed {
            return Answer::Nothing;
        }
        if self.composing.parts().is_some() {
            return self.key_while_composing(key);
        }
        let chord = modifiers.super_key || modifiers.control;
        let does = match &key.logical {
            Key::Named(NamedKey::Enter) => return Answer::Enter,
            Key::Named(NamedKey::Escape) => return Answer::Escape,
            Key::Named(NamedKey::Backspace) if chord => Does::Edit(Self::clear),
            Key::Character(_) | Key::Named(_) | Key::Dead(_) | Key::Unidentified if chord => {
                match control_letter(key, modifiers) {
                    Some('a') => Does::Move(Self::home),
                    Some('e') => Does::Move(Self::end),
                    Some('k') => Does::Edit(Self::delete_to_end),
                    Some('u') => Does::Edit(Self::delete_to_start),
                    Some('w') => Does::Edit(Self::delete_word),
                    _ => return Answer::Nothing,
                }
            }
            Key::Named(NamedKey::Backspace) => Does::Edit(Self::backspace),
            Key::Named(NamedKey::Delete) => Does::Edit(Self::delete_forward),
            Key::Named(NamedKey::ArrowLeft) => Does::Move(Self::move_left),
            Key::Named(NamedKey::ArrowRight) => Does::Move(Self::move_right),
            Key::Named(NamedKey::Home) => Does::Move(Self::home),
            Key::Named(NamedKey::End) => Does::Move(Self::end),
            Key::Character(_) | Key::Named(_) | Key::Dead(_) | Key::Unidentified => {
                let typed = key.text.as_deref().is_some_and(|text| self.insert(text));
                return if typed {
                    Answer::Edited
                } else {
                    Answer::Nothing
                };
            }
        };
        match does {
            Does::Edit(edit) if edit(self) => Answer::Edited,
            Does::Move(go) if go(self) => Answer::Moved,
            Does::Edit(_) | Does::Move(_) => Answer::Nothing,
        }
    }

    // While an input method composes, the keys are its own, and
    // what it does with one comes as text composing or composed. A
    // key that comes all the same is one it left alone: a modifier's
    // own press, on a Mac, or a chord's key. None of those edits a
    // line with unfinished text at its caret. Escape is the one way
    // out the line gives: it drops what was being composed and
    // keeps the keys, as on a Mac, so a second Escape is the owner's.
    fn key_while_composing(&mut self, key: &KeyInput) -> Answer {
        if key.logical == Key::Named(NamedKey::Escape) && self.composing.end() {
            Answer::Moved
        } else {
            Answer::Nothing
        }
    }

    // At the caret, less what one line cannot hold. True when any of
    // it went in.
    pub(crate) fn insert(&mut self, typed: &str) -> bool {
        let kept = one_line(typed);
        if kept.is_empty() {
            return false;
        }
        self.settle();
        self.text.insert_str(self.caret, &kept);
        self.caret += kept.len();
        true
    }

    // Before all there is, the caret staying on its character. True when
    // any of it went in.
    pub(crate) fn put_in_front(&mut self, typed: &str) -> bool {
        let kept = one_line(typed);
        self.settle();
        self.text.insert_str(0, &kept);
        self.caret += kept.len();
        !kept.is_empty()
    }

    // Each edit is true where the text is another, and each move of the
    // caret where that is.
    pub(crate) fn backspace(&mut self) -> bool {
        self.settle();
        let last = self.before_caret().chars().next_back();
        last.is_some_and(|last| self.delete_from(self.caret - last.len_utf8()))
    }

    pub(crate) fn delete_forward(&mut self) -> bool {
        self.settle();
        let next = self.at_caret().1.chars().next();
        next.is_some_and(|next| self.delete(self.caret..self.caret + next.len_utf8()))
    }

    fn delete_to_end(&mut self) -> bool {
        self.settle();
        self.delete(self.caret..self.text.len())
    }

    fn delete_to_start(&mut self) -> bool {
        self.settle();
        self.delete_from(0)
    }

    // Back over the blanks before the caret and the word before those, a
    // word being all between two blanks.
    fn delete_word(&mut self) -> bool {
        self.settle();
        let word = self.before_caret().trim_end();
        let start = word
            .char_indices()
            .rfind(|(_, character)| character.is_whitespace())
            .map_or(0, |(at, blank)| at + blank.len_utf8());
        self.delete_from(start)
    }

    fn delete_from(&mut self, start: usize) -> bool {
        let end = mem::replace(&mut self.caret, start);
        self.delete(start..end)
    }

    fn delete(&mut self, range: Range<usize>) -> bool {
        let holds_any = !range.is_empty();
        self.text.replace_range(range, "");
        holds_any
    }

    pub(crate) fn move_left(&mut self) -> bool {
        self.settle();
        let last = self.before_caret().chars().next_back();
        last.is_some_and(|last| self.move_to(self.caret - last.len_utf8()))
    }

    pub(crate) fn move_right(&mut self) -> bool {
        self.settle();
        let next = self.at_caret().1.chars().next();
        next.is_some_and(|next| self.move_to(self.caret + next.len_utf8()))
    }

    pub(crate) const fn home(&mut self) -> bool {
        self.move_to(0)
    }

    pub(crate) const fn end(&mut self) -> bool {
        self.move_to(self.text.len())
    }

    const fn move_to(&mut self, caret: usize) -> bool {
        mem::replace(&mut self.caret, caret) != caret
    }

    pub(crate) fn clear(&mut self) -> bool {
        self.caret = 0;
        self.delete(0..self.text.len())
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

// The letter of a key pressed with Ctrl alone, by what it types, which is
// that letter's control character on a layout with other letters too.
pub(crate) fn control_letter(key: &KeyInput, held: Modifiers) -> Option<char> {
    let ctrl_alone = held.control && !held.super_key && !held.alt && !held.shift;
    if !ctrl_alone {
        return None;
    }
    let typed = key.text.as_deref().and_then(only_character);
    let letter = typed.and_then(|typed| match typed {
        '\u{1}'..='\u{1a}' => char::from_u32(u32::from(typed) + u32::from('a') - 1),
        _ => None,
    });
    letter.or_else(|| match &key.unmodified {
        Key::Character(character) => only_character(character),
        Key::Named(_) | Key::Dead(_) | Key::Unidentified => None,
    })
}

fn only_character(text: &str) -> Option<char> {
    let mut characters = text.chars();
    characters.next().filter(|_| characters.next().is_none())
}

fn is_of_one_line(character: char) -> bool {
    !character.is_control() && !LINE_BREAKS.contains(&character)
}

pub(crate) fn holds(text: &str) -> bool {
    text.chars().all(is_of_one_line)
}

// What is typed or made is less what one line cannot hold.
fn one_line(text: &str) -> String {
    text.chars()
        .filter(|&typed| is_of_one_line(typed))
        .collect()
}

#[cfg(test)]
mod tests {
    use flux_input::{KeyInput, Modifiers, NamedKey};
    use flux_testlog::logged;
    use flux_testscene::{named, typed};

    use super::{Answer, LineEdit};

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

    fn holding(text: &str) -> LineEdit {
        let mut edit = LineEdit::new();
        assert!(edit.insert(text));
        edit
    }

    // The text with a bar where the caret is.
    fn shown(edit: &LineEdit) -> String {
        format!("{}|{}", edit.before_caret(), edit.after_caret())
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
        let mut edit = LineEdit::new();
        assert!(edit.insert("a\nb\tc\u{2028}d\u{85}e\u{1b}"));
        assert_eq!(edit.text(), "abcde");
        assert!(!edit.insert("\r\n"));
        assert_eq!(edit.key(&typed("\u{3}"), NONE), Answer::Nothing);
        assert_eq!(shown(&edit), "abcde|");
    }

    #[test]
    fn a_key_that_types_nothing_is_not_the_lines() {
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
        assert_eq!(edit.key(&named(NamedKey::ArrowLeft), NONE), Answer::Moved);
        assert_eq!(shown(&edit), "ab|c");
        assert_eq!(edit.key(&named(NamedKey::Home), NONE), Answer::Moved);
        assert_eq!(shown(&edit), "|abc");
        assert_eq!(edit.key(&named(NamedKey::ArrowRight), NONE), Answer::Moved);
        assert_eq!(shown(&edit), "a|bc");
        assert_eq!(edit.key(&named(NamedKey::End), NONE), Answer::Moved);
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
    fn with_cmd_or_ctrl_backspace_empties_the_line_and_no_other_key_is_its() {
        for chord in [CMD, CTRL] {
            let mut edit = holding("abc");
            assert_eq!(edit.key(&typed("b"), chord), Answer::Nothing);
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
        let (edited, _) = logged(|| edit.backspace());
        assert!(edited);
        assert_eq!(shown(&edit), "|", "the whole character went");
    }
    // As a Mac says it, and by its letter alone.
    fn ctrl(letter: char) -> [KeyInput; 2] {
        let control = u32::from(letter) - u32::from('a') + 1;
        let control = char::from_u32(control).expect("a control character");
        let key = typed(&letter.to_string());
        [
            KeyInput {
                text: Some(control.to_string()),
                ..key.clone()
            },
            KeyInput { text: None, ..key },
        ]
    }

    #[test]
    fn a_shells_own_keys_go_to_the_lines_ends_and_delete_up_to_them() {
        for (letter, after) in [
            ('a', "|one two three"),
            ('e', "one two three|"),
            ('k', "one two|"),
            ('u', "| three"),
            ('w', "one | three"),
            ('b', "one two| three"),
        ] {
            for key in ctrl(letter) {
                let mut edit = holding("one two three");
                for _ in 0..6_u8 {
                    edit.move_left();
                }
                let did = match letter {
                    'a' | 'e' => Answer::Moved,
                    'b' => Answer::Nothing,
                    _ => Answer::Edited,
                };
                assert_eq!(edit.key(&key, CTRL), did);
                assert_eq!(shown(&edit), after);
                let mut with_cmd = holding("one");
                assert_eq!(with_cmd.key(&key, CMD), Answer::Nothing);
            }
        }
    }

    #[test]
    fn a_word_is_deleted_with_the_blanks_after_it_whatever_is_in_it() {
        let mut edit = holding("  cat 日本/a-b.c  ");
        for left in ["  cat |", "  |", "|"] {
            assert_eq!(edit.key(&ctrl('w')[0], CTRL), Answer::Edited);
            assert_eq!(shown(&edit), left);
        }
        assert_eq!(edit.key(&ctrl('w')[0], CTRL), Answer::Nothing);
    }

    #[test]
    fn what_is_put_in_front_leaves_the_caret_on_its_character() {
        let mut edit = holding("def");
        edit.move_left();
        assert!(edit.put_in_front("a\nbc"));
        assert_eq!(shown(&edit), "abcde|f");
        assert!(!edit.put_in_front("\n"));
        let mut empty = LineEdit::new();
        assert!(empty.put_in_front("ab"));
        assert_eq!(shown(&empty), "ab|");
    }

    #[test]
    fn nothing_of_the_line_or_of_what_is_composed_is_printed() {
        let mut edit = holding("secret");
        let composing = flux_input::Composing {
            text: "secret".to_owned(),
            marked: None,
        };
        assert!(edit.compose(&composing));
        assert_eq!(
            format!("{edit:?} {:?}", edit.composing()),
            "hidden Some(hidden)"
        );
    }
}
