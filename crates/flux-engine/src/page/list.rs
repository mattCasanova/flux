use std::borrow::Cow;

use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_settings::{Choice, Has, Setting};
use flux_views::{Menu, MenuAnswer, MenuKind, MenuRow, MenuRows, MenuSearch, MenuTone, OpenMenu};

use crate::constants::{CHOICE_ICON, LIST_KEYS, LIST_PLACEHOLDER, LIST_SEARCHED_PAST};

// The list open under the control of one of the settings page's rows: what
// it offers, and which of them the keys are on. What picking one does is
// the model's to say (`flux_settings::chosen`), and the page's to ask for.
// One too long to look through is searched: what is typed while it is open
// leaves the rows that have it in them.
pub(super) struct List {
    // The row it is of, by its place in the section.
    row: usize,
    menu: Menu,
    // All the row offers, in the model's order.
    offered: Vec<Choice>,
    // None of a list short enough to see whole.
    looked_for: Option<String>,
    found: Found,
}

// It holds what was typed.
impl std::fmt::Debug for List {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("List")
            .field("row", &self.row)
            .field("offered", &self.offered.len())
            .field("found", &self.found.0.len())
            .finish_non_exhaustive()
    }
}

// Those of what is offered that are shown, each by its place among them
// all: the model is asked for one by that.
#[derive(Debug, PartialEq, Eq)]
struct Found(Vec<(usize, Choice)>);

impl Found {
    // Whatever the capitals, anywhere in what a row says.
    fn among(offered: &[Choice], looked_for: Option<&str>) -> Self {
        let wanted = looked_for.unwrap_or_default().to_lowercase();
        let has_it = |choice: &Choice| choice.says.to_lowercase().contains(&wanted);
        let each = offered.iter().enumerate();
        Self(
            each.filter(|(_, choice)| has_it(choice))
                .map(|(index, choice)| (index, choice.clone()))
                .collect(),
        )
    }
}

impl MenuRows for Found {
    fn count(&self) -> usize {
        self.0.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow> {
        let (_, choice) = self.0.get(index)?;
        Some(MenuRow {
            icon: Some(CHOICE_ICON),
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
        let offered = flux_settings::choices(setting, has);
        if offered.is_empty() {
            return None;
        }
        let current = offered.iter().position(|choice| choice.is_current);
        let looked_for = (offered.len() > LIST_SEARCHED_PAST).then(String::new);
        Some(Self {
            row,
            menu: Menu::at(current.unwrap_or(0)),
            found: Found::among(&offered, None),
            offered,
            looked_for,
        })
    }

    pub(super) const fn row(&self) -> usize {
        self.row
    }

    pub(super) fn shown(&self) -> (usize, OpenMenu<'_>) {
        let kind = match &self.looked_for {
            None => MenuKind::Hung,
            Some(looked_for) => MenuKind::Searched {
                keys: LIST_KEYS,
                search: MenuSearch {
                    looked_for,
                    placeholder: LIST_PLACEHOLDER,
                },
            },
        };
        let open = OpenMenu {
            menu: &self.menu,
            rows: &self.found,
            kind,
            detail: None,
        };
        (self.row, open)
    }

    // Where among all the row offers the one shown at `index` is: what the
    // model is asked for it by. None where so many are not shown.
    pub(super) fn offered_at(&self, index: usize) -> Option<usize> {
        self.found.0.get(index).map(|(among_all, _)| *among_all)
    }

    // What the window has is told again: the list may offer other things
    // now. False where it offers none, and is to close.
    pub(super) fn told(&mut self, setting: Setting, has: &Has) -> bool {
        self.offered = flux_settings::choices(setting, has);
        self.found = Found::among(&self.offered, self.looked_for.as_deref());
        !self.offered.is_empty()
    }

    // The menu's own keys first, and what is no key of its is typed into
    // the search of a list that has one.
    pub(super) fn key(&mut self, key: &KeyInput, held: Modifiers) -> MenuAnswer {
        let answer = self.menu.key(key, held, self.found.0.len());
        if answer != MenuAnswer::Nothing {
            return answer;
        }
        // A menu with no row takes no key, and one searched down to none
        // is still there to close.
        let is_escape = key.logical == Key::Named(NamedKey::Escape);
        if is_escape && key.press == Press::Pressed && held == Modifiers::default() {
            return MenuAnswer::Closed;
        }
        if self.typed(key, held) {
            MenuAnswer::Moved
        } else {
            MenuAnswer::Nothing
        }
    }

    // True when what is looked for is other than it was. The first found
    // is chosen then: it is the nearest to what was typed.
    fn typed(&mut self, key: &KeyInput, held: Modifiers) -> bool {
        let Some(looked_for) = &mut self.looked_for else {
            return false;
        };
        if key.press != Press::Pressed {
            return false;
        }
        if key.logical == Key::Named(NamedKey::Backspace) {
            if looked_for.pop().is_none() {
                return false;
            }
        } else {
            let is_text = |text: &&str| !text.is_empty() && !text.chars().any(char::is_control);
            let text = key.text.as_deref().filter(is_text);
            let Some(text) = text.filter(|_| !held.control && !held.super_key) else {
                return false;
            };
            looked_for.push_str(text);
        }
        self.found = Found::among(&self.offered, self.looked_for.as_deref());
        self.menu = Menu::at(0);
        true
    }

    pub(super) fn fit(&mut self, in_view: usize) {
        self.menu.fit(in_view, self.found.0.len());
    }

    pub(super) fn scroll(&mut self, wheel: Wheel) -> bool {
        self.menu.scroll(wheel, self.found.0.len())
    }

    pub(super) const fn point_at(&mut self, index: usize) -> bool {
        self.menu.point_at(index, self.found.0.len())
    }
}
