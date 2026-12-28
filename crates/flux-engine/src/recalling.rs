use std::fmt::{self, Debug, Formatter};
use std::time::SystemTime;

use flux_drawlist::Icon;
use flux_history::{Entry, History, ago, holding};
use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_views::{
    BoxKey, BoxMenu, InputBox, Menu, MenuKind, MenuRow, MenuRows, MenuSearch, MenuStands, MenuTone,
    OpenMenu, control_letter,
};

use crate::constants::{
    A_LINE_END, HISTORY_KEYS, HISTORY_TITLE, NOTHING_MATCHES, SEARCH_KEYS, TYPE_TO_SEARCH,
};
use crate::history::seconds;

// The commands run before as a list over a pane's box, while the box walks
// through them (Up), or while they are searched (Ctrl+R): the old Flux's
// panel. The box shows the command chosen, holds what was being typed, and
// says when the walk is over, whatever ended it: the list is there no longer.
// A search has the keys that type, and the box's own are for the rest.
#[derive(Default)]
pub(crate) struct Recalling {
    list: Option<List>,
}

struct List {
    // While they are searched, what for.
    looked_for: Option<String>,
    all: Vec<(usize, Entry)>,
    // The first place and the end of the history that `all` is of.
    all_of: (usize, usize),
    // The rows, as places in `all`.
    those: Vec<usize>,
    title: String,
    menu: Menu,
    // By the calendar, at the last key.
    now: Option<u64>,
    // There is no room for a row of it.
    is_hidden: bool,
}

// What the box lends with a key.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lent<'a> {
    pub(crate) history: &'a History,
    pub(crate) date: SystemTime,
}

// It is all what a person ran, or looks for.
impl Debug for Recalling {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

impl Debug for List {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

impl Recalling {
    // None where the key is the box's to have, as it has every other.
    pub(crate) fn key(
        &mut self,
        key: &KeyInput,
        held: Modifiers,
        input_box: &mut InputBox,
        lent: Lent<'_>,
    ) -> Option<BoxKey> {
        if !input_box.is_walking() {
            self.list = None;
        }
        if key.press != Press::Pressed || input_box.is_composing() {
            return None;
        }
        if self.is_searching(input_box) {
            return self.key_in_a_search(key, held, input_box);
        }
        // An Enter in a walk is the box's, which runs the command walked to at
        // the first press, as the old Flux did (Matt, 2026-12-25).
        (control_letter(key, held) == Some('r')).then(|| {
            self.begin_a_search(input_box, lent);
            BoxKey::WalkBegins { is_edited: true }
        })
    }

    pub(crate) fn is_searching(&self, input_box: &InputBox) -> bool {
        let list = self.list.as_ref().filter(|_| input_box.is_walking());
        list.is_some_and(|list| list.looked_for.is_some())
    }

    // What was being typed is looked for first, but not a command walked to.
    fn begin_a_search(&mut self, input_box: &mut InputBox, lent: Lent<'_>) {
        let looked_for = if input_box.is_walking() {
            String::new()
        } else {
            input_box.text().to_owned()
        };
        let list = self.list.insert(List::of(lent));
        list.look_for(looked_for, input_box);
    }

