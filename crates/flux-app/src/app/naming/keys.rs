//! The keys of a name field, and what a paste puts in it. Nothing
//! here reaches a shell, the input box or the command history: the
//! field's own line editor takes what is typed.

use flux_input::InputEditor;
use flux_types::{Key, NamedKey};

use super::Ended;
use crate::app::desktop::Failed;
use crate::app::{App, KeyInput};
use crate::keys::Action;
use crate::mux::{MOST_NAME_CHARS, may_be_in_a_name};

/// Where a pasted text's first line ends: at the first of these.
const LINE_BREAKS: [char; 5] = ['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'];

impl App {
    /// A key while a name is being typed: the field's, whatever it is,
    /// and `action` is what its chord is bound to. A paste goes in;
    /// Enter keeps the name and Esc drops it, with any modifiers. With
    /// Cmd or Ctrl held, Backspace empties the field and every other
    /// key does nothing: no undo, select-all or word moves here.
    /// Backspace, Delete, Left, Right, Home and End edit the line;
    /// every other key types its text, less control characters and
    /// line breaks. Up, Down, Tab, the page and function keys type
    /// none: Tab's text is a control character, and the others' (on
    /// macOS, key codes in the private-use area) `KeyInput::new` has
    /// already dropped.
    pub(in crate::app) fn key_in_name_field(&mut self, event: &KeyInput, action: Option<Action>) {
        if action.is_some_and(Action::pastes) {
            return self.paste_into_name();
        }
        let chord = self.modifiers.super_key() || self.modifiers.control_key();
        let edit: fn(&mut InputEditor) = match &event.logical {
            Key::Named(NamedKey::Enter) => return self.close_name_field(event, Ended::Kept),
            Key::Named(NamedKey::Escape) => return self.close_name_field(event, Ended::Dropped),
            Key::Named(NamedKey::Backspace) if chord => InputEditor::clear,
            Key::Character(_) | Key::Named(_) | Key::Dead(_) | Key::Unidentified if chord => {
                return;
            }
            Key::Named(NamedKey::Backspace) => InputEditor::backspace,
            Key::Named(NamedKey::Delete) => InputEditor::delete_forward,
            Key::Named(NamedKey::ArrowLeft) => InputEditor::move_left,
            Key::Named(NamedKey::ArrowRight) => InputEditor::move_right,
            Key::Named(NamedKey::Home) => InputEditor::home,
            Key::Named(NamedKey::End) => InputEditor::end,
            Key::Character(_) | Key::Named(_) | Key::Dead(_) | Key::Unidentified => {
                if let Some(text) = &event.text {
                    self.type_into_name(text);
                }
                return;
            }
        };
        self.edit_name(edit);
    }

    /// End the naming by `event`'s key, which is then spent: held, its
    /// repeats do nothing until it is let go.
    fn close_name_field(&mut self, event: &KeyInput, how: Ended) {
        self.spent_key = Some(event.logical.clone());
        self.end_naming(how);
    }

    /// Whether `event` is a repeat of the key that closed a name field,
    /// held since: it does nothing, to anything, until that key is let
    /// go. Held a moment too long, the Enter that kept a name would run
    /// the line waiting in the box. Its release is not waited for: the
    /// next press of that key that is no repeat says it was let go
    /// (its release may have gone to another window). Other keys,
    /// Shift and the like among them, change nothing.
    pub(in crate::app) fn key_is_spent(&mut self, event: &KeyInput) -> bool {
        if self.spent_key.as_ref() != Some(&event.logical) {
            return false;
        }
        if !event.repeat {
            self.spent_key = None;
        }
        event.repeat
    }

    /// The clipboard's text into the field: its first line, as much as
    /// fits. Only text is asked for: copied files and pictures are
    /// not names. A board that fails has said why; nothing goes in.
    pub(super) fn paste_into_name(&mut self) {
        let text = match self.desktop.clipboard_text() {
            Ok(text) => text,
            Err(Failed) => return,
        };
        let Some(text) = text else {
            log::info!("the clipboard holds no text: nothing goes into the name");
            return;
        };
        self.type_into_name(first_line(&text));
    }

    /// `text` in at the text cursor, less what a name may not hold
    /// (control characters, line breaks), and only as much as fits
    /// under [`MOST_NAME_CHARS`]: what is seen is what is kept.
    fn type_into_name(&mut self, text: &str) {
        let Some(naming) = &mut self.sidebar.naming else {
            log::error!("text came for a name, and none is being typed");
            return;
        };
        let room = MOST_NAME_CHARS.saturating_sub(naming.editor.buffer().chars().count());
        let typed: String = text
            .chars()
            .filter(|c| may_be_in_a_name(*c))
            .take(room)
            .collect();
        if typed.is_empty() {
            return;
        }
        naming.editor.insert_str(&typed);
        self.update_sidebar();
        self.view.request_redraw();
    }

    /// Edit the line being typed with `edit`.
    fn edit_name(&mut self, edit: fn(&mut InputEditor)) {
        let Some(naming) = &mut self.sidebar.naming else {
            log::error!("a key came to edit a name, and none is being typed");
            return;
        };
        edit(&mut naming.editor);
        self.update_sidebar();
        self.view.request_redraw();
    }
}

/// `text` up to its first line break, if it has one.
fn first_line(text: &str) -> &str {
    match text.split_once(LINE_BREAKS) {
        Some((line, _)) => line,
        None => text,
    }
}
