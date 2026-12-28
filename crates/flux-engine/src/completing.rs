use std::fmt::{self, Debug, Formatter};
use std::mem;
use std::path::PathBuf;

use flux_complete::{Around, Asked, Candidate, Edit, Found, Kind, Look, Row, asked};
use flux_drawlist::Icon;
use flux_input::{KeyInput, Modifiers};
use flux_views::{Menu, MenuAnswer, MenuRow, MenuRows, MenuTone};

use self::detail::Detail;
use crate::picking::Pick;

pub(crate) mod detail;

// The Tabs pressed in one pane's box: what is to be looked up for the last
// one, and what the answer makes of the line, or the menu it opens. It holds no
// line of its own and looks nothing up, and what was found is kept only while
// the menu of it is open: a folder is quick to list, and a list that is kept
// lacks a file made since.
#[derive(Debug, Default)]
pub(crate) struct Completing {
    last_number: u64,
    now: Now,
}

#[derive(Debug, Default)]
enum Now {
    #[default]
    Idle,
    Waiting(Waits),
    Offering(Box<Offer>),
}

// What asked for the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Summoned {
    // A single match is put in with no menu.
    ByTab,
    // A press on the strip at the window's foot: its menu is shown for a
    // single match too, for a press is no pick.
    ByButton(Pick),
}

impl Summoned {
    // The line a button typed goes where there is nothing to pick for it.
    const fn finds_none(self) -> Came {
        match self {
            Self::ByTab => Came::Nothing,
            Self::ByButton(pick) => Came::Unoffered(pick),
        }
    }
}

// What an answer is for: by the time it comes the line may be another, and so
// may what its word is looked up by, as in another folder.
struct Waits {
    by: Summoned,
    number: u64,
    text: String,
    caret: usize,
    look: Look,
    is_to_ask: bool,
}

// An open menu: what was found, and those of it that fit the word as it is by
// now, as rows.
#[derive(Debug)]
struct Offer {
    by: Summoned,
    found: Found,
    around: Around,
    word: Asked,
    fitting: Vec<Candidate>,
    menu: Menu,
    // The row the disk was last asked of, by its name, for the card beside
    // the menu: asked once while the menu stands on it.
    looked_at: Option<String>,
    detail: Option<Detail>,
}

// What an answer, or a key at the menu, came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Came {
    Nothing,
    // The menu is another, or there is one or none now.
    Menu,
    Edit(Edit),
    // And the line is run, as at an Enter: a pick in the menu the strip's
    // folder opened.
    Runs(Edit),
    // A menu a button of the strip opened is left with Escape: the line the
    // button typed goes.
    Left,
    // There is nothing to pick for a button's line, and it goes.
    Unoffered(Pick),
}

impl Debug for Waits {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Waits")
            .field("number", &self.number)
            .finish_non_exhaustive()
    }
}

// The box as a Tab finds it, and the folders a path in it may be named from.
#[derive(Clone, Copy)]
pub(crate) struct BoxAtTab<'a> {
    pub(crate) text: &'a str,
    pub(crate) caret: usize,
    pub(crate) around: &'a Around,
}

impl Completing {
    // The edit, where nothing is to be looked up for it. Else it is asked for:
    // again, as the same question, by a second Tab at the same line.
    pub(crate) fn press(&mut self, at: BoxAtTab<'_>, by: Summoned) -> Option<Edit> {
        let word = word(at)?;
        let slash = word.slash();
        if slash.is_some() {
            self.stop();
            return slash;
        }
        if let Now::Waiting(waits) = &mut self.now
            && waits.is_for(at, &word)
        {
            waits.is_to_ask = true;
            waits.by = by;
            return None;
        }
        self.last_number += 1;
        self.now = Now::Waiting(Waits {
            by,
            number: self.last_number,
            text: at.text.to_owned(),
            caret: at.caret,
            look: word.look().clone(),
            is_to_ask: true,
        });
        None
    }

