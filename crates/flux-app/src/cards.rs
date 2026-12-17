//! The changes column as a model: each changed file as a card, in
//! three sections, and the rows of the cards on screen, made as the
//! renderer's `ChangesView` wants them.
//!
//! It is pure. It asks git nothing, reads no file and no clock, and
//! draws nothing: the app hands it what git said and what a person
//! did, and it answers with what to ask of git and what to do.
//! `build.rs` makes the cards from git's list and fills them as their
//! diffs come; `moves.rs` takes keys, presses and the wheel; `words.rs`
//! words the counts and states; `rows.rs` makes a card's rows, each
//! reached by its index, so that only the rows on screen are made.
//!
//! The view stands on an anchor, a card and a row of it, and not on a
//! row number: a list, a diff or a fold above the top leaves the top
//! where it is. The row it stands for is clamped to the last screen
//! when the view is made.

mod build;
mod moves;
mod rows;
mod words;

use std::ops::Range;
use std::path::PathBuf;

use flux_changes::path::GitPath;
use flux_changes::status::Entry;
use flux_git::{File, Side, Totals};
use flux_renderer::ChangesView;

use build::Card;
use rows::FEWEST_DIGITS;

pub(crate) use words::{changes_chip, plus_minus};

/// The changes column of one surface: its cards, what it says, where
/// it is scrolled to, and the view last made of it.
#[derive(Debug)]
pub(crate) struct Column {
    cards: Vec<Card>,
    /// Each card's first row, in order.
    starts: Vec<usize>,
    /// How many rows all the cards have.
    total: usize,
    /// The last list's title and note; none before the first.
    heading: Option<Heading>,
    /// What the column says over its list, or in place of one.
    said: Option<Says>,
    /// The card the keys act on.
    selected: Option<usize>,
    /// The top of the view.
    anchor: Anchor,
    /// Asks no card could take, to hand back at the next `wants`.
    letgo: Vec<u64>,
    view: ChangesView,
    /// The keys of the cards in `view`, by the number its rows give
    /// them: a press is read through these.
    drawn: Vec<CardKey>,
    /// How many rows fit when `view` was made; none when it is to be
    /// made again.
    made_for: Option<usize>,
}

/// The row at the top of the view: a card, and how many of its rows
/// are above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Anchor {
    card: usize,
    into: usize,
}

/// What a list made the column say.
#[derive(Debug)]
struct Heading {
    title: String,
    note: Option<String>,
}

/// What git listed of a repository, for the column to make its cards
/// from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Listed<'a> {
    /// Every file git listed, in git's order.
    pub(crate) files: &'a [File],
    /// Their sums.
    pub(crate) totals: Totals,
    /// The repository's filter drivers whose programs Flux did not run.
    pub(crate) filters_off: &'a [String],
    /// git printed more than Flux reads.
    pub(crate) cut: bool,
}

/// What the column says when git has not given it a list, or could
/// not give it a new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Says {
    /// The shell in front has not said which folder it is in.
    NoFolder,
    /// git is being asked.
    Reading,
    /// git could not answer, in these words.
    Failed(String),
}

/// A diff the column wants asked of git: one side of one file, for
/// one card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Want {
    /// The card it is for, to hand back with the ask's number.
    pub(crate) card: CardKey,
    /// The file, as git listed it.
    pub(crate) entry: Entry,
    /// Which of its changes.
    pub(crate) side: Side,
}

/// What the column wants of git after a change: diffs to ask, and the
/// numbers of asks to forget, whose cards left the screen or were
/// handed a number they could not take.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Wants {
    /// Diffs to ask, sixteen asks in flight at most.
    pub(crate) ask: Vec<Want>,
    /// Asks whose answers no card will take.
    pub(crate) forget: Vec<u64>,
}

/// Which section of the column a card is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Section {
    /// What is changed in the tree and not staged, and files in
    /// conflict.
    NotStaged,
    /// Files git does not track.
    New,
    /// What is staged.
    Staged,
}

