use std::borrow::Cow;
use std::fmt::{self, Debug, Formatter};

use flux_math::Rect;
use flux_mux::{Others, PaneId, TabId};
use flux_paneframe::{BlockId, BlockPart};
use flux_views::{Menu, MenuRow, MenuRows, MenuTone};

// What a menu is of. It is held by what is its own for as long as it lives,
// and never by where it is: a pick finds it again, or finds it gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Thing {
    Tab(TabId),
    // By its prompt, as its header names it, in the pane that shows it.
    Block(PaneId, BlockId),
}

// What a row of a thing's menu does. A copy holds what it copies, read once
// as the menu opened: a pick copies what the row was offered for, whatever
// has changed since. But a block's own text, which may be long, and longer
// by the pick where its command runs still: that is read at the pick.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Deed {
    Copy(String),
    CopyBlock(PaneId, BlockId, BlockPart),
    // Its line goes back in the box of its pane.
    RunAgain(PaneId, BlockId),
    CloseTab(TabId),
    CloseOthers(TabId, Others),
}

// A copy may hold a folder's name, or what a program called its window.
impl Debug for Deed {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Copy(_) => f.write_str("Copy(hidden)"),
            Self::CopyBlock(pane, block, part) => {
                write!(f, "CopyBlock({pane:?}, {block:?}, {part:?})")
            }
            Self::RunAgain(pane, block) => write!(f, "RunAgain({pane:?}, {block:?})"),
            Self::CloseTab(tab) => write!(f, "CloseTab({tab:?})"),
            Self::CloseOthers(tab, which) => write!(f, "CloseOthers({tab:?}, {which:?})"),
        }
    }
}

// One row: what it says, and what a pick of it does.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) name: &'static str,
    // After its name, where there is more to say: which branch.
    pub(crate) says: String,
    pub(crate) deed: Deed,
}

// The menu of one thing, let down from where it was asked for. Its rows are
// made once, as it opens, and whoever opens it says what they are: a tab's
// and a block's differ in nothing else.
pub(super) struct HungMenu {
    pub(super) menu: Menu,
    pub(super) rows: Offers,
    pub(super) from: Rect,
    pub(super) of: Thing,
}

// Its rows may say a branch.
impl Debug for HungMenu {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("HungMenu")
            .field("of", &self.of)
            .field("rows", &self.rows.rows.len())
            .finish_non_exhaustive()
    }
}

// All its rows, and which of them start a part after the first: a line is
// drawn over each of those.
pub(super) struct Offers {
    pub(super) rows: Vec<Offer>,
    starts: Vec<usize>,
}

impl Offers {
    // Of the parts that offer anything, in order: a part with nothing to
    // offer leaves no line behind.
    pub(super) fn of(parts: Vec<Vec<Offer>>) -> Self {
        let mut offers = Self {
            rows: Vec::new(),
            starts: Vec::new(),
        };
        for part in parts.into_iter().filter(|part| !part.is_empty()) {
            if !offers.rows.is_empty() {
                offers.starts.push(offers.rows.len());
            }
            offers.rows.extend(part);
        }
        offers
    }
}

impl Debug for Offers {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "Offers({})", self.rows.len())
    }
}

impl MenuRows for Offers {
    fn count(&self) -> usize {
        self.rows.len()
    }

    fn starts_a_part(&self, index: usize) -> bool {
        self.starts.contains(&index)
    }

    // No icons, as Warp's has none (Matt, 2026-12-28).
    fn row(&self, index: usize) -> Option<MenuRow> {
        let offer = self.rows.get(index)?;
        Some(MenuRow {
            icon: None,
            name: offer.name.to_owned(),
            typed: 0,
            says: Cow::Owned(offer.says.clone()),
            tone: MenuTone::Plain,
        })
    }
}
