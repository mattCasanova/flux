//! The cards: made from git's list, made again from the next list with
//! what a person did kept, and filled as their diffs come.
//!
//! A list makes every diff stale (a command has just ended): a card
//! kept by its key shows its old rows until the new ones come. A card
//! whose diff is being asked stays asking, under its number, and its
//! answer is shown stale and asked once more. No ask's number is let
//! go without being handed back for the app to forget.

use std::collections::{HashMap, HashSet};

use flux_changes::diff::FileDiff;
use flux_changes::path::GitPath;
use flux_changes::status::{Entry, Stands};
use flux_git::{AskError, Count, File, Side};
use flux_renderer::ChangeMark;

use super::rows::{DiffRows, mark};
use super::{Anchor, CardKey, Column, Heading, Listed, Section, Want, Wants, words};

/// A diff with more lines kept than this comes folded, unless a person
/// has folded or unfolded its card.
const LONG: usize = 400;

/// The most diffs one column has asked and not had answered.
const MOST_ASKING: usize = 16;

/// One file's change on one side, as a card.
#[derive(Debug)]
pub(super) struct Card {
    pub(super) key: CardKey,
    pub(super) entry: Entry,
    pub(super) side: Side,
    pub(super) mark: ChangeMark,
    /// git's count of its lines, for before its diff comes.
    pub(super) count: Count,
    /// How many cards its section holds, when it is the section's
    /// first: a group row comes before it.
    pub(super) group: Option<usize>,
    pub(super) folded: bool,
    /// A person has folded or unfolded it.
    pub(super) touched: bool,
    pub(super) body: CardDiff,
}

/// What a card knows of its diff.
#[derive(Debug)]
pub(super) enum CardDiff {
    /// Not asked: none known, or one from before the last list.
    NotAsked {
        stale: Option<DiffRows>,
    },
    /// Asked under `who`. `list_since`: a list came after the ask, so
    /// its answer is stale when it lands.
    Asking {
        who: u64,
        stale: Option<DiffRows>,
        list_since: bool,
    },
    Shown(DiffRows),
    Failed(String),
    /// A submodule's card: git looks into no submodule, so it is never
    /// asked.
    Submodule,
}

impl Card {
    /// The diff it shows: its own, or a stale one until that comes.
    pub(super) const fn known(&self) -> Option<&DiffRows> {
        match &self.body {
            CardDiff::Shown(diff)
            | CardDiff::NotAsked { stale: Some(diff) }
            | CardDiff::Asking {
                stale: Some(diff), ..
            } => Some(diff),
            CardDiff::NotAsked { stale: None }
            | CardDiff::Asking { stale: None, .. }
            | CardDiff::Failed(_)
            | CardDiff::Submodule => None,
        }
    }

    /// The number of the ask it waits on, if it waits.
    pub(super) const fn who(&self) -> Option<u64> {
        match self.body {
            CardDiff::Asking { who, .. } => Some(who),
            CardDiff::NotAsked { .. }
            | CardDiff::Shown(_)
            | CardDiff::Failed(_)
            | CardDiff::Submodule => None,
        }
    }

    /// Stop waiting on its ask, keeping what it shows, and give back
    /// the ask's number.
    fn let_go(&mut self) -> Option<u64> {
        let CardDiff::Asking { who, stale, .. } = &mut self.body else {
            return None;
        };
        let who = *who;
        let stale = stale.take();
        self.body = CardDiff::NotAsked { stale };
        Some(who)
    }

    /// Whether its diff is to be asked: open, and not asked since the
    /// last list.
    const fn wanted(&self) -> bool {
        !self.folded && matches!(self.body, CardDiff::NotAsked { .. })
    }

    fn want(&self) -> Want {
        Want {
            card: self.key.clone(),
            entry: self.entry.clone(),
            side: self.side,
        }
    }
}

