use std::mem;
use std::path::PathBuf;

use flux_input::{Composing, Key, KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_math::num::{f64_from_f32, floor_usize};
use flux_mux::TabId;
use flux_settings::{Change, Has, Outcome, Part, Place, Row, Setting};
use flux_views::{Answer, MenuAnswer, PAGE_ROW_HEIGHT, PageHit, PageShown};

mod field;
mod list;

use field::{Ended, Field};
use list::List;

// The settings page in a pane's place: where the person is on it, the row
// being typed in, and what its keys, presses and wheel do. It changes no
// setting itself. What it wants done is kept (`Asked`) for whoever keeps
// the panes to take, as only that one can reach the window and the file.
//
// It works from what the window has, which it is told at every keep
// (`show`), with how many of its rows fit: so a row says what the window
// has, and a press changes what the row said.
#[derive(Debug)]
pub(crate) struct Page {
    place: Place,
    has: Has,
    rows: Vec<Row>,
    rows_that_fit: usize,
    // The row being typed in, by its place in the section.
    typing: Option<Field>,
    // The list open under a row's control. While it is, the keys are its.
    list: Option<List>,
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

impl Page {
    pub(crate) fn new(has: Has, file: Option<PathBuf>, came_from: Option<TabId>) -> Self {
        let place = Place::default();
        Self {
            place,
            rows: flux_settings::rows(place.section(), &has),
            has,
            // Until the first keep says.
            rows_that_fit: 1,
            typing: None,
            list: None,
            turned: 0.0,
            came_from,
            file,
            asked: Vec::new(),
        }
    }

    // Told at every keep. True when a row says another value, or the list
    // that is open offers other things.
    pub(crate) fn show(&mut self, has: Has, rows_that_fit: usize) -> bool {
        self.rows_that_fit = rows_that_fit;
        if has == self.has {
            return false;
        }
        self.has = has;
        self.fill_the_rows();
        let row_of = |list: &List| self.place.rows().get(list.row()).copied();
        let offers = self.list.as_ref().and_then(row_of);
        let stays = self
            .list
            .as_mut()
            .zip(offers)
            .is_some_and(|(list, setting)| list.told(setting, &self.has));
        if !stays {
            self.list = None;
        }
        true
    }

    pub(crate) fn shown(&self) -> PageShown<'_> {
        PageShown {
            place: self.place,
            rows: &self.rows,
            typing: self.typing.as_ref().map(Field::shown),
            file: self.file.as_deref(),
            list: self.list.as_ref().map(List::shown),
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
        self.list = None;
    }

    // True when what is shown changed.
    pub(crate) fn key(&mut self, key: &KeyInput, held: Modifiers) -> bool {
        if key.press != Press::Pressed {
            return false;
        }
        if self.typing.is_some() {
            return self.key_in_the_field(key, held);
        }
        if self.list.is_some() {
            return self.key_in_the_list(key, held);
        }
        // A chord the keymap declined (the move to another pane, where there
        // is one alone) is not the page's.
        if held.control || held.alt || held.super_key {
            return false;
        }
        let before = self.what_a_key_changes();
        self.key_on_the_rows(key, held.shift);
        self.what_a_key_changes() != before
    }

    const fn what_a_key_changes(&self) -> (Place, bool, bool, usize) {
        let (typing, listing) = (self.typing.is_some(), self.list.is_some());
        (self.place, typing, listing, self.asked.len())
    }

    // Enter takes what was typed and Escape drops it.
    fn key_in_the_field(&mut self, key: &KeyInput, held: Modifiers) -> bool {
        let field = self.typing.as_mut();
        match field.map(|field| field.key(self.place, key, held)) {
            Some(Answer::Edited | Answer::Moved) => true,
            Some(Answer::Enter) => {
                self.stop_typing(Ended::Taken);
                true
            }
            Some(Answer::Escape) => {
                self.typing = None;
                true
            }
            Some(Answer::Nothing) | None => false,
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
            self.typing = Some(Field::holding(row, digit));
        }
    }

    fn stop_typing(&mut self, ended: Ended) {
        let field = self.typing.take();
        let asked = field.and_then(|field| field.ended(ended, self.place, &self.has));
        self.asked.extend(asked);
    }

    // What an input method is putting together goes in the field, where
    // one is open. True when what is shown changed.
    pub(crate) fn compose(&mut self, composing: &Composing) -> bool {
        let field = self.typing.as_mut();
        field.is_some_and(|field| field.compose(composing))
    }

    // What an input method made, or what was pasted. With no field open it
    // is dropped.
    pub(crate) fn composed(&mut self, text: &str) -> bool {
        let field = self.typing.as_mut();
        field.is_some_and(|field| field.composed(self.place, text))
    }

    pub(crate) fn selected_text(&self) -> Option<&str> {
        self.typing.as_ref()?.selected_text()
    }

    pub(crate) fn cut(&mut self) -> Option<String> {
        self.typing.as_mut()?.cut()
    }

    pub(crate) fn undo(&mut self) -> bool {
        self.typing.as_mut().is_some_and(Field::undo)
    }

    pub(crate) fn redo(&mut self) -> bool {
        self.typing.as_mut().is_some_and(Field::redo)
    }

    // The list's own keys: it is moved through, picked from and closed.
    fn key_in_the_list(&mut self, key: &KeyInput, held: Modifiers) -> bool {
        let answer = self.list.as_mut().map(|list| list.key(key, held));
        match answer {
            Some(MenuAnswer::Moved) => true,
            Some(MenuAnswer::Picked(index)) => self.pick_in_the_list(index),
            Some(MenuAnswer::Closed) => self.close_the_list(),
            Some(MenuAnswer::Nothing) | None => false,
        }
    }

    pub(crate) const fn list_is_open(&self) -> bool {
        self.list.is_some()
    }

    // True when one was open.
    pub(crate) fn close_the_list(&mut self) -> bool {
        self.list.take().is_some()
    }

    // The one shown at `index` of the list is picked, and the list closes.
    pub(crate) fn pick_in_the_list(&mut self, index: usize) -> bool {
        let Some(list) = self.list.take() else {
            return false;
        };
        let offered = list.offered_at(index);
        if let Some((setting, among_all)) = self.setting_of(list.row()).zip(offered) {
            let outcome = flux_settings::chosen(setting, among_all, &self.has);
            self.act(list.row(), setting, outcome);
        }
        true
    }

    // As many of its rows as there is room for. With room for none it is
    // not drawn, and closes: it would take keys unseen.
    pub(crate) fn fit_the_list(&mut self, in_view: Option<usize>) {
        match (in_view, &mut self.list) {
            (Some(in_view), Some(list)) => list.fit(in_view),
            (None, _) => self.list = None,
            (Some(_), None) => {}
        }
    }

    pub(crate) fn scroll_the_list(&mut self, wheel: Wheel) -> bool {
        let list = self.list.as_mut();
        list.is_some_and(|list| list.scroll(wheel))
    }

    pub(crate) fn point_in_the_list(&mut self, index: usize) -> bool {
        let list = self.list.as_mut();
        list.is_some_and(|list| list.point_at(index))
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

    // Another section is shown, of the same settings.
    fn fill_the_rows(&mut self) {
        self.rows = flux_settings::rows(self.place.section(), &self.has);
    }

    fn setting_of(&self, row: usize) -> Option<Setting> {
        let setting = self.place.rows().get(row).copied();
        if setting.is_none() {
            log::error!(
                "row {row} of the settings page is asked for, and its section has no such row: nothing is done"
            );
        }
        setting
    }

    fn press_in_focus(&mut self, part: Part) {
        if let Some(row) = self.place.focus() {
            self.press_row(row, part);
        }
    }

    // A press on the page. The field of another row is left first; the
    // field pressed on keeps its keys. A list that is open closes, and a
    // press on its own control does no more than that.
    pub(crate) fn press(&mut self, hit: PageHit) {
        let on_the_field = self
            .typing
            .as_ref()
            .is_some_and(|field| hit == PageHit::Row(field.row(), Part::Control));
        if on_the_field {
            return;
        }
        let was_open = self.list.take();
        if was_open.is_some_and(|list| hit == PageHit::Row(list.row(), Part::Control)) {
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
        let Some(setting) = self.setting_of(row) else {
            return;
        };
        let outcome = flux_settings::pressed(setting, part, &self.has);
        self.act(row, setting, outcome);
    }

    // What the model says a press or a pick on a row asks for.
    fn act(&mut self, row: usize, setting: Setting, outcome: Outcome) {
        match outcome {
            Outcome::Nothing => {}
            Outcome::Set(change) => self.asked.push(Asked::Set(change)),
            Outcome::Refused(why) => self.asked.push(Asked::Refused(why)),
            Outcome::Edit(text) => {
                // A number or a color's code is opened whole, to be typed
                // over.
                let mut field = Field::holding(row, &text);
                field.select_all();
                self.typing = Some(field);
            }
            Outcome::Choose => {
                self.list = List::open(row, setting, &self.has);
                if self.list.is_none() {
                    let why = format!("{}: there is nothing to pick from yet", setting.label());
                    self.asked.push(Asked::Refused(why));
                }
            }
        }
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
