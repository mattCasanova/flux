use std::fmt::{self, Debug, Formatter};

use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_keys::{Action, Chord, Keymap, found};
use flux_views::{Choices, Menu, MenuAnswer, MenuRow, MenuRows, MenuTone, Over as Shown};

use crate::constants::{NOTHING_MATCHES, PALETTE_ICON, PALETTE_TITLE};

// What lies over the whole window, one thing at most: the old Flux's command
// palette, where an action is picked by its name, or its sheet of the keys
// that run each. While either is open it has the keys and the pointer.
#[derive(Debug, Default)]
pub(crate) struct Over {
    open: Option<Open>,
}

#[derive(Debug)]
enum Open {
    Palette(Palette),
    Sheet,
}

struct Palette {
    looked_for: String,
    // What that finds, each with the keys that run it now.
    rows: Vec<(Action, String)>,
    title: String,
    menu: Menu,
}

// It holds what was typed.
impl Debug for Palette {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("Palette(hidden)")
    }
}

// What a key or a press did there, for the router to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Did {
    Nothing,
    Changed,
    Closed,
    // It closed, and this is to run.
    Picked(Action),
}

impl Over {
    pub(crate) const fn is_open(&self) -> bool {
        self.open.is_some()
    }

    // True where it was open.
    pub(crate) fn close(&mut self) -> bool {
        self.open.take().is_some()
    }

    // The palette opens over the sheet, and closes where it is open already.
    pub(crate) fn toggle_palette(&mut self, keymap: &Keymap) {
        self.open = match self.open {
            Some(Open::Palette(_)) => None,
            Some(Open::Sheet) | None => Some(Open::Palette(Palette::of(String::new(), keymap))),
        };
    }

    pub(crate) fn toggle_sheet(&mut self) {
        self.open = match self.open {
            Some(Open::Sheet) => None,
            Some(Open::Palette(_)) | None => Some(Open::Sheet),
        };
    }

    // Every key is its own while it is open, so none is typed unseen at what
    // is under it.
    pub(crate) fn key(&mut self, key: &KeyInput, held: Modifiers, keymap: &Keymap) -> Did {
        if key.press != Press::Pressed {
            return Did::Nothing;
        }
        // With no row a menu reads no key, and this one must still close.
        if key.logical == Key::Named(NamedKey::Escape) {
            return self.closed();
        }
        let Some(Open::Palette(palette)) = &mut self.open else {
            return Did::Nothing;
        };
        match palette.menu.key(key, held, palette.rows.len()) {
            MenuAnswer::Moved => Did::Changed,
            MenuAnswer::Closed => self.closed(),
            MenuAnswer::Picked(row) => self.pick(row),
            MenuAnswer::Nothing => palette.key(key, held, keymap),
        }
    }

    // What an input method made, or a paste, is looked for with the rest.
    pub(crate) fn typed(&mut self, text: &str, keymap: &Keymap) -> bool {
        let Some(Open::Palette(palette)) = &mut self.open else {
            return false;
        };
        let in_a_line: String = text.chars().filter(|typed| !typed.is_control()).collect();
        !in_a_line.is_empty() && {
            palette.look_for(format!("{}{in_a_line}", palette.looked_for), keymap);
            true
        }
    }

    // By its number, as a press on it does.
    pub(crate) fn pick(&mut self, row: usize) -> Did {
        let Some(Open::Palette(palette)) = &self.open else {
            return Did::Nothing;
        };
        let Some((action, _)) = palette.rows.get(row) else {
            return Did::Nothing;
        };
        let picked = Did::Picked(*action);
        self.open = None;
        picked
    }

    fn closed(&mut self) -> Did {
        if self.close() {
            Did::Closed
        } else {
            Did::Nothing
        }
    }

    pub(crate) fn scroll(&mut self, wheel: Wheel) -> bool {
        match &mut self.open {
            Some(Open::Palette(palette)) => palette.menu.scroll(wheel, palette.rows.len()),
            Some(Open::Sheet) | None => false,
        }
    }

    // Whether it has a list, whose rows are to be fitted to its room.
    pub(crate) const fn has_a_list(&self) -> bool {
        matches!(self.open, Some(Open::Palette(_)))
    }

    pub(crate) fn fit(&mut self, in_view: usize) {
        if let Some(Open::Palette(palette)) = &mut self.open {
            palette.menu.fit(in_view, palette.rows.len());
        }
    }

    pub(crate) fn shown(&self) -> Option<Shown<'_>> {
        Some(match self.open.as_ref()? {
            Open::Sheet => Shown::Sheet,
            Open::Palette(palette) => Shown::Choices(Choices {
                menu: &palette.menu,
                rows: palette,
                title: &palette.title,
                looked_for: &palette.looked_for,
            }),
        })
    }
}

impl Palette {
    fn of(looked_for: String, keymap: &Keymap) -> Self {
        let rows: Vec<(Action, String)> = found(&looked_for)
            .into_iter()
            .map(|action| {
                let keys = keymap.chord_for(action);
                (action, keys.map_or_default(Chord::to_label))
            })
            .collect();
        let title = if rows.is_empty() {
            format!("{PALETTE_TITLE} \u{b7} {NOTHING_MATCHES}")
        } else {
            PALETTE_TITLE.to_owned()
        };
        Self {
            looked_for,
            rows,
            title,
            menu: Menu::default(),
        }
    }

    // The first found is chosen: it is the nearest to what was typed.
    fn look_for(&mut self, looked_for: String, keymap: &Keymap) {
        *self = Self::of(looked_for, keymap);
    }

    fn key(&mut self, key: &KeyInput, held: Modifiers, keymap: &Keymap) -> Did {
        if key.logical == Key::Named(NamedKey::Backspace) {
            let mut looked_for = self.looked_for.clone();
            return if looked_for.pop().is_some() {
                self.look_for(looked_for, keymap);
                Did::Changed
            } else {
                Did::Nothing
            };
        }
        let is_text = |text: &&str| !text.is_empty() && !text.chars().any(char::is_control);
        let text = key.text.as_deref().filter(is_text);
        let Some(text) = text.filter(|_| !held.control && !held.super_key) else {
            return Did::Nothing;
        };
        self.look_for(format!("{}{text}", self.looked_for), keymap);
        Did::Changed
    }
}

impl MenuRows for Palette {
    fn count(&self) -> usize {
        self.rows.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow> {
        let (action, keys) = self.rows.get(index)?;
        Some(MenuRow {
            icon: PALETTE_ICON,
            name: action.label().to_owned(),
            typed: 0,
            says: keys.clone().into(),
            tone: MenuTone::Plain,
        })
    }
}
