use std::mem;
use std::path::PathBuf;

use flux_config::Config;
use flux_input::{Composing, Key, KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_math::num::{f64_from_f32, floor_usize};
use flux_mux::TabId;
use flux_settings::{Change, Outcome, Part, Place, Row};
use flux_views::{Answer, Hit, PAGE_ROW_HEIGHT, PageHit, PageShown, TextField};

// The settings page in a pane's place: where the person is on it, the row
// being typed in, and what its keys, presses and wheel do. It changes no
// setting itself. What it wants done is kept (`Asked`) for whoever keeps
// the panes to take, as only that one can reach the window and the file.
//
// It works from the settings the window has, which it is told at every
// keep (`show`), with how many of its rows fit: so a row says what the
// window has, and a press changes what the row said.
#[derive(Debug)]
pub(crate) struct Page {
    place: Place,
    settings: Config,
    rows: Vec<Row>,
    rows_that_fit: usize,
    // The row being typed in, by its place in the section.
    typing: Option<(usize, TextField)>,
    // What of a turn of the wheel has moved no row yet.
    turned: f32,
    came_from: Option<TabId>,
    // Where the settings are saved, for the page to say.
    file: Option<PathBuf>,
    asked: Vec<Asked>,
}

// What the page wants done, in the order it asked.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Asked {
    Set(Change),
    // Nothing changed, and the person is told why.
    Refused(String),
    // Back to the tab that was in front before the page.
    Leave(Option<TabId>),
}

// How typing in a row ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ended {
    // Enter: what was typed is the value.
    Taken,
    // The keys went elsewhere. The old Flux's: a name half typed is kept,
    // as leaving a field keeps it anywhere, and a number is not, as it
    // changes the window at once and only Enter says it is meant.
    Left,
}

impl Page {
    pub(crate) fn new(settings: Config, file: Option<PathBuf>, came_from: Option<TabId>) -> Self {
        let place = Place::default();
        Self {
            place,
            rows: flux_settings::rows(place.section(), &settings),
            settings,
            // Until the first keep says.
            rows_that_fit: 1,
            typing: None,
            turned: 0.0,
            came_from,
            file,
            asked: Vec::new(),
        }
    }

    // Told at every keep. True when a row says another value.
    pub(crate) fn show(&mut self, settings: Config, rows_that_fit: usize) -> bool {
        let rows = flux_settings::rows(self.place.section(), &settings);
        self.settings = settings;
        self.rows_that_fit = rows_that_fit;
        mem::replace(&mut self.rows, rows.clone()) != rows
    }