/// A card's name: its section and its file's path. A file changed on
/// both sides has a card in each section, under two keys.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CardKey {
    section: Section,
    path: GitPath,
}

/// What a key pressed with the column in focus asks of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ColumnKey {
    /// The next card.
    Down,
    /// The card before.
    Up,
    /// Fold the selected card's diff away, or back.
    Toggle,
    /// Fold the selected card's diff away.
    Fold,
    /// Fold the selected card's diff back.
    Unfold,
    /// A screen less one row down.
    PageDown,
    /// A screen less one row up.
    PageUp,
    /// One row down.
    LineDown,
    /// One row up.
    LineUp,
    /// The top.
    Home,
    /// The last screen.
    End,
    /// Open the selected card's file.
    Open,
    /// Copy the selected card's path.
    CopyPath,
    /// Ask git again.
    Refresh,
    /// Give the focus back to the shell.
    Back,
}

/// What the app is to do after the column took a key, a press or the
/// wheel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Did {
    /// Nothing changed.
    Nothing,
    /// The column changed: draw it again.
    Redraw,
    /// Open this file, a path from the repository's root.
    Open(PathBuf),
    /// Copy this path, from the repository's root.
    CopyPath(PathBuf),
    /// Ask git again.
    Refresh,
    /// Give the focus back to the shell.
    Back,
}

/// The column's own keys: the key as the shortcuts screen shows it,
/// what it asks, and what it does in words. The scroll actions' keys
/// reach `PageDown`, `PageUp`, `LineDown` and `LineUp` as actions, and
/// are not listed here.
pub(crate) const COLUMN_KEYS: &[(&str, ColumnKey, &str)] = &[
    ("j", ColumnKey::Down, "Next file"),
    ("Down", ColumnKey::Down, "Next file"),
    ("k", ColumnKey::Up, "Previous file"),
    ("Up", ColumnKey::Up, "Previous file"),
    ("Space", ColumnKey::Toggle, "Fold or unfold the file"),
    ("Left", ColumnKey::Fold, "Fold the file"),
    ("Right", ColumnKey::Unfold, "Unfold the file"),
    ("Home", ColumnKey::Home, "Go to the top"),
    ("End", ColumnKey::End, "Go to the end"),
    ("Enter", ColumnKey::Open, "Open the file"),
    ("o", ColumnKey::Open, "Open the file"),
    ("c", ColumnKey::CopyPath, "Copy the file's path"),
    ("r", ColumnKey::Refresh, "Ask git again"),
    ("Esc", ColumnKey::Back, "Back to the shell"),
];

impl Column {
    /// A column with no list yet, reading.
    pub(crate) fn new() -> Self {
        Self {
            cards: Vec::new(),
            starts: Vec::new(),
            total: 0,
            heading: None,
            said: Some(Says::Reading),
            selected: None,
            anchor: Anchor::default(),
            letgo: Vec::new(),
            view: ChangesView::default(),
            drawn: Vec::new(),
            made_for: None,
        }
    }

    /// Say `says` over the list, which stays, or in place of one; until
    /// the next list.
    pub(crate) fn says(&mut self, says: Says) {
        self.said = Some(says);
        self.made_for = None;
    }

    /// What is on screen when `fits` rows fit: made again only when the
    /// column changed or `fits` did.
    pub(crate) fn view(&mut self, fits: usize) -> &ChangesView {
        if self.made_for != Some(fits) {
            self.make_view(fits);
            self.made_for = Some(fits);
        }
        &self.view
    }

