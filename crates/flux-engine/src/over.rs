use std::fmt::{self, Debug, Formatter};
use std::sync::Arc;

use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_keys::{Action, Chord, Keymap, found};
use flux_math::Rect;
use flux_theme::{Theme, ThemeListed};
use flux_views::{Choices, Hung, Menu, MenuAnswer, MenuRow, MenuRows, MenuTone, Over as Shown};

use self::hung::{HungMenu, Offers};
use self::themes::ThemePicker;
use crate::constants::{NOTHING_MATCHES, PALETTE_ICON, PALETTE_TITLE};

mod hung;
mod themes;

pub(crate) use self::hung::{Deed, Offer, Thing};

// What lies over the whole window, one thing at most: the old Flux's command
// palette, where an action is picked by its name, its list of themes, its
// sheet of the keys that run each action, or the menu of one tab or block.
// While one is open it has the keys and the pointer.
#[derive(Debug, Default)]
pub(crate) struct Over {
    open: Option<Open>,
}

#[derive(Debug)]
enum Open {
    Palette(Palette),
    Themes(ThemePicker),
    Sheet,
    Hung(HungMenu),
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Did {
    Nothing,
    Changed,
    Closed,
    // It closed, and this is to run.
    Picked(Action),
    // It closed, and the window is to stay on this theme, by the name the
    // settings file takes.
    Kept(String),
    // It closed, and this is to be done to the thing it was the menu of.
    Deed(Deed),
}

impl Over {
    pub(crate) const fn is_open(&self) -> bool {
        self.open.is_some()
    }

    // True where it was open.
    pub(crate) fn close(&mut self) -> bool {
        self.open.take().is_some()
    }

    // Each opens over another, and closes where it is open already.
    pub(crate) fn toggle_palette(&mut self, keymap: &Keymap) {
        self.open = match self.open {
            Some(Open::Palette(_)) => None,
            Some(Open::Sheet | Open::Themes(_) | Open::Hung(_)) | None => {
                Some(Open::Palette(Palette::of(String::new(), keymap)))
            }
        };
    }

    pub(crate) fn toggle_themes(&mut self, all: &Arc<[ThemeListed]>, in_use: &str) {
        self.open = match self.open {
            Some(Open::Themes(_)) => None,
            Some(Open::Sheet | Open::Palette(_) | Open::Hung(_)) | None => {
                Some(Open::Themes(ThemePicker::open(all, in_use)))
            }
        };
    }

    pub(crate) fn toggle_sheet(&mut self) {
        self.open = match self.open {
            Some(Open::Sheet) => None,
            Some(Open::Palette(_) | Open::Themes(_) | Open::Hung(_)) | None => Some(Open::Sheet),
        };
    }

    // The menu of one thing, over whatever else was open: its rows part by
    // part, with a line between two. With nothing to offer none opens, and
    // what was open stays. True when it opened.
    pub(crate) fn hang(&mut self, of: Thing, parts: Vec<Vec<Offer>>, from: Rect) -> bool {
        let rows = Offers::of(parts);
        if rows.rows.is_empty() {
            return false;
        }
        self.open = Some(Open::Hung(HungMenu {
            menu: Menu::default(),
            rows,
            from,
            of,
        }));
        true
    }

    // What the menu that is open is of. None while none is.
    pub(crate) const fn hung_of(&self) -> Option<Thing> {
        match &self.open {
            Some(Open::Hung(hung)) => Some(hung.of),
            Some(Open::Palette(_) | Open::Themes(_) | Open::Sheet) | None => None,
        }
    }

    // A thing's menu closes where the rest stay: as the window loses the
    // keyboard or changes its size, and as its thing goes. True where one
    // was open.
    pub(crate) fn close_what_is_hung(&mut self) -> bool {
        self.hung_of().is_some() && self.close()
    }

    // The colors the window is shown in while the list of themes is open
    // on one. None is its own.
    pub(crate) fn previewed(&self) -> Option<&Theme> {
        match &self.open {
            Some(Open::Themes(picker)) => picker.previewed(),
            Some(Open::Palette(_) | Open::Sheet | Open::Hung(_)) | None => None,
        }
    }

    // The themes there are changed. True where a list of them is open.
    pub(crate) fn themes_listed(&mut self, all: &Arc<[ThemeListed]>) -> bool {
        let Some(Open::Themes(picker)) = &mut self.open else {
            return false;
        };
        picker.listed(all);
        true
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
        let Some((menu, count)) = self.list() else {
            return Did::Nothing;
        };
        match menu.key(key, held, count) {
            MenuAnswer::Moved => {
                if let Some(Open::Themes(picker)) = &mut self.open {
                    picker.moved();
                }
                Did::Changed
            }
            MenuAnswer::Closed => self.closed(),
            MenuAnswer::Picked(row) => self.pick(row),
            MenuAnswer::Nothing => match self.with_the_key(key, held) {
                Some(looked_for) => self.look_for(looked_for, keymap),
                None => Did::Nothing,
            },
        }
    }

