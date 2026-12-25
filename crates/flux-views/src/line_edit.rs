use std::fmt::{self, Debug, Formatter};
use std::ops::Range;

use flux_input::{Composing, Key, KeyInput, Modifiers, NamedKey, Press};

mod composing;
mod control;
mod holds;
mod selecting;
mod typed;
mod undo;

use composing::Composition;
pub(crate) use composing::Parts;
pub(crate) use control::control_letter;
pub(crate) use holds::Holds;
use selecting::{word_after, word_before};
pub(crate) use typed::Typed;
use undo::Kind;

// A text being typed and its caret, for whatever on screen is typed in:
// the search field, of one line, and a pane's box, of several, edit alike.
// The editing is the old Flux's, with some of a shell's own keys, and what the
// old one had none of: a selection (`typed.rs`). A line is what lies between two line ends: how
// it is wrapped is whoever draws it to say. A character is a `char`, as it was there. What an
// input method is putting together is shown at the caret and is no part of
// the text (`composing.rs`): the old Flux had no input methods.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct LineEdit {
    holds: Holds,
    typed: Typed,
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

impl LineEdit {
    pub(crate) const fn new(holds: Holds) -> Self {
        Self {
            holds,
            typed: Typed::nothing(),
            composing: Composition::none(),
        }
    }

    // With the caret at its end. None for a text it cannot hold as it is.
    pub(crate) fn holding(holds: Holds, text: &str) -> Option<Self> {
        holds.takes(text).then(|| Self {
            typed: Typed::of(text),
            ..Self::new(holds)
        })
    }

    pub(crate) fn as_shown(&self) -> Self {
        Self {
            holds: self.holds,
            typed: self.typed.as_shown(),
            composing: self.composing.clone(),
        }
    }

    pub(crate) fn is_shown_as(&self, other: &Self) -> bool {
        self.composing == other.composing && self.typed.is_shown_as(&other.typed)
    }

    pub(crate) const fn typed(&self) -> &Typed {
        &self.typed
    }

    // For what puts nothing in that it could not hold.
    pub(crate) const fn typed_mut(&mut self) -> &mut Typed {
        &mut self.typed
    }

    pub(crate) const fn composing(&self) -> Option<&Parts> {
        self.composing.parts()
    }