    fn make_view(&mut self, fits: usize) {
        let top = self.top(fits);
        let on_screen = self.cards_on_screen(fits);
        let mut into = top.saturating_sub(self.first_row(on_screen.start));
        let mut rows = Vec::with_capacity(fits.min(self.total));
        let mut drawn = Vec::with_capacity(on_screen.len());
        for at in on_screen {
            let Some(card) = self.cards.get(at) else {
                break;
            };
            let selected = self.selected == Some(at);
            let left = fits.saturating_sub(rows.len());
            let made = (into..card.rows()).take(left);
            rows.extend(made.filter_map(|row| card.row(row, drawn.len(), selected)));
            drawn.push(card.key.clone());
            into = 0;
        }
        let (title, note) = self.heading();
        let digits = self.cards.iter().filter_map(Card::known);
        self.view = ChangesView {
            title,
            note,
            rows,
            content_rows: self.total,
            scroll_row: top,
            digits: digits
                .map(rows::DiffRows::digits)
                .fold(FEWEST_DIGITS, usize::max),
        };
        self.drawn = drawn;
    }

    /// The title, and the note under it: what was said over the list,
    /// else the list's own.
    fn heading(&self) -> (String, Option<String>) {
        let said = self.said.as_ref().map(|said| match said {
            Says::NoFolder => words::NO_FOLDER.to_owned(),
            Says::Reading => words::READING.to_owned(),
            Says::Failed(error) => error.clone(),
        });
        match &self.heading {
            Some(heading) => (heading.title.clone(), said.or_else(|| heading.note.clone())),
            None => (words::UNCOUNTED_TITLE.to_owned(), said),
        }
    }

    /// After the cards or their rows changed: each card's first row
    /// worked out again, the anchor kept inside its card, and the view
    /// to be made again.
    fn settle(&mut self) {
        self.starts.clear();
        let mut total = 0;
        for card in &self.cards {
            self.starts.push(total);
            total += card.rows();
        }
        self.total = total;
        self.anchor = match self.cards.get(self.anchor.card) {
            Some(card) => Anchor {
                card: self.anchor.card,
                into: self.anchor.into.min(card.rows().saturating_sub(1)),
            },
            None => Anchor::default(),
        };
        self.made_for = None;
    }

    /// Fold card `at` away, or back. Folding the card at the top puts
    /// its header at the top. The caller settles.
    fn set_folded(&mut self, at: usize, folded: bool) {
        let Some(card) = self.cards.get_mut(at) else {
            log::error!("changes column: card {at} was to fold, and there is no such card");
            return;
        };
        card.folded = folded;
        if folded && self.anchor.card == at {
            self.anchor.into = self.anchor.into.min(card.header_row());
        }
    }

    /// The row of card `at` that opens it: 0 with no cards.
    fn first_row(&self, at: usize) -> usize {
        if let Some(first) = self.starts.get(at) {
            return *first;
        }
        if !self.cards.is_empty() {
            log::error!(
                "changes column: card {at} has no first row, and there are {} cards",
                self.cards.len()
            );
        }
        0
    }

    /// The card that holds row `row`, found by its first row.
    fn card_at(&self, row: usize) -> usize {
        self.starts
            .partition_point(|first| *first <= row)
            .saturating_sub(1)
    }

    /// The row at the top of the view when `fits` rows fit: the
    /// anchor's, no lower than the last screen.
    fn top(&self, fits: usize) -> usize {
        let anchored = self.first_row(self.anchor.card) + self.anchor.into;
        anchored.min(self.total.saturating_sub(fits))
    }

    /// Put row `row` at the top.
    fn set_top(&mut self, row: usize) {
        let card = self.card_at(row);
        self.anchor = Anchor {
            card,
            into: row.saturating_sub(self.first_row(card)),
        };
        self.made_for = None;
    }

    /// The cards with a row on screen when `fits` rows fit.
    fn cards_on_screen(&self, fits: usize) -> Range<usize> {
        if fits == 0 || self.total == 0 {
            return 0..0;
        }
        let top = self.top(fits);
        let last = (top + fits).min(self.total) - 1;
        self.card_at(top)..self.card_at(last) + 1
    }
}

#[cfg(test)]
mod tests;