    // A Tab at a command's name is answered at once, as the names its shell
    // said are held already: nothing is asked of anyone. None are known until
    // the shell has said them.
    pub(crate) fn hears_its_names<'name, N>(&mut self, names: Option<N>, at: BoxAtTab<'_>) -> Came
    where
        N: IntoIterator<Item = &'name str>,
    {
        let Now::Waiting(waits) = &mut self.now else {
            return Came::Nothing;
        };
        if waits.look != Look::Names {
            return Came::Nothing;
        }
        waits.is_to_ask = false;
        let number = waits.number;
        let found = names.map(Found::of_names);
        self.hears(number, found.as_ref(), at)
    }

    // Whether an answer is waited for.
    pub(crate) const fn waits(&self) -> bool {
        matches!(self.now, Now::Waiting(_))
    }

    // Once a Tab.
    pub(crate) fn question(&mut self) -> Option<(u64, Look)> {
        let Now::Waiting(waits) = &mut self.now else {
            return None;
        };
        mem::take(&mut waits.is_to_ask).then(|| (waits.number, waits.look.clone()))
    }

    // An answer is for the last question and no other, and for the line as it
    // was. So none is for a menu that is open.
    pub(crate) fn hears(&mut self, number: u64, found: Option<&Found>, at: BoxAtTab<'_>) -> Came {
        let waits = match mem::take(&mut self.now) {
            Now::Waiting(waits) if waits.number == number => waits,
            other => {
                log::debug!("an answer came to a Tab that waits no more, and is dropped");
                self.now = other;
                return Came::Nothing;
            }
        };
        // A line that is another by now is no button's to take away.
        let Some(word) = word(at).filter(|word| waits.is_for(at, word)) else {
            return Came::Nothing;
        };
        let by = waits.by;
        let Some((found, fits)) = found.and_then(|found| Some((found, word.fits(found)?))) else {
            return by.finds_none();
        };
        if by == Summoned::ByTab
            && let Some(edit) = word.at_once(&fits)
        {
            return Came::Edit(edit);
        }
        let fitting: Vec<Candidate> = fits.those.into_iter().cloned().collect();
        if fitting.is_empty() {
            return by.finds_none();
        }
        self.now = Now::Offering(Box::new(Offer {
            by,
            found: found.clone(),
            around: at.around.clone(),
            word,
            fitting,
            menu: Menu::default(),
            looked_at: None,
            detail: None,
        }));
        Came::Menu
    }

    // The line is another by what was typed, or its caret is: the menu has what
    // still fits, and closes where nothing does or the word is another. An
    // answer that comes now is late.
    pub(crate) fn is_typed(&mut self, text: &str, caret: usize) {
        self.now = match mem::take(&mut self.now) {
            Now::Offering(offer) => offer.narrowed(text, caret),
            Now::Idle | Now::Waiting(_) => Now::Idle,
        };
    }

    // Anything else was done, a command ran, or the keys went elsewhere.
    pub(crate) fn stop(&mut self) {
        self.now = Now::Idle;
    }

    pub(crate) fn key(&mut self, key: &KeyInput, held: Modifiers) -> Came {
        let Some(offer) = self.offer() else {
            return Came::Nothing;
        };
        match offer.menu.key(key, held, offer.fitting.len()) {
            MenuAnswer::Moved => Came::Menu,
            MenuAnswer::Picked(index) => self.pick(index),
            MenuAnswer::Closed => {
                let by = offer.by;
                self.stop();
                match by {
                    Summoned::ByTab => Came::Menu,
                    Summoned::ByButton(_) => Came::Left,
                }
            }
            MenuAnswer::Nothing => Came::Nothing,
        }
    }

    pub(crate) fn pick(&mut self, index: usize) -> Came {
        let Some(offer) = self.offer() else {
            return Came::Nothing;
        };
        let Some(picked) = offer.fitting.get(index) else {
            log::error!(
                "row {index} is picked in a menu of {}: nothing is put in",
                offer.fitting.len()
            );
            return Came::Nothing;
        };
        let edit = offer.word.takes(picked);
        let by = offer.by;
        self.stop();
        match by {
            Summoned::ByButton(pick) if pick.runs() => Came::Runs(edit),
            Summoned::ByTab | Summoned::ByButton(_) => Came::Edit(edit),
        }
    }

    // The menu for whoever draws it, with the byte of the line its word's name
    // starts at.
    pub(crate) fn menu(&self) -> Option<(&Menu, &dyn MenuRows, usize)> {
        match &self.now {
            Now::Offering(offer) => Some((&offer.menu, &**offer, offer.word.starts())),
            Now::Idle | Now::Waiting(_) => None,
        }
    }

    // And to scroll or fit, with how many rows it has.
    pub(crate) fn menu_mut(&mut self) -> Option<(&mut Menu, usize)> {
        self.offer()
            .map(|offer| (&mut offer.menu, offer.fitting.len()))
    }

    fn offer(&mut self) -> Option<&mut Offer> {
        match &mut self.now {
            Now::Offering(offer) => Some(offer),
            Now::Idle | Now::Waiting(_) => None,
        }
    }
}

