use std::borrow::Cow;

use flux_input::{KeyInput, Modifiers, Wheel};
use flux_settings::{Choice, Has, Setting};
use flux_views::{Menu, MenuAnswer, MenuKind, MenuRow, MenuRows, MenuTone, OpenMenu};

use crate::constants::CHOICE_ICON;

// The list open under the control of one of the settings page's rows: what
// it offers, and which of them the keys are on. What picking one does is
// the model's to say (`flux_settings::chosen`), and the page's to ask for.
#[derive(Debug)]
pub(super) struct List {
    // The row it is of, by its place in the section.
    row: usize,
    menu: Menu,
    choices: Choices,
}

#[derive(Debug, PartialEq, Eq)]
struct Choices(Vec<Choice>);

impl MenuRows for Choices {
    fn count(&self) -> usize {
        self.0.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow> {
        let choice = self.0.get(index)?;
        Some(MenuRow {
            icon: CHOICE_ICON,
            name: choice.says.clone(),
            typed: 0,
            says: Cow::Borrowed(""),
            tone: if choice.is_current {
                MenuTone::Current
            } else {
                MenuTone::Plain
            },
        })
    }
}

impl List {
    // With the keys on the one the window has. None where the row offers
    // nothing.
    pub(super) fn open(row: usize, setting: Setting, has: &Has) -> Option<Self> {
        let choices = flux_settings::choices(setting, has);
        if choices.is_empty() {
            return None;
        }
        let current = choices.iter().position(|choice| choice.is_current);
        Some(Self {
            row,
            menu: Menu::at(current.unwrap_or(0)),
            choices: Choices(choices),
        })
    }

    pub(super) const fn row(&self) -> usize {
        self.row
    }

    pub(super) fn shown(&self) -> (usize, OpenMenu<'_>) {
        let open = OpenMenu {
            menu: &self.menu,
            rows: &self.choices,
            kind: MenuKind::Hung,
            detail: None,
        };
        (self.row, open)
    }

    // What the window has is told again: the list may offer other things
    // now. False where it offers none, and is to close.
    pub(super) fn told(&mut self, setting: Setting, has: &Has) -> bool {
        self.choices = Choices(flux_settings::choices(setting, has));
        !self.choices.0.is_empty()
    }

    pub(super) fn key(&mut self, key: &KeyInput, held: Modifiers) -> MenuAnswer {
        self.menu.key(key, held, self.choices.0.len())
    }

    pub(super) fn fit(&mut self, in_view: usize) {
        self.menu.fit(in_view, self.choices.0.len());
    }

    pub(super) fn scroll(&mut self, wheel: Wheel) -> bool {
        self.menu.scroll(wheel, self.choices.0.len())
    }
}
