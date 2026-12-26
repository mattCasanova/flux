use std::fmt::{self, Debug, Formatter};
use std::mem;

use flux_complete::{Around, Asked, Candidate, Edit, Found, Kind, Look, Row, asked};
use flux_drawlist::Icon;
use flux_input::{KeyInput, Modifiers};
use flux_views::{Menu, MenuAnswer, MenuRow, MenuRows, MenuTone};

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

// What an answer is for: by the time it comes the line may be another, and so
// may what its word is looked up by, as in another folder.
struct Waits {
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
    found: Found,
    around: Around,
    word: Asked,
    fitting: Vec<Candidate>,
    menu: Menu,
}

// What an answer, or a key at the menu, came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Came {
    Nothing,
    // The menu is another, or there is one or none now.
    Menu,
    Edit(Edit),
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
    pub(crate) fn press(&mut self, at: BoxAtTab<'_>) -> Option<Edit> {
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
            return None;
        }
        self.last_number += 1;
        self.now = Now::Waiting(Waits {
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
        let word = word(at).filter(|word| waits.is_for(at, word));
        let (Some(word), Some(found)) = (word, found) else {
            return Came::Nothing;
        };
        let Some(fits) = word.fits(found) else {
            return Came::Nothing;
        };
        if let Some(edit) = word.at_once(&fits) {
            return Came::Edit(edit);
        }
        let fitting: Vec<Candidate> = fits.those.into_iter().cloned().collect();
        if fitting.is_empty() {
            return Came::Nothing;
        }
        self.now = Now::Offering(Box::new(Offer {
            found: found.clone(),
            around: at.around.clone(),
            word,
            fitting,
            menu: Menu::default(),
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
                self.stop();
                Came::Menu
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
        self.stop();
        Came::Edit(edit)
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
            Kind::Folder => (Icon::Folder, MenuTone::Folder),
            Kind::File | Kind::Other => (Icon::File, MenuTone::Plain),
            Kind::Link { .. } => (Icon::File, MenuTone::Link),
            Kind::Branch { is_current: false } => (Icon::GitBranch, MenuTone::Plain),
            Kind::Branch { is_current: true } => (Icon::GitBranch, MenuTone::Current),
            Kind::Command => (Icon::SquareTerminal, MenuTone::Plain),
        };
        Some(MenuRow {
            icon,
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
