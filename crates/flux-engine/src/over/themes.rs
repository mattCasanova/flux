use std::cmp::Reverse;
use std::fmt::{self, Debug, Formatter};
use std::sync::Arc;

use flux_keys::{Rank, rank};
use flux_theme::{Theme, ThemeListed};
use flux_views::{Menu, MenuRow, MenuRows, MenuTone};

use super::Did;
use crate::constants::{NOTHING_MATCHES, THEME_IN_USE, THEMES_ICON, THEMES_TITLE};

// The old Flux's theme picker: every theme there is, and the window in the
// colors of the one chosen for as long as this is open. The window's own
// theme is not changed until one is picked, so closing it any other way
// puts nothing back.
pub(super) struct ThemePicker {
    pub(super) looked_for: String,
    all: Arc<[ThemeListed]>,
    // Those found, each by its place among all, the nearest first.
    found: Vec<usize>,
    // The one the window is on, as the settings file names it.
    in_use: String,
    // Until a row is moved to or a letter typed the window keeps its own
    // colors: the theme in use may be in no list, and opening this must
    // change nothing.
    is_touched: bool,
    pub(super) title: String,
    pub(super) menu: Menu,
}

// It holds what was typed.
impl Debug for ThemePicker {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("ThemePicker(hidden)")
    }
}

impl ThemePicker {
    // The row of the theme in use is chosen, where it is listed.
    pub(super) fn open(all: &Arc<[ThemeListed]>, in_use: &str) -> Self {
        let mut picker = Self {
            looked_for: String::new(),
            all: Arc::clone(all),
            found: Vec::new(),
            in_use: in_use.to_owned(),
            is_touched: false,
            title: String::new(),
            menu: Menu::default(),
        };
        picker.find();
        picker.choose(in_use);
        picker
    }

    // The first found is chosen: it is the nearest to what was typed.
    pub(super) fn look_for(&mut self, looked_for: String) {
        self.looked_for = looked_for;
        self.find();
        self.menu = Menu::default();
        self.is_touched = true;
    }

    pub(super) const fn moved(&mut self) {
        self.is_touched = true;
    }

    // The themes folder changed while this is open. What was typed stays,
    // and so does the row chosen where its theme is still there.
    pub(super) fn listed(&mut self, all: &Arc<[ThemeListed]>) {
        let chosen = self.chosen().map(|theme| theme.name.clone());
        self.all = Arc::clone(all);
        self.find();
        match chosen {
            Some(name) => self.choose(&name),
            None => self.menu = Menu::default(),
        }
    }

    // The colors the window is shown in while this is open. None is its
    // own.
    pub(super) fn previewed(&self) -> Option<&Theme> {
        let chosen = self.chosen().filter(|_| self.is_touched)?;
        Some(&chosen.theme)
    }

    // What a pick of this row does. None where there is no such row. The
    // theme in use is kept by closing: the file names it already.
    pub(super) fn pick(&self, row: usize) -> Option<Did> {
        let theme = self.at(row)?;
        Some(if self.is_in_use(theme) {
            Did::Closed
        } else {
            Did::Kept(theme.name.clone())
        })
    }

    fn at(&self, row: usize) -> Option<&ThemeListed> {
        self.all.get(*self.found.get(row)?)
    }

    fn chosen(&self) -> Option<&ThemeListed> {
        self.at(self.menu.chosen())
    }

    fn is_in_use(&self, theme: &ThemeListed) -> bool {
        theme.name.eq_ignore_ascii_case(&self.in_use)
    }

    fn choose(&mut self, name: &str) {
        let named = |nth: &usize| {
            let theme = self.all.get(*nth);
            theme.is_some_and(|theme| theme.name.eq_ignore_ascii_case(name))
        };
        let row = self.found.iter().position(named);
        self.menu = Menu::at(row.unwrap_or(0));
    }

    // Either name will do, the one shown or the one the file takes: the old
    // Flux's.
    fn find(&mut self) {
        let typed = self.looked_for.trim();
        self.found = if typed.is_empty() {
            (0..self.all.len()).collect()
        } else {
            let nearest = |theme: &ThemeListed| -> Option<Rank> {
                rank(typed, &theme.title).max(rank(typed, &theme.name))
            };
            let all = self.all.iter().enumerate();
            let mut ranked: Vec<(Reverse<Rank>, usize)> = all
                .filter_map(|(nth, theme)| Some((Reverse(nearest(theme)?), nth)))
                .collect();
            ranked.sort_unstable();
            ranked.into_iter().map(|(_, nth)| nth).collect()
        };
        self.title = if self.found.is_empty() {
            format!("{THEMES_TITLE} \u{b7} {NOTHING_MATCHES}")
        } else {
            THEMES_TITLE.to_owned()
        };
    }
}

impl MenuRows for ThemePicker {
    fn count(&self) -> usize {
        self.found.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow> {
        let theme = self.at(index)?;
        let (says, tone) = if self.is_in_use(theme) {
            (THEME_IN_USE, MenuTone::Current)
        } else {
            ("", MenuTone::Plain)
        };
        Some(MenuRow {
            icon: Some(THEMES_ICON),
            name: theme.title.clone(),
            typed: 0,
            says: says.into(),
            tone,
        })
    }
}