    // The old Flux's keys. Any other ends the search with the command in the
    // box, and is then the box's: so an Enter runs the command found.
    fn key_in_a_search(
        &mut self,
        key: &KeyInput,
        held: Modifiers,
        input_box: &mut InputBox,
    ) -> Option<BoxKey> {
        let list = self.list.as_mut()?;
        list.is_hidden = false;
        let is_ctrl_r = control_letter(key, held) == Some('r');
        let is_moved = match &key.logical {
            _ if is_ctrl_r => list.goes_to(list.menu.chosen().checked_sub(1), input_box),
            Key::Named(NamedKey::ArrowUp) => {
                list.goes_to(list.menu.chosen().checked_sub(1), input_box)
            }
            Key::Named(NamedKey::ArrowDown) => {
                list.goes_to(list.menu.chosen().checked_add(1), input_box)
            }
            // Held since they did something else.
            Key::Named(NamedKey::Escape | NamedKey::Enter) if key.repeat => false,
            Key::Named(NamedKey::Escape) => input_box.leave_the_walk(),
            // Where nothing matches the box shows what is looked for, which
            // is no command anyone asked for: it is not run.
            Key::Named(NamedKey::Enter) if input_box.stood_on().is_none() => {
                input_box.leave_the_walk()
            }
            Key::Named(NamedKey::Backspace) => {
                let mut looked_for = list.looked_for.clone().unwrap_or_default();
                looked_for.pop().is_some() && list.look_for(looked_for, input_box)
            }
            Key::Dead(_) => false,
            Key::Named(named) if is_a_modifier(*named) => false,
            _ => {
                let Some(text) = typed(key, held) else {
                    let _was_walking = input_box.keep_what_is_stood_on();
                    return None;
                };
                list.look_for_more(text, input_box)
            }
        };
        Some(if is_moved {
            BoxKey::Edited
        } else {
            BoxKey::Nothing
        })
    }

    // What an input method made, in a search.
    pub(crate) fn composed(&mut self, text: &str, input_box: &mut InputBox) -> bool {
        let list = self.list.as_mut();
        list.is_some_and(|list| list.look_for_more(text, input_box))
    }

    // After a key the box had: the list is as far as the box has walked. A search
    // moves by its own keys, and the box is still told of one let go.
    pub(crate) fn follow(&mut self, input_box: &InputBox, lent: Lent<'_>) {
        if self.is_searching(input_box) {
            return;
        }
        let Some(place) = input_box.stood_on() else {
            self.list = None;
            return;
        };
        let is_of = (lent.history.first(), lent.history.end());
        let list = match self.list.take() {
            Some(list) if list.all_of == is_of => list,
            Some(List { menu, .. }) => List {
                menu,
                ..List::of(lent)
            },
            None => List::of(lent),
        };
        let list = self.list.insert(list);
        list.is_hidden = false;
        list.now = seconds(lent.date);
        list.menu.choose(list.row_of(place));
    }

    pub(crate) const fn hide(&mut self) {
        if let Some(list) = &mut self.list {
            list.is_hidden = true;
        }
    }

    pub(crate) const fn show(&mut self) {
        if let Some(list) = &mut self.list {
            list.is_hidden = false;
        }
    }

    fn shown(&self, input_box: &InputBox) -> Option<&List> {
        let list = self.list.as_ref()?;
        (input_box.is_walking() && !list.is_hidden).then_some(list)
    }

    pub(crate) fn menu(&self, input_box: &InputBox) -> Option<BoxMenu<'_>> {
        let list = self.shown(input_box)?;
        let keys = if list.looked_for.is_some() {
            SEARCH_KEYS
        } else {
            HISTORY_KEYS
        };
        Some(BoxMenu {
            open: OpenMenu {
                menu: &list.menu,
                rows: list,
                kind: MenuKind::Titled {
                    title: &list.title,
                    keys,
                    search: list.looked_for.as_deref().map(|looked_for| MenuSearch {
                        looked_for,
                        placeholder: TYPE_TO_SEARCH,
                    }),
                },
                detail: None,
            },
            at: MenuStands::OverTheBox,
        })
    }

    pub(crate) fn fit(&mut self, in_view: usize) {
        if let Some(list) = &mut self.list {
            list.menu.fit(in_view, list.those.len());
        }
    }

    // By its number, as a press on it does.
    pub(crate) fn pick(&mut self, row: usize, input_box: &mut InputBox) -> bool {
        let list = self.list.as_mut();
        list.is_some_and(|list| list.goes_to(Some(row), input_box))
            && input_box.keep_what_is_stood_on()
    }

    // The pointer moved onto a row: it is the one chosen, and the box has
    // its command, as when a key goes there.
    pub(crate) fn point_at(&mut self, row: usize, input_box: &mut InputBox) -> bool {
        let Some(list) = &mut self.list else {
            return false;
        };
        if row == list.menu.chosen() {
            return false;
        }
        let _is_shown = list.goes_to(Some(row), input_box);
        list.menu.chosen() == row
    }