impl Card {
    /// A card for `entry`'s change on `side`, in `section`: nothing
    /// asked yet, open.
    fn new(entry: Entry, section: Section, side: Side, mark: ChangeMark, count: Count) -> Self {
        let body = if entry.submodule.is_some() {
            CardDiff::Submodule
        } else {
            CardDiff::NotAsked { stale: None }
        };
        Self {
            key: CardKey {
                section,
                path: entry.path.clone(),
            },
            entry,
            side,
            mark,
            count,
            group: None,
            folded: false,
            touched: false,
            body,
        }
    }

    /// Take over what `old`, the card of the same key in the list
    /// before, knew: its folds, and its diff, now stale. An ask it
    /// waits on stays, marked as asked before this list; one this card
    /// cannot take (it is a submodule now) is put in `gone`.
    fn take_over(&mut self, old: &mut Self, gone: &mut Vec<u64>) {
        self.folded = old.folded;
        self.touched = old.touched;
        if matches!(self.body, CardDiff::Submodule) {
            gone.extend(old.who());
            return;
        }
        let body = std::mem::replace(&mut old.body, CardDiff::Submodule);
        self.body = match body {
            CardDiff::Shown(diff) => CardDiff::NotAsked { stale: Some(diff) },
            CardDiff::NotAsked { stale } => CardDiff::NotAsked { stale },
            CardDiff::Asking { who, stale, .. } => CardDiff::Asking {
                who,
                stale,
                list_since: true,
            },
            CardDiff::Failed(_) | CardDiff::Submodule => CardDiff::NotAsked { stale: None },
        };
    }
}

/// The cards git's list makes, in the column's order: what is not
/// staged, new files, then what is staged, each in git's order. Each
/// section's first card counts its section.
fn cards_of(files: &[File]) -> Vec<Card> {
    let (mut not_staged, mut new, mut staged) = (Vec::new(), Vec::new(), Vec::new());
    let mut keys = HashSet::new();
    for card in files.iter().flat_map(file_cards) {
        if !keys.insert(card.key.clone()) {
            log::error!(
                "changes column: git listed {} twice on one side: the first is kept",
                card.key.path.shown()
            );
            continue;
        }
        match card.key.section {
            Section::NotStaged => not_staged.push(card),
            Section::New => new.push(card),
            Section::Staged => staged.push(card),
        }
    }
    let mut cards = Vec::with_capacity(not_staged.len() + new.len() + staged.len());
    for mut section in [not_staged, new, staged] {
        let count = section.len();
        if let Some(first) = section.first_mut() {
            first.group = Some(count);
        }
        cards.append(&mut section);
    }
    cards
}

/// A file's cards: one for each side it has a change on. A file
/// changed on both sides has two. Flux does not ask git for ignored
/// files, so one listed is logged and left out.
fn file_cards(file: &File) -> Vec<Card> {
    let card =
        |section, side, mark, count| Card::new(file.entry.clone(), section, side, mark, count);
    match file.entry.stands {
        Stands::Changed(letter) => vec![card(
            Section::NotStaged,
            Side::Tree,
            mark(letter),
            file.changed,
        )],
        Stands::Staged(letter) => vec![card(
            Section::Staged,
            Side::Staged,
            mark(letter),
            file.staged,
        )],
        Stands::Both { staged, changed } => vec![
            card(Section::NotStaged, Side::Tree, mark(changed), file.changed),
            card(Section::Staged, Side::Staged, mark(staged), file.staged),
        ],
        Stands::Untracked => vec![card(
            Section::New,
            Side::Tree,
            ChangeMark::Untracked,
            file.changed,
        )],
        Stands::Conflicted(_) => vec![card(
            Section::NotStaged,
            Side::Tree,
            ChangeMark::Conflicted,
            file.changed,
        )],
        Stands::Ignored => {
            log::error!(
                "changes column: git listed {} as ignored, which Flux does not ask for: it is left out",
                file.entry.path.shown()
            );
            Vec::new()
        }
    }
}

/// Where a card of the list before goes in the new list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heir {
    /// The card of the same key.
    Same(usize),
    /// A card of the same path in another section (the file was
    /// staged, or unstaged), else one renamed from its path.
    Moved(usize),
    /// None: it is gone.
    Gone,
}