impl Offer {
    fn chosen(&self) -> Option<&Candidate> {
        self.fitting.get(self.menu.chosen())
    }

    // The row chosen by its name, and where it is on the disk.
    fn stood_on(&self) -> Option<(&str, PathBuf)> {
        let Look::Folder(folder) = self.found.look() else {
            return None;
        };
        let name = self.chosen()?.name();
        Some((name, folder.join(name)))
    }

    // The row that is chosen stays so while it fits.
    fn narrowed(self: Box<Self>, text: &str, caret: usize) -> Now {
        let word = word(BoxAtTab {
            text,
            caret,
            around: &self.around,
        });
        let is_the_same = |now: &Asked| now.starts() == self.word.starts();
        let Some(word) = word.filter(is_the_same) else {
            return Now::Idle;
        };
        let fits = word.fits(&self.found);
        let fitting: Vec<Candidate> = fits
            .map_or_default(|fits| fits.those)
            .into_iter()
            .cloned()
            .collect();
        if fitting.is_empty() {
            return Now::Idle;
        }
        let chosen = self.fitting.get(self.menu.chosen());
        let chosen = fitting.iter().position(|one| Some(one) == chosen);
        Now::Offering(Box::new(Self {
            word,
            fitting,
            menu: Menu::at(chosen.unwrap_or_default()),
            ..*self
        }))
    }
}

impl MenuRows for Offer {
    fn count(&self) -> usize {
        self.fitting.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow> {
        let candidate = self.fitting.get(index)?;
        let Row { name, typed, says } = self.word.row(candidate);
        let (icon, tone) = match candidate.kind() {
            Kind::Folder => (Icon::FolderFilled, MenuTone::Folder),
            Kind::File | Kind::Other => (Icon::File, MenuTone::Plain),
            Kind::Link { .. } => (Icon::File, MenuTone::Link),
            Kind::Branch { is_current: false } => (Icon::GitBranch, MenuTone::Plain),
            Kind::Branch { is_current: true } => (Icon::GitBranch, MenuTone::Current),
            Kind::Command => (Icon::SquareTerminal, MenuTone::Plain),
        };
        Some(MenuRow {
            icon: Some(icon),
            name,
            typed,
            says: says.into(),
            tone,
        })
    }
}

impl Waits {
    fn is_for(&self, at: BoxAtTab<'_>, word: &Asked) -> bool {
        self.text == at.text && self.caret == at.caret && self.look == *word.look()
    }
}

fn word(at: BoxAtTab<'_>) -> Option<Asked> {
    asked(at.text, at.caret, at.around)
        .inspect_err(|why| log::debug!("a Tab completes nothing: {why}"))
        .ok()
}
