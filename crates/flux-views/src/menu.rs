use std::fmt::{self, Debug, Formatter};

use flux_drawlist::Icon;
use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_math::RowsUp;

use crate::constants::MENU_ROW_HEIGHT;

mod draw;
mod parted;

pub(crate) use draw::MenuView;

// A list to pick one row of: today a word's completions. It holds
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
}

#[derive(Clone, PartialEq, Eq)]
pub struct MenuRow {
    pub icon: Icon,
    pub name: String,
    // How many of the name's characters stand out, from its first, with the
    // accents that go with the last of them.
    pub typed: usize,
    // What it is, in a word or two.
    pub says: &'static str,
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
