//! A repository's branches on offer, for a word that takes one
//! ([`super::Wants::Branches`]). The app hands over the names, as git
//! last listed them; the word as typed, whole, filters them. A branch
//! name may hold slashes (`feat/x`), so the word is not cut at them as
//! a path is.

use super::quoting::Context;
use super::words::{self, Found, Part, Quote};
use super::{Autocomplete, Candidate, CandidateKind, Offering, Token};

impl Autocomplete {
    /// Offer `branches`, each a name and whether it is checked out, in
    /// the order given, for `token`: those whose names start with the
    /// word as typed. Nothing is offered for a word that holds a
    /// variable, or that is not `token`'s.
    pub fn offer_branches(
        &mut self,
        token: &Token<'_>,
        branches: impl IntoIterator<Item = (String, bool)>,
    ) {
        self.dismiss();
        let Some((found, typed)) = whole_word(token.buffer, token.cursor) else {
            return;
        };
        if found.word.start != token.start {
            log::error!(
                "branches were offered for a word at byte {}, and the word at the cursor starts at byte {}",
                token.start,
                found.word.start
            );
            return;
        }
        self.all_candidates = branches
            .into_iter()
            .map(|(name, current)| Candidate {
                name,
                kind: CandidateKind::Branch { current },
                slash: false,
            })
            .collect();
        self.token_start = token.start;
        self.offering = Offering::Branches;
        self.take_word(&found, typed);
        self.recompute_visible();
        self.active = !self.visible.is_empty();
    }

    /// The word at `cursor` read again as a branch's name. False when
    /// it is no longer the word offered for, or holds a variable.
    pub(super) fn read_branch(&mut self, buffer: &str, cursor: usize) -> bool {
        match whole_word(buffer, cursor) {
            Some((found, typed)) if found.word.start == self.token_start => {
                self.take_word(&found, typed);
                true
            }
            Some(_) | None => false,
        }
    }

    /// Filter by `typed`, the word `found` whole. A name taken
    /// replaces the whole word, its quotes with it, so it is written
    /// as though no quote opened before it, in the one open at the
    /// cursor.
    fn take_word(&mut self, found: &Found, typed: String) {
        self.prefix = typed;
        self.context = Context {
            at_name: Quote::None,
            at_cursor: found.open,
        };
    }
}

/// The word at `cursor` of `buffer`, and what it says, quotes and
/// backslashes read. `None` when there is no word there, or it holds a
/// variable.
fn whole_word(buffer: &str, cursor: usize) -> Option<(Found, String)> {
    let found = buffer.get(..cursor).and_then(words::at_cursor)?;
    let typed = found
        .word
        .pieces
        .iter()
        .map(|piece| match piece.part {
            Part::Char(c) => Some(c),
            Part::Var(_) | Part::NoVar => None,
        })
        .collect::<Option<String>>()?;
    Some((found, typed))
}
