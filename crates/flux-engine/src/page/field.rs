use flux_input::{Composing, Key, KeyInput, Modifiers, NamedKey};
use flux_settings::{Change, Has, Part, Place};
use flux_views::{Answer, Hit, PageHit, TextField};

use super::Asked;

// The field of the row being typed in: what it takes, and what becomes of
// what was typed when the typing ends.
#[derive(Debug)]
pub(super) struct Field {
    // By its place in the section.
    row: usize,
    text: TextField,
}

// How typing in a row ends.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ended {
    // Enter: what was typed is the value.
    Taken,
    // The keys went elsewhere. The old Flux's: a name half typed is kept,
    // as leaving a field keeps it anywhere, and a number is not, as it
    // changes the window at once and only Enter says it is meant.
    Left,
}

impl Field {
    pub(super) fn holding(row: usize, text: &str) -> Self {
        let mut field = TextField::bare("", Hit::Page(PageHit::Row(row, Part::Control)));
        let _focused = field.focus();
        let _went_in = field.insert(text);
        Self { row, text: field }
    }

    pub(super) const fn row(&self) -> usize {
        self.row
    }

    pub(super) const fn shown(&self) -> (usize, &TextField) {
        (self.row, &self.text)
    }

    pub(super) fn select_all(&mut self) {
        self.text.select_all();
    }

    // Of what types, the field takes what its row can hold: no letter goes
    // in a number.
    pub(super) fn key(&mut self, place: Place, key: &KeyInput, held: Modifiers) -> Answer {
        let types = matches!(key.logical, Key::Character(_) | Key::Named(NamedKey::Space))
            && !(held.control || held.super_key);
        if types && !takes(place, self.row, key.text.as_deref()) {
            return Answer::Nothing;
        }
        self.text.key(key, held)
    }

    pub(super) fn compose(&mut self, composing: &Composing) -> bool {
        self.text.compose(composing)
    }

    // All of it, where the row can hold all of it, and else none.
    pub(super) fn composed(&mut self, place: Place, text: &str) -> bool {
        takes(place, self.row, Some(text)) && self.text.composed(text)
    }

    pub(super) fn selected_text(&self) -> Option<&str> {
        self.text.selected_text()
    }

    pub(super) fn cut(&mut self) -> Option<String> {
        self.text.cut()
    }

    pub(super) fn undo(&mut self) -> bool {
        self.text.undo()
    }

    pub(super) fn redo(&mut self) -> bool {
        self.text.redo()
    }

    // What the page asks for of what was typed. None where that is nothing.
    pub(super) fn ended(self, ended: Ended, place: Place, has: &Has) -> Option<Asked> {
        let Some(setting) = place.rows().get(self.row).copied() else {
            log::error!(
                "row {} of the settings page was typed in, and its section has no such row: what was typed is dropped",
                self.row
            );
            return None;
        };
        if ended == Ended::Left && flux_settings::is_number(setting) {
            return None;
        }
        match flux_settings::typed(setting, self.text.text()) {
            // Typed back as it was: nothing to do or to write.
            Ok(change) if says_already(has, &change) => None,
            Ok(change) => Some(Asked::Set(change)),
            Err(why) => Some(Asked::Refused(format!("not changed: {why}"))),
        }
    }
}

// Whether all of a text may be typed in a row.
fn takes(place: Place, row: usize, text: Option<&str>) -> bool {
    let (Some(setting), Some(text)) = (place.rows().get(row).copied(), text) else {
        return false;
    };
    text.chars()
        .all(|typed| flux_settings::takes(setting, typed))
}

fn says_already(has: &Has, change: &Change) -> bool {
    let mut after = has.config.clone();
    change.put_in(&mut after);
    after == has.config
}