    pub(crate) fn shown(&self) -> PageShown<'_> {
        PageShown {
            place: self.place,
            rows: &self.rows,
            typing: self.typing.as_ref().map(|(row, field)| (*row, field)),
            file: self.file.as_deref(),
        }
    }

    // It came to the front from another tab.
    pub(crate) const fn came_from(&mut self, tab: Option<TabId>) {
        self.came_from = tab;
    }

    pub(crate) fn take_asked(&mut self) -> Vec<Asked> {
        mem::take(&mut self.asked)
    }

    // The page has not the keys: its tab went behind or closed, or another
    // place took them.
    pub(crate) fn lost_the_keys(&mut self) {
        self.stop_typing(Ended::Left);
    }

    // True when what is shown changed.
    pub(crate) fn key(&mut self, key: &KeyInput, held: Modifiers) -> bool {
        if key.press != Press::Pressed {
            return false;
        }
        if self.typing.is_some() {
            return self.key_in_the_field(key, held);
        }
        // A chord the keymap declined (the move to another pane, where there
        // is one alone) is not the page's.
        if held.control || held.alt || held.super_key {
            return false;
        }
        let before = (self.place, self.typing.is_some(), self.asked.len());
        self.key_on_the_rows(key, held.shift);
        (self.place, self.typing.is_some(), self.asked.len()) != before
    }

    fn key_on_the_rows(&mut self, key: &KeyInput, shift: bool) {
        let fits = self.rows_that_fit;
        match &key.logical {
            Key::Named(NamedKey::Escape) => self.asked.push(Asked::Leave(self.came_from)),
            Key::Named(NamedKey::ArrowDown) => self.place.focus_down(1, fits),
            Key::Named(NamedKey::ArrowUp) => self.place.focus_up(1, fits),
            Key::Named(NamedKey::PageDown) => self.place.focus_down(fits, fits),
            Key::Named(NamedKey::PageUp) => self.place.focus_up(fits, fits),
            Key::Named(NamedKey::Tab) if shift => {
                self.place.previous_section();
                self.fill_the_rows();
            }
            Key::Named(NamedKey::Tab) => {
                self.place.next_section();
                self.fill_the_rows();
            }
            Key::Named(NamedKey::ArrowRight) => self.press_in_focus(Part::More),
            Key::Named(NamedKey::ArrowLeft) => self.press_in_focus(Part::Less),
            Key::Named(NamedKey::Enter | NamedKey::Space) => self.press_in_focus(Part::Control),
            Key::Character(_) | Key::Named(_) | Key::Dead(_) | Key::Unidentified => {
                self.begin_a_number(key);
            }
        }
    }

    // Enter takes what was typed and Escape drops it. Of the rest the field
    // takes what its row can hold: no letter goes in a number.
    fn key_in_the_field(&mut self, key: &KeyInput, held: Modifiers) -> bool {
        let Some((row, field)) = &mut self.typing else {
            return false;
        };
        let types = matches!(key.logical, Key::Character(_) | Key::Named(NamedKey::Space))
            && !(held.control || held.super_key);
        if types && !takes(self.place, *row, key.text.as_deref()) {
            return false;
        }
        match field.key(key, held) {
            Answer::Edited | Answer::Moved => true,
            Answer::Enter => {
                self.stop_typing(Ended::Taken);
                true
            }
            Answer::Escape => {
                self.typing = None;
                true
            }
            Answer::Nothing => false,
        }
    }

    // A digit typed on a number's row begins another, in place of the one
    // there.
    fn begin_a_number(&mut self, key: &KeyInput) {
        let (Some(row), Some(setting)) = (self.place.focus(), self.place.setting_in_focus()) else {
            return;
        };
        let digit = key
            .text
            .as_deref()
            .filter(|text| text.chars().all(|typed| typed.is_ascii_digit()) && !text.is_empty());
        if let Some(digit) = digit.filter(|_| flux_settings::is_number(setting)) {
            self.typing = Some((row, field_holding(row, digit)));
        }
    }

    // Another section is shown, of the same settings.
    fn fill_the_rows(&mut self) {
        self.rows = flux_settings::rows(self.place.section(), &self.settings);
    }

    fn press_in_focus(&mut self, part: Part) {
        if let Some(row) = self.place.focus() {
            self.press_row(row, part);
        }
    }

    // A press on the page. The field of another row is left first; the
    // field pressed on keeps its keys.
    pub(crate) fn press(&mut self, hit: PageHit) {
        let on_the_field = self
            .typing
            .as_ref()
            .is_some_and(|(row, _)| hit == PageHit::Row(*row, Part::Control));
        if on_the_field {
            return;
        }
        self.stop_typing(Ended::Left);
        match hit {
            PageHit::Ground => {}
            PageHit::Section(index) => {
                self.place.show_section(index);
                self.fill_the_rows();
            }
            PageHit::Row(row, part) => {
                self.place.focus_on_row(row);
                self.press_row(row, part);
            }
        }
    }

    fn press_row(&mut self, row: usize, part: Part) {
        let Some(setting) = self.place.rows().get(row).copied() else {
            log::error!(
                "a press on row {row} of the settings page, which its section does not have: nothing is pressed"
            );
            return;
        };
        match flux_settings::pressed(setting, part, &self.settings) {
            Outcome::Nothing => {}
            Outcome::Set(change) => self.asked.push(Asked::Set(change)),
            Outcome::Refused(why) => self.asked.push(Asked::Refused(why)),
            Outcome::Edit(text) => {
                let mut field = field_holding(row, &text);
                // A number is opened whole, to be typed over.
                if flux_settings::is_number(setting) {
                    field.select_all();
                }
                self.typing = Some((row, field));
            }
        }
    }

    fn stop_typing(&mut self, ended: Ended) {
        let Some((row, field)) = self.typing.take() else {
            return;
        };
        let Some(setting) = self.place.rows().get(row).copied() else {
            log::error!(
                "row {row} of the settings page was typed in, and its section has no such row: what was typed is dropped"
            );
            return;
        };
        if ended == Ended::Left && flux_settings::is_number(setting) {
            return;
        }
        match flux_settings::typed(setting, field.text()) {
            // Typed back as it was: nothing to do or to write.
            Ok(change) if says_already(&self.settings, &change) => {}
            Ok(change) => self.asked.push(Asked::Set(change)),
            Err(why) => self
                .asked
                .push(Asked::Refused(format!("not changed: {why}"))),
        }
    }

    // What an input method is putting together goes in the field, where
    // one is open. True when what is shown changed.
    pub(crate) fn compose(&mut self, composing: &Composing) -> bool {
        let field = self.typing.as_mut();
        field.is_some_and(|(_, field)| field.compose(composing))
    }

    // What an input method made, or what was pasted: all of it, where the
    // row can hold all of it, and else none. With no field open it is
    // dropped.
    pub(crate) fn composed(&mut self, text: &str) -> bool {
        let Some((row, field)) = &mut self.typing else {
            return false;
        };
        takes(self.place, *row, Some(text)) && field.composed(text)
    }

    pub(crate) fn selected_text(&self) -> Option<&str> {
        self.typing.as_ref()?.1.selected_text()
    }

    pub(crate) fn cut(&mut self) -> Option<String> {
        self.typing.as_mut()?.1.cut()
    }

    pub(crate) fn undo(&mut self) -> bool {
        let field = self.typing.as_mut();
        field.is_some_and(|(_, field)| field.undo())
    }

    pub(crate) fn redo(&mut self) -> bool {
        let field = self.typing.as_mut();
        field.is_some_and(|(_, field)| field.redo())
    }

    // The wheel moves the rows, by whole rows. True when it moved one.
    pub(crate) fn turn(&mut self, wheel: Wheel) -> bool {
        self.turned += match wheel {
            // The old Flux's: a row a notch.
            Wheel::Lines { y, .. } => y,
            Wheel::Distance { y, .. } => y / PAGE_ROW_HEIGHT,
        };
        let whole = self.turned.trunc();
        self.turned -= whole;
        let before = self.place;
        // A turn up shows earlier rows.
        let rows = floor_usize(f64_from_f32(whole.abs()));
        if whole > 0.0 {
            self.place.scroll_up(rows);
        } else {
            self.place.scroll_down(rows, self.rows_that_fit);
        }
        self.place != before
    }
}

fn field_holding(row: usize, text: &str) -> TextField {
    let mut field = TextField::bare("", Hit::Page(PageHit::Row(row, Part::Control)));
    let _focused = field.focus();
    let _went_in = field.insert(text);
    field
}

// Whether all of a text may be typed in a row.
fn takes(place: Place, row: usize, text: Option<&str>) -> bool {
    let (Some(setting), Some(text)) = (place.rows().get(row).copied(), text) else {
        return false;
    };
    text.chars()
        .all(|typed| flux_settings::takes(setting, typed))
}

fn says_already(settings: &Config, change: &Change) -> bool {
    let mut after = settings.clone();
    change.put_in(&mut after);
    after == *settings
}
