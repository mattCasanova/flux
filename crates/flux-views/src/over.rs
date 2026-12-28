use std::fmt::{self, Debug, Formatter};

use flux_drawlist::DrawList;
use flux_math::{Point, Rect};

use crate::constants::{
    CHOICES_KEYS, CHOICES_PLACEHOLDER, OVER_TOP, OVER_WIDTH, PREVIEW_KEYS, SCRIM,
};
use crate::hit::Hit;
use crate::menu::{Menu, MenuKind, MenuRows, MenuSearch, MenuView, OpenMenu};
use crate::view::{Context, View as _};

mod flow;
mod sheet;

use self::sheet::Sheet;

// What lies over the whole window, and has the keys and the pointer while it
// does: the old Flux's panel, as a list of things to do or as the keys that
// do them. Whoever shows it says which, and a view lays it out.
#[derive(Clone, Copy, Debug)]
pub enum Over<'a> {
    // In the middle from side to side, and near the top, so it stays where it
    // is as what is typed leaves it fewer rows.
    Choices(Choices<'a>),
    // Every action with its keys, to read. It is made of the keymap alone.
    Sheet,
    // What there is to do with one thing, where it was asked for.
    Hung(Hung<'a>),
}

// The menu of a tab or of a block, let down from the button pressed for it,
// or from where a right press was. The window under it is left as it is.
#[derive(Clone, Copy, Debug)]
pub struct Hung<'a> {
    pub menu: &'a Menu,
    pub rows: &'a dyn MenuRows,
    pub from: Rect,
}

// Things to do, and what was typed to find them. It is no more than this, as
// every view is handed it.
#[derive(Clone, Copy)]
pub struct Choices<'a> {
    pub menu: &'a Menu,
    pub rows: &'a dyn MenuRows,
    pub title: &'a str,
    pub looked_for: &'a str,
    // The window under it is left as it is, and not dimmed: it is what is
    // being chosen.
    pub shows_through: bool,
}

// It was typed.
impl Debug for Choices<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("Choices(hidden)")
    }
}

impl<'a> Over<'a> {
    // `room` is the window less its title bar.
    fn menu(choices: Choices<'a>, room: Rect) -> (MenuView<'a>, Rect) {
        let open = OpenMenu {
            menu: choices.menu,
            rows: choices.rows,
            kind: MenuKind::Choices {
                title: choices.title,
                keys: if choices.shows_through {
                    PREVIEW_KEYS
                } else {
                    CHOICES_KEYS
                },
                search: MenuSearch {
                    looked_for: choices.looked_for,
                    placeholder: CHOICES_PLACEHOLDER,
                },
            },
            detail: None,
        };
        let wide = OVER_WIDTH.min(room.size.width);
        let down = OVER_TOP.min(room.size.height);
        let pane = Rect::new(
            (room.origin.x + (room.size.width - wide) / 2.0).floor(),
            room.origin.y + down,
            wide,
            room.size.height - down,
        );
        let anchor = Rect::new(pane.origin.x, pane.origin.y, pane.size.width, 0.0);
        (MenuView { open, anchor, pane }, pane)
    }

    // It may lie over anything under the title bar, which is `room`.
    const fn hung(hung: Hung<'a>, room: Rect) -> MenuView<'a> {
        let open = OpenMenu {
            menu: hung.menu,
            rows: hung.rows,
            kind: MenuKind::OfAThing,
            detail: None,
        };
        MenuView {
            open,
            anchor: hung.from,
            pane: room,
        }
    }

    // How many rows of its list are in view. None where it has no list, or no
    // room for a row of it: then it is not drawn.
    pub(crate) fn rows_in_view(self, room: Rect) -> Option<usize> {
        match self {
            Self::Choices(choices) => {
                let (menu, within) = Self::menu(choices, room);
                menu.rows_in_view(within).map(|(rows, _)| rows)
            }
            Self::Hung(hung) => {
                let rows = Self::hung(hung, room).rows_in_view(room);
                rows.map(|(rows, _)| rows)
            }
            Self::Sheet => None,
        }
    }

    // What is under it is dimmed, the title bar too: none of it takes a press.
    pub(crate) fn draw(self, window: Rect, room: Rect, context: Context<'_>, list: &mut DrawList) {
        let shows_through = match self {
            Self::Choices(choices) => choices.shows_through,
            Self::Hung(_) => true,
            Self::Sheet => false,
        };
        if !shows_through {
            list.rect(window, SCRIM);
        }
        match self {
            Self::Choices(choices) => {
                let (menu, within) = Self::menu(choices, room);
                menu.draw(within, context, list);
            }
            Self::Hung(hung) => Self::hung(hung, room).draw(room, context, list),
            Self::Sheet => Sheet.draw(room, context, list),
        }
    }

    // None off it: what is under it is not there to press.
    pub(crate) fn hit(self, room: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        match self {
            Self::Choices(choices) => {
                let (menu, within) = Self::menu(choices, room);
                menu.hit(within, context, at)
            }
            Self::Hung(hung) => Self::hung(hung, room).hit(room, context, at),
            Self::Sheet => Sheet.hit(room, context, at),
        }
    }
}