    // What an input method made, or a paste, is looked for with the rest.
    pub(crate) fn typed(&mut self, text: &str, keymap: &Keymap) -> bool {
        let Some(looked_for) = self.looked_for() else {
            return false;
        };
        let in_a_line: String = text.chars().filter(|typed| !typed.is_control()).collect();
        !in_a_line.is_empty() && {
            let _changed = self.look_for(format!("{looked_for}{in_a_line}"), keymap);
            true
        }
    }

    // By its number, as a press on it does. It closes where there is such a
    // row.
    pub(crate) fn pick(&mut self, row: usize) -> Did {
        let did = match &self.open {
            Some(Open::Palette(palette)) => {
                let action = palette.rows.get(row).map(|(action, _)| *action);
                action.map(Did::Picked)
            }
            Some(Open::Themes(picker)) => picker.pick(row),
            Some(Open::Hung(hung)) => {
                let offer = hung.rows.rows.get(row);
                offer.map(|offer| Did::Deed(offer.deed.clone()))
            }
            Some(Open::Sheet) | None => None,
        };
        let Some(did) = did else {
            return Did::Nothing;
        };
        self.open = None;
        did
    }

    // The menu of the list that is open, and how many rows it has.
    fn list(&mut self) -> Option<(&mut Menu, usize)> {
        match &mut self.open {
            Some(Open::Palette(palette)) => Some((&mut palette.menu, palette.rows.len())),
            Some(Open::Themes(picker)) => {
                let count = picker.count();
                Some((&mut picker.menu, count))
            }
            Some(Open::Hung(hung)) => Some((&mut hung.menu, hung.rows.rows.len())),
            Some(Open::Sheet) | None => None,
        }
    }

    fn looked_for(&self) -> Option<&str> {
        match &self.open {
            Some(Open::Palette(palette)) => Some(&palette.looked_for),
            Some(Open::Themes(picker)) => Some(&picker.looked_for),
            // Its rows are few, and are not searched.
            Some(Open::Sheet | Open::Hung(_)) | None => None,
        }
    }

    fn look_for(&mut self, looked_for: String, keymap: &Keymap) -> Did {
        match &mut self.open {
            Some(Open::Palette(palette)) => palette.look_for(looked_for, keymap),
            Some(Open::Themes(picker)) => picker.look_for(looked_for),
            Some(Open::Sheet | Open::Hung(_)) | None => return Did::Nothing,
        }
        Did::Changed
    }

    // What is looked for once this key is typed in the list's field. None
    // where the key changes nothing there.
    fn with_the_key(&self, key: &KeyInput, held: Modifiers) -> Option<String> {
        let mut looked_for = self.looked_for()?.to_owned();
        if key.logical == Key::Named(NamedKey::Backspace) {
            return looked_for.pop().map(|_| looked_for);
        }
        let is_text = |text: &&str| !text.is_empty() && !text.chars().any(char::is_control);
        let text = key.text.as_deref().filter(is_text);
        let text = text.filter(|_| !held.control && !held.super_key)?;
        looked_for.push_str(text);
        Some(looked_for)
    }

    fn closed(&mut self) -> Did {
        if self.close() {
            Did::Closed
        } else {
            Did::Nothing
        }
    }

    // The pointer moved onto a row of its list: that row is the one chosen,
    // and a theme pointed at is seen in the window as one moved to by a key
    // is. True when it was another row.
    pub(crate) fn point_at(&mut self, row: usize) -> bool {
        let moved = self
            .list()
            .is_some_and(|(menu, count)| menu.point_at(row, count));
        if let (true, Some(Open::Themes(picker))) = (moved, &mut self.open) {
            picker.moved();
        }
        moved
    }

    pub(crate) fn scroll(&mut self, wheel: Wheel) -> bool {
        self.list()
            .is_some_and(|(menu, count)| menu.scroll(wheel, count))
    }

    // Whether it has a list, whose rows are to be fitted to its room.
    pub(crate) const fn has_a_list(&self) -> bool {
        matches!(
            self.open,
            Some(Open::Palette(_) | Open::Themes(_) | Open::Hung(_))
        )
    }

    pub(crate) fn fit(&mut self, in_view: usize) {
        if let Some((menu, count)) = self.list() {
            menu.fit(in_view, count);
        }
    }

    pub(crate) fn shown(&self) -> Option<Shown<'_>> {
        Some(match self.open.as_ref()? {
            Open::Sheet => Shown::Sheet,
            Open::Hung(hung) => Shown::Hung(Hung {
                menu: &hung.menu,
                rows: &hung.rows,
                from: hung.from,
            }),
            Open::Palette(palette) => Shown::Choices(Choices {
                menu: &palette.menu,
                rows: palette,
                title: &palette.title,
                looked_for: &palette.looked_for,
                shows_through: false,
            }),
            // The window under it is what is being chosen.
            Open::Themes(picker) => Shown::Choices(Choices {
                menu: &picker.menu,
                rows: picker,
                title: &picker.title,
                looked_for: &picker.looked_for,
                shows_through: true,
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
}

impl MenuRows for Palette {
    fn count(&self) -> usize {
        self.rows.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow> {
        let (action, keys) = self.rows.get(index)?;
        Some(MenuRow {
            icon: Some(PALETTE_ICON),
            name: action.label().to_owned(),
            typed: 0,
            says: keys.clone().into(),
            tone: MenuTone::Plain,
        })
    }
}