    // Shown at the caret in place of any before it, and none of it typed.
    // With no text it ends. True when what is shown changed.
    pub(crate) fn compose(&mut self, composing: &Composing) -> bool {
        let deleted = !composing.text.is_empty() && self.typed.delete_the_selection();
        self.composing.set(composing) || deleted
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

    // The old Flux's keys. Enter and Escape are the owner's, with any
    // modifiers. With Cmd or Ctrl held, Backspace empties all of it, and
    // with Ctrl a shell's own five edit: four the line the caret is in, and
    // W the word before it, over a line's end too. No other key is its own
    // then. A held key repeats.
    pub(crate) fn key(&mut self, key: &KeyInput, modifiers: Modifiers) -> Answer {
        if key.press != Press::Pressed {
            return Answer::Nothing;
        }
        if self.composing.parts().is_some() {
            return self.key_while_composing(key);
        }
        let chord = modifiers.super_key || modifiers.control;
        if let Some(to) = self.moved_to(key, modifiers) {
            return if self.typed.goes(to, modifiers.shift) {
                Answer::Moved
            } else {
                Answer::Nothing
            };
        }
        let edit: fn(&mut Typed) -> bool = match &key.logical {
            Key::Named(NamedKey::Enter) => return Answer::Enter,
            Key::Named(NamedKey::Escape) => return Answer::Escape,
            Key::Named(NamedKey::Backspace) if chord => Typed::clear,
            Key::Character(_) | Key::Named(_) | Key::Dead(_) | Key::Unidentified if chord => {
                match control_letter(key, modifiers) {
                    Some('k') => Typed::delete_to_end,
                    Some('u') => Typed::delete_to_start,
                    Some('w') => Typed::delete_word,
                    _ => return Answer::Nothing,
                }
            }
            Key::Named(NamedKey::Backspace) => Typed::backspace,
            Key::Named(NamedKey::Delete) => Typed::delete_forward,
            Key::Character(_) | Key::Named(_) | Key::Dead(_) | Key::Unidentified => {
                // A key types no tab and no line end, though Tab comes
                // with one: they are pasted, or its owner puts them in.
                let typed = key.text.as_deref().map(|text| Holds::OneLine.of(text));
                let typed = typed.is_some_and(|text| self.insert(&text));
                return if typed {
                    Answer::Edited
                } else {
                    Answer::Nothing
                };
            }
        };
        if edit(&mut self.typed) {
            Answer::Edited
        } else {
            Answer::Nothing
        }
    }

    // Where a key that moves the caret puts it: by a character, with Alt by a
    // word and with Cmd to the line's end. Left and Right of a selection go to
    // its ends. None of any other key.
    fn moved_to(&self, key: &KeyInput, held: Modifiers) -> Option<usize> {
        let typed = &self.typed;
        let caret = typed.before_caret().len();
        let Key::Named(named) = key.logical else {
            return match control_letter(key, held)? {
                'a' => Some(typed.line_start()),
                'e' => Some(typed.line_end()),
                _ => None,
            };
        };
        if held.control {
            return None;
        }
        let selection = typed.selection().filter(|_| !held.shift);
        Some(match named {
            NamedKey::ArrowLeft if held.super_key => typed.line_start(),
            NamedKey::ArrowRight if held.super_key => typed.line_end(),
            NamedKey::ArrowLeft if held.alt => word_before(typed.before_caret()),
            NamedKey::ArrowRight if held.alt => caret + word_after(typed.after_caret()),
            NamedKey::ArrowLeft => selection.map_or_else(|| typed.one_back(), |range| range.start),
            NamedKey::ArrowRight => selection.map_or_else(|| typed.one_on(), |range| range.end),
            NamedKey::Home if !held.super_key => typed.line_start(),
            NamedKey::End if !held.super_key => typed.line_end(),
            _ => return None,
        })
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

    // Whether there is no room for all of a text beside what there is, less
    // what is selected.
    pub(crate) fn is_too_full_for(&self, text: &str) -> bool {
        let gone = self.typed.selection().map_or(0, |range| range.len());
        let left = self.typed.text().len() - gone;
        left.saturating_add(self.holds.of(text).len()) > self.holds.most()
    }

    // At the caret, or in the place of what is selected, less what it cannot
    // hold, and all of that or nothing. True when any of it went in.
    pub(crate) fn insert(&mut self, text: &str) -> bool {
        let kept = self.holds.of(text);
        !kept.is_empty() && !self.is_too_full_for(&kept) && self.typed.insert(&kept)
    }

    // Other text in the place of a part of it, and the caret after that, as
    // one edit: all of it, or none where it is not the line's to hold.
    pub(crate) fn replace(&mut self, over: Range<usize>, by: &str) -> Answer {
        let length = self.typed.text().len();
        let Some(gone) = self.typed.text().get(over.clone()) else {
            log::error!(
                "bytes {over:?} of a {length}-byte line were to be replaced, which are no part of it"
            );
            return Answer::Nothing;
        };
        let after = length - gone.len() + by.len();
        if !self.holds.takes(by) || (by.len() > gone.len() && after > self.holds.most()) {
            return Answer::Nothing;
        }
        if gone != by {
            self.typed.change(Kind::Whole, over, by);
            Answer::Edited
        } else if self.typed.goes(over.start + by.len(), false) {
            Answer::Moved
        } else {
            Answer::Nothing
        }
    }

    // Each is true when what is shown changed.
    pub(crate) fn undo(&mut self) -> bool {
        let ended = self.composing.end();
        self.typed.undo() || ended
    }

    pub(crate) fn redo(&mut self) -> bool {
        let ended = self.composing.end();
        self.typed.redo() || ended
    }

    // Before all there is, the caret staying on its character. It was typed
    // already, so it goes in however much there is. True when any of it did.
    pub(crate) fn put_in_front(&mut self, text: &str) -> bool {
        let kept = self.holds.of(text);
        self.typed.put_in_front(&kept);
        !kept.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use flux_input::{KeyInput, Modifiers, NamedKey};
    use flux_paneframe::By;
    use flux_testlog::logged;
    use flux_testscene::{named, typed};

    use super::{Answer, Holds, LineEdit};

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
        let mut edit = LineEdit::new(Holds::OneLine);
        assert!(edit.insert(text));
        edit
    }

    // The text with a bar where the caret is.
    fn shown(edit: &LineEdit) -> String {
        format!(
            "{}|{}",
            edit.typed().before_caret(),
            edit.typed().after_caret()
        )
    }

    #[test]
    fn typing_goes_in_at_the_caret_which_moves_past_it() {
        let mut edit = holding("flx");
        edit.typed_mut().move_left();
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
        let mut edit = LineEdit::new(Holds::OneLine);
        assert!(edit.insert("a\nb\tc\u{2028}d\u{85}e\u{1b}"));
        assert_eq!(edit.typed().text(), "abcde");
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
        edit.typed_mut().move_left();
        assert_eq!(edit.key(&named(NamedKey::Backspace), NONE), Answer::Edited);
        assert_eq!(shown(&edit), "a|c");
    }

    #[test]
    fn delete_takes_the_character_at_the_caret() {
        let mut edit = holding("abc");
        edit.typed_mut().home();
        assert_eq!(edit.key(&named(NamedKey::Delete), NONE), Answer::Edited);
        assert_eq!(shown(&edit), "|bc");
    }

    #[test]
    fn at_an_end_of_the_line_a_key_that_can_do_nothing_changes_nothing() {
        let mut edit = holding("ab");
        for key in [NamedKey::Delete, NamedKey::ArrowRight, NamedKey::End] {
            assert_eq!(edit.key(&named(key), NONE), Answer::Nothing, "{key:?}");
        }
        edit.typed_mut().home();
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
        edit.typed_mut().move_left();
        assert_eq!(shown(&edit), "aé|日");
        edit.typed_mut().backspace();
        assert_eq!(shown(&edit), "a|日");
        edit.typed_mut().delete_forward();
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
    fn with_cmd_or_ctrl_backspace_empties_the_line_and_a_letter_is_not_its() {
        for chord in [CMD, CTRL] {
            let mut edit = holding("abc");
            assert_eq!(edit.key(&typed("b"), chord), Answer::Nothing);
            assert_eq!(edit.key(&named(NamedKey::Home), chord), Answer::Nothing);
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
        edit.typed_mut().goes(1, false);
        let (before, lines) = logged(|| edit.typed().before_caret().to_owned());
        assert_eq!(before, "é");
        assert_eq!(lines.len(), 1, "{lines:?}");
        let (edited, _) = logged(|| edit.typed_mut().backspace());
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
                    edit.typed_mut().move_left();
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
        edit.typed_mut().move_left();
        assert!(edit.put_in_front("a\nbc"));
        assert_eq!(shown(&edit), "abcde|f");
        assert!(!edit.put_in_front("\n"));
        let mut empty = LineEdit::new(Holds::OneLine);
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

    const ALT: Modifiers = Modifiers { alt: true, ..NONE };

    fn with_shift(held: Modifiers) -> Modifiers {
        Modifiers {
            shift: true,
            ..held
        }
    }

    #[test]
    fn alt_goes_by_words_and_cmd_to_the_lines_ends_and_shift_selects_on_the_way() {
        let (left, right) = (NamedKey::ArrowLeft, NamedKey::ArrowRight);
        for (key, held, after, taken) in [
            (left, NONE, "one two-|three", "e"),
            (left, ALT, "one two-|three", "three"),
            (left, CMD, "|one two-three", "one two-three"),
        ] {
            let mut edit = holding("one two-three");
            assert_eq!(edit.key(&named(key), with_shift(held)), Answer::Moved);
            assert_eq!(edit.typed().selected_text(), Some(taken), "{key:?}");
            if held != NONE {
                assert_eq!(shown(&edit), after);
            }
            assert_eq!(edit.key(&named(right), NONE), Answer::Moved);
            assert_eq!(
                (edit.typed().selected_text(), shown(&edit)),
                (None, "one two-three|".to_owned())
            );
        }
        let mut edit = holding("one two-three");
        edit.typed_mut().home();
        for after in ["one| two-three", "one two|-three", "one two-three|"] {
            assert_eq!(edit.key(&named(right), ALT), Answer::Moved);
            assert_eq!(shown(&edit), after);
        }
    }

    #[test]
    fn an_edit_takes_the_place_of_what_is_selected() {
        type Does = fn(&mut LineEdit);
        let edits: [(Does, &str); 5] = [
            (|edit| assert!(edit.insert("xy")), "axy|d"),
            (|edit| assert!(edit.typed_mut().backspace()), "a|d"),
            (|edit| assert!(edit.typed_mut().delete_forward()), "a|d"),
            (
                |edit| assert_eq!(edit.typed_mut().cut().as_deref(), Some("bc")),
                "a|d",
            ),
            (|edit| assert!(edit.typed_mut().goes(3, false)), "abc|d"),
        ];
        for (does, after) in edits {
            let mut edit = holding("abcd");
            assert!(edit.typed_mut().select(3, 1, By::Character));
            does(&mut edit);
            assert_eq!(
                (shown(&edit).as_str(), edit.typed().selected_text()),
                (after, None)
            );
        }
    }

    #[test]
    fn words_and_lines_are_selected_whole_whichever_way() {
        let mut edit = LineEdit::new(Holds::Lines);
        assert!(edit.insert("cp \"a-b/c\" d\nnext"));
        for (from, to, by, taken) in [
            (5, 5, By::Word, "a-b/c"),
            (3, 3, By::Word, "\""),
            (2, 2, By::Word, " "),
            (11, 5, By::Word, "a-b/c\" d"),
            (5, 5, By::Line, "cp \"a-b/c\" d"),
            (14, 5, By::Line, "cp \"a-b/c\" d\nnext"),
        ] {
            edit.typed_mut().select(from, to, by);
            assert_eq!(edit.typed().selected_text(), Some(taken), "{from} to {to}");
        }
    }

    // The old Flux's grouping.
    #[test]
    fn undo_goes_back_by_a_word_or_a_run_of_deletes_and_redo_forward() {
        let mut edit = LineEdit::new(Holds::OneLine);
        for character in "ab cd".chars() {
            assert!(edit.insert(&character.to_string()));
        }
        assert!(edit.typed_mut().backspace() && edit.typed_mut().backspace());
        assert!(edit.insert("pasted"));
        let back = ["ab |", "ab cd|", "ab |", "|"];
        for after in back {
            assert!(edit.undo());
            assert_eq!(shown(&edit), after);
        }
        assert!(!edit.undo());
        for after in ["ab |", "ab cd|", "ab |", "ab pasted|"] {
            assert!(edit.redo());
            assert_eq!(shown(&edit), after);
        }
        assert!(!edit.redo());
    }

    #[test]
    fn an_edit_leaves_nothing_to_redo_and_no_undo_loses_what_was_put_in_front() {
        let mut edit = holding("ab");
        edit.undo();
        assert!(edit.insert("x"));
        assert!(!edit.redo());
        assert!(edit.put_in_front("> "));
        while edit.undo() {}
        assert_eq!(shown(&edit), "> |");
    }

    #[test]
    fn a_move_of_the_caret_ends_the_edit_under_way() {
        let mut edit = holding("a");
        assert!(edit.insert("b"));
        edit.typed_mut().move_left();
        assert!(edit.insert("c"));
        edit.undo();
        assert_eq!(shown(&edit), "a|b");
    }
}
