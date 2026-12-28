use std::borrow::Cow;
use std::fmt::{self, Debug, Formatter};

use flux_drawlist::Icon;
use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_math::RowsUp;

use crate::constants::MENU_ROW_HEIGHT;

mod between;
mod columns;
mod detail;
mod draw;
mod kind;
mod parted;
mod search;

pub(crate) use draw::{MenuView, number};

// A list to pick one row of: a word's completions, or the commands run before.
// It holds
// which row is chosen and which are in view, and neither the rows nor where it
// stands: those are its owner's, and lent with each call. How it is drawn is
// `menu/draw.rs`.
//
// The row chosen is always in view, as Enter picks it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Menu {
    chosen: usize,
    top: usize,
    // As it was last fitted.
    in_view: usize,
    // Of a wheel, under a row.
    turned: RowsUp,
}

// The rows, by their number. Only those in view are asked for.
pub trait MenuRows: Debug {
    fn count(&self) -> usize;
    fn row(&self, index: usize) -> Option<MenuRow>;
    // Whether a row is the first of a part of them, with a line over it:
    // the copies, then the closes. Most lists are of one part.
    fn starts_a_part(&self, _index: usize) -> bool {
        false
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct MenuRow {
    // None in a list whose rows have none: its names start at its edge.
    pub icon: Option<Icon>,
    pub name: String,
    // How many of the name's characters stand out, from its first, with the
    // accents that go with the last of them.
    pub typed: usize,
    // What it is, in a word or two, or when it was.
    pub says: Cow<'static, str>,
    pub tone: MenuTone,
}

// It may name a file of a person's.
impl Debug for MenuRow {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuTone {
    Plain,
    Folder,
    Link,
    // The one that is in use already.
    Current,
}

// A menu and what it is of, for a draw or a hit.
#[derive(Clone, Copy, Debug)]
pub struct OpenMenu<'a> {
    pub menu: &'a Menu,
    pub rows: &'a dyn MenuRows,
    pub kind: MenuKind<'a>,
    // What is said beside it of the row chosen, where anything is known.
    pub detail: Option<MenuDetail<'a>>,
}

// More of one row than its line says, each fact on a line of its own.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MenuDetail<'a> {
    pub name: &'a str,
    pub facts: &'a [String],
    // Who may read, write and run it, as `ls -l` writes that.
    pub mode: Option<&'a str>,
}

// It names a file of a person's.
impl Debug for MenuDetail<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("MenuDetail(hidden)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKind<'a> {
    // As wide as its longest name, with what each is after it, and a line under
    // them that says how many there are where not all are in view.
    Names,
    // As wide as its pane, with what each says at the right, a title over them
    // that says how many there are, and the keys under them. It is there with no
    // row too. While its rows are searched the title's line is a field with
    // what is looked for, and the title is at that line's right.
    Titled {
        title: &'a str,
        keys: &'static str,
        search: Option<MenuSearch<'a>>,
    },
    // As the names are, but hung under what it is of where there is room:
    // the list of a control that opens one.
    Hung,
    // What there is to do with one thing, a tab or a block: as the names
    // are, in the face of Flux's own words, and let down from where it was
    // asked for, its left edge there.
    OfAThing,
    // Hung so too, for a list too long to look through: one width
    // whatever its rows, with a field over them that they are searched by
    // and the keys under them. It is there with no row too.
    Searched {
        keys: &'static str,
        search: MenuSearch<'a>,
    },
    // Things to do, picked by what is typed in its field: as the titled one
    // is, but under what it is of, in the face of Flux's own words, and
    // counted from its first.
    Choices {
        title: &'a str,
        keys: &'static str,
        search: MenuSearch<'a>,
    },
}

// What a menu's rows are searched for, and what is said while that is nothing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MenuSearch<'a> {
    pub looked_for: &'a str,
    pub placeholder: &'static str,
}

// It was typed.
impl Debug for MenuSearch<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("MenuSearch(hidden)")
    }
}

// What a key did at an open menu, for its owner to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAnswer {
    // Another row is chosen, or the only one again.
    Moved,
    Picked(usize),
    Closed,
    // It is no key of a menu's.
    Nothing,
}

impl Menu {
    // With one row chosen, by its number.
    #[must_use]
    pub fn at(chosen: usize) -> Self {
        Self {
            chosen,
            ..Self::default()
        }
    }

    #[must_use]
    pub const fn chosen(&self) -> usize {
        self.chosen
    }

    // By whoever moves through its rows with keys of their own. `fit` is asked
    // after it.
    pub const fn choose(&mut self, row: usize) {
        self.chosen = row;
    }

    // The pointer moved onto a row, which is in view: it is the one chosen,
    // as if the keys had gone there. One row is marked, the last moved to by
    // either (Matt, 2026-12-28). True when it was another.
    pub const fn point_at(&mut self, row: usize, count: usize) -> bool {
        if row >= count || row == self.chosen {
            return false;
        }
        self.chosen = row;
        true
    }

    // The old Flux's keys: Up and Shift+Tab, Down and Tab, round at the ends,
    // and on while they are held; Enter picks and Escape closes.
    pub fn key(&mut self, key: &KeyInput, held: Modifiers, count: usize) -> MenuAnswer {
        let Key::Named(named) = &key.logical else {
            return MenuAnswer::Nothing;
        };
        if key.press != Press::Pressed || count == 0 {
            return MenuAnswer::Nothing;
        }
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        let is_alone = held == Modifiers::default();
        let last = count - 1;
        let before = self.chosen.min(count).checked_sub(1).unwrap_or(last);
        self.chosen = match named {
            NamedKey::ArrowUp if is_alone => before,
            NamedKey::Tab if held == shift => before,
            NamedKey::ArrowDown | NamedKey::Tab if is_alone => {
                if self.chosen >= last {
                    0
                } else {
                    self.chosen + 1
                }
            }
            NamedKey::Enter if is_alone && !key.repeat => return MenuAnswer::Picked(self.chosen),
            NamedKey::Escape if is_alone => return MenuAnswer::Closed,
            _ => return MenuAnswer::Nothing,
        };
        MenuAnswer::Moved
    }

    // It has so many rows, and as many in view as there is room for: asked
    // after each change of either. The rows in view move no further than
    // brings the chosen one in.
    pub fn fit(&mut self, in_view: usize, count: usize) {
        self.in_view = in_view.min(count);
        self.chosen = self.chosen.min(count.saturating_sub(1));
        let least = (self.chosen + 1).saturating_sub(self.in_view);
        self.top = self
            .top
            .max(least)
            .min(self.chosen)
            .min(count - self.in_view);
    }

    // The wheel turned over it: a row for each notch, or as far as a trackpad
    // says. The one chosen stays while it is in view, and else is the nearest
    // that is. True when another row is in view.
    pub fn scroll(&mut self, wheel: Wheel, count: usize) -> bool {
        let by = match wheel {
            Wheel::Lines { y, .. } => RowsUp::new(y),
            Wheel::Distance { y, .. } => RowsUp::new(y / MENU_ROW_HEIGHT),
        };
        let (rows, left) = self.turned.and(by).whole();
        self.turned = left;
        let lowest = count.saturating_sub(self.in_view);
        let top = self.top.saturating_add_signed(-rows).min(lowest);
        let is_another = top != self.top;
        self.top = top;
        let last = top + self.in_view.saturating_sub(1);
        self.chosen = self.chosen.clamp(top, last);
        is_another
    }
}