/// Where each card of `old` goes in `fresh`.
fn heirs(old: &[Card], fresh: &[Card]) -> Vec<Heir> {
    let mut by_key = HashMap::new();
    let mut by_path = HashMap::new();
    let mut by_from = HashMap::new();
    for (at, card) in fresh.iter().enumerate() {
        by_key.insert(&card.key, at);
        by_path.entry(&card.key.path).or_insert(at);
        if let Some(from) = &card.entry.from {
            by_from.entry(from).or_insert(at);
        }
    }
    // The same path in another section is the same file staged or
    // unstaged; a card renamed from the path is the file renamed. A new
    // file at the old path is not the old file: the rename wins over it.
    let moved = |path: &GitPath| {
        let renamed = by_from.get(path).copied();
        match by_path.get(path).copied() {
            Some(at)
                if renamed.is_some()
                    && fresh
                        .get(at)
                        .is_some_and(|card| card.key.section == Section::New) =>
            {
                renamed
            }
            Some(at) => Some(at),
            None => renamed,
        }
    };
    old.iter()
        .map(
            |card| match (by_key.get(&card.key), moved(&card.key.path)) {
                (Some(at), _) => Heir::Same(*at),
                (None, Some(at)) => Heir::Moved(at),
                (None, None) => Heir::Gone,
            },
        )
        .collect()
}

/// Where a place in the old list goes: to its card's heir, else the
/// card now at its index, else the last; none when there are no cards.
fn place_after(heir: Option<Heir>, old_at: usize, cards: usize) -> Option<usize> {
    match heir {
        Some(Heir::Same(at) | Heir::Moved(at)) => Some(at),
        Some(Heir::Gone) | None => Some(old_at.min(cards.checked_sub(1)?)),
    }
}

/// Where the top of the view goes in the new list: the same row of
/// its card when the card is kept; the header of the card it moved
/// to; else the top of the card now at its index, or of the last.
fn anchor_after(anchor: Anchor, heirs: &[Heir], old: &[Card], fresh: &[Card]) -> Anchor {
    let heir = heirs.get(anchor.card).copied();
    let Some(card) = place_after(heir, anchor.card, fresh.len()) else {
        return Anchor::default();
    };
    let Some(heir_card) = fresh.get(card) else {
        log::error!(
            "changes column: the top went to card {card}, of {}",
            fresh.len()
        );
        return Anchor::default();
    };
    let into = match (heir, old.get(anchor.card)) {
        // Counted from the header, which a group row comes before or
        // leaves: the same row of the card stays at the top.
        (Some(Heir::Same(_)), Some(was)) => {
            (anchor.into + heir_card.header_row()).saturating_sub(was.header_row())
        }
        (Some(Heir::Same(_)), None) => {
            log::error!(
                "changes column: the top stood on card {}, of {}",
                anchor.card,
                old.len()
            );
            0
        }
        (Some(Heir::Moved(_)), _) => heir_card.header_row(),
        (Some(Heir::Gone) | None, _) => 0,
    };
    Anchor { card, into }
}

impl Column {
    /// Make the cards again from git's list, keeping, card by card,
    /// what a person did and what is known. Gives back the numbers of
    /// asks no card waits on any more, for the app to forget.
    pub(crate) fn listed(&mut self, list: Listed<'_>) -> Vec<u64> {
        let mut fresh = cards_of(list.files);
        let mut old = std::mem::take(&mut self.cards);
        let heirs = heirs(&old, &fresh);
        let mut gone = Vec::new();
        let mut claimed = vec![false; fresh.len()];
        for (card, heir) in old.iter_mut().zip(&heirs) {
            if let Heir::Same(at) = *heir
                && let (Some(new), Some(claim)) = (fresh.get_mut(at), claimed.get_mut(at))
            {
                new.take_over(card, &mut gone);
                *claim = true;
            } else {
                gone.extend(card.who());
            }
        }
        for (card, heir) in old.iter().zip(&heirs) {
            if let Heir::Moved(at) = *heir
                && let (Some(new), Some(claim)) = (fresh.get_mut(at), claimed.get_mut(at))
                && !*claim
            {
                new.folded = card.folded;
                new.touched = card.touched;
                *claim = true;
            }
        }
        self.selected = match self.selected {
            Some(at) => place_after(heirs.get(at).copied(), at, fresh.len()),
            // The first list: its first card.
            None => (!fresh.is_empty()).then_some(0),
        };
        self.anchor = anchor_after(self.anchor, &heirs, &old, &fresh);
        self.heading = Some(Heading {
            title: words::title(&list.totals),
            note: words::list_note(fresh.is_empty(), list.filters_off, list.cut),
        });
        self.said = None;
        self.cards = fresh;
        self.settle();
        gone
    }

