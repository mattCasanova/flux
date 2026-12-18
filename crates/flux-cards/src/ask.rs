//! What the column asks of git, and what it does with an answer.
//!
//! Diffs are asked for the cards on screen. An answer fills that
//! card. An ask no card will take is handed back for the app to forget.

use flux_changes::diff::FileDiff;
use flux_git::AskError;

use super::build::{Card, CardDiff, LONG, MOST_ASKING};
use super::rows::DiffRows;
use super::{CardKey, Column, Wants};

impl Column {
    /// What to ask of git, for the cards with a row on screen when
    /// `fits` rows fit, and which asks to forget: those of cards off
    /// screen, which go back to not asked with what they showed, and
    /// those no card could take.
    #[must_use]
    pub fn wants(&mut self, fits: usize) -> Wants {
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
    pub fn asked(&mut self, card: &CardKey, who: u64) {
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
    #[must_use]
    pub fn diff_is(&mut self, who: u64, result: Result<FileDiff, AskError>) -> bool {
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
    #[must_use]
    pub fn whos(&self) -> Vec<u64> {
        let waiting = self.cards.iter().filter_map(Card::who);
        self.letgo.iter().copied().chain(waiting).collect()
    }
}