    // The command chosen stays in view, so the box may have another.
    pub(crate) fn scroll(&mut self, wheel: Wheel, input_box: &mut InputBox) -> bool {
        let Some(list) = &mut self.list else {
            return false;
        };
        let is_scrolled = list.menu.scroll(wheel, list.those.len());
        if is_scrolled {
            let _is_another = list.goes_to(Some(list.menu.chosen()), input_box);
        }
        is_scrolled
    }
}

impl List {
    // All of them, with the newest chosen.
    fn of(Lent { history, date }: Lent<'_>) -> Self {
        let all = history.all(InputBox::holds);
        Self {
            looked_for: None,
            those: (0..all.len()).collect(),
            menu: Menu::at(all.len().saturating_sub(1)),
            all,
            all_of: (history.first(), history.end()),
            title: HISTORY_TITLE.to_owned(),
            now: seconds(date),
            is_hidden: false,
        }
    }

    // The row of a command, or of the next after it.
    fn row_of(&self, place: usize) -> usize {
        let row = self
            .those
            .partition_point(|nth| self.all.get(*nth).is_some_and(|(its, _)| *its < place));
        row.min(self.those.len().saturating_sub(1))
    }

    fn at(&self, row: usize) -> Option<(usize, &Entry)> {
        let (place, entry) = self.all.get(*self.those.get(row)?)?;
        Some((*place, entry))
    }

    fn look_for_more(&mut self, text: &str, input_box: &mut InputBox) -> bool {
        let before = self.looked_for.as_deref().unwrap_or_default();
        self.look_for(format!("{before}{text}"), input_box)
    }

    // The newest of those that hold it is chosen. Where none does the box shows
    // what is looked for.
    fn look_for(&mut self, looked_for: String, input_box: &mut InputBox) -> bool {
        self.those = holding(&self.all, &looked_for);
        // What is looked for is on the search line, and no part of the title.
        self.title = if looked_for.is_empty() || !self.those.is_empty() {
            HISTORY_TITLE.to_owned()
        } else {
            format!("{HISTORY_TITLE} \u{b7} {NOTHING_MATCHES}")
        };
        let newest = self.those.len().saturating_sub(1);
        self.menu = Menu::at(newest);
        let is_shown = match self.at(newest) {
            Some((place, entry)) => input_box.stand_on(Some(place), entry.command()),
            None => input_box.stand_on(None, &looked_for),
        };
        self.looked_for = Some(looked_for);
        is_shown
    }

    // False past either end.
    fn goes_to(&mut self, row: Option<usize>, input_box: &mut InputBox) -> bool {
        let there = row.and_then(|nth| Some((nth, self.at(nth)?)));
        let Some((nth, (place, entry))) = there else {
            return false;
        };
        let is_shown = input_box.stand_on(Some(place), entry.command());
        self.menu.choose(nth);
        is_shown
    }
}

impl MenuRows for List {
    fn count(&self) -> usize {
        self.those.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow> {
        let (_, entry) = self.at(index)?;
        let ran = entry.at().zip(self.now);
        Some(MenuRow {
            icon: Some(Icon::SquareTerminal),
            name: entry.command().replace('\n', A_LINE_END),
            typed: 0,
            says: ran.map_or_default(|(at, now)| ago(at, now)).into(),
            tone: MenuTone::Plain,
        })
    }
}

fn typed(key: &KeyInput, held: Modifiers) -> Option<&str> {
    let is_text = |text: &&str| !text.is_empty() && !text.chars().any(char::is_control);
    let text = key.text.as_deref().filter(is_text);
    text.filter(|_| !held.control && !held.super_key)
}

const fn is_a_modifier(key: NamedKey) -> bool {
    matches!(
        key,
        NamedKey::Shift
            | NamedKey::Control
            | NamedKey::Alt
            | NamedKey::AltGraph
            | NamedKey::Super
            | NamedKey::Meta
            | NamedKey::Hyper
            | NamedKey::CapsLock
            | NamedKey::Fn
            | NamedKey::FnLock
            | NamedKey::NumLock
            | NamedKey::ScrollLock
            | NamedKey::Symbol
            | NamedKey::SymbolLock
    )
}