    /// What to ask of git, for the cards with a row on screen when
    /// `fits` rows fit, and which asks to forget: those of cards off
    /// screen, which go back to not asked with what they showed, and
    /// those no card could take.
    pub(crate) fn wants(&mut self, fits: usize) -> Wants {
        let on_screen = self.cards_on_screen(fits);
        let mut forget = std::mem::take(&mut self.letgo);
        for (at, card) in self.cards.iter_mut().enumerate() {
            if !on_screen.contains(&at) {
                forget.extend(card.let_go());
            }
        }
        let asking = self
            .cards
            .iter()
            .filter(|card| card.who().is_some())
            .count();
        let ask = self
            .cards
            .get(on_screen)
            .into_iter()
            .flatten()
            .filter(|card| card.wanted())
            .take(MOST_ASKING.saturating_sub(asking))
            .map(Card::want)
            .collect();
        Wants { ask, forget }
    }

    /// The diff for `card` has been asked under `who`. A card that is
    /// gone, or not waiting to be asked, cannot take it: that is a
    /// bug, logged, and `who` is handed back by the next `wants`. A
    /// number the column holds already is a bug too, logged and
    /// refused; it is not handed back, as the ask that holds it still
    /// waits on it.
    pub(crate) fn asked(&mut self, card: &CardKey, who: u64) {
        if self.whos().contains(&who) {
            log::error!(
                "changes column: ask {who} was made for {}, and the column holds that number already: refused",
                card.path.shown()
            );
            return;
        }
        let found = self.cards.iter_mut().find(|found| found.key == *card);
        if let Some(found) = found
            && let CardDiff::NotAsked { stale } = &mut found.body
        {
            let stale = stale.take();
            found.body = CardDiff::Asking {
                who,
                stale,
                list_since: false,
            };
            return;
        }
        log::error!(
            "changes column: ask {who} was made for {}, which waits for no ask: it is to be forgotten",
            card.path.shown()
        );
        self.letgo.push(who);
    }

    /// The answer to ask `who`. False when no card waits on it.
    pub(crate) fn diff_is(&mut self, who: u64, result: Result<FileDiff, AskError>) -> bool {
        let Some(at) = self.cards.iter().position(|card| card.who() == Some(who)) else {
            return false;
        };
        let Some(card) = self.cards.get_mut(at) else {
            return false;
        };
        let CardDiff::Asking {
            stale, list_since, ..
        } = &mut card.body
        else {
            return false;
        };
        let (stale, list_since) = (stale.take(), *list_since);
        let mut fold = false;
        card.body = match result {
            Ok(diff) => {
                let diff = DiffRows::new(diff);
                fold = diff.kept_lines() > LONG && !card.touched;
                if list_since {
                    CardDiff::NotAsked { stale: Some(diff) }
                } else {
                    CardDiff::Shown(diff)
                }
            }
            Err(error) if list_since => {
                log::debug!(
                    "changes column: ask {who} failed ({error}), and a list came since: asked again"
                );
                CardDiff::NotAsked { stale }
            }
            Err(error) => CardDiff::Failed(error.to_string()),
        };
        if fold {
            self.set_folded(at, true);
        }
        self.settle();
        true
    }

    /// The numbers of every ask this column waits on or has to hand
    /// back: for the app to forget when the column closes.
    pub(crate) fn whos(&self) -> Vec<u64> {
        let waiting = self.cards.iter().filter_map(Card::who);
        self.letgo.iter().copied().chain(waiting).collect()
    }
}
