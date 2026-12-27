use std::path::{Path, PathBuf};

use flux_views::MenuDetail;

use super::{Completing, Now};
use crate::entry_says::Said;

// The card beside an open menu: what the disk said of the row the menu stands
// on. It is kept with the menu and goes when that closes.

// What the disk said of one row, by the row's name.
#[derive(Debug)]
pub(super) struct Detail {
    of: String,
    // As the row shows it.
    shown: String,
    said: Said,
}

// The path of the row the menu stands on, where the disk is to be asked what
// is there: once a row, and of a folder's entries alone.
pub(crate) fn to_ask(completing: &mut Completing) -> Option<PathBuf> {
    let offer = completing.offer()?;
    let (name, path) = offer.stood_on()?;
    if offer.looked_at.as_deref() == Some(name) {
        return None;
    }
    offer.looked_at = Some(name.to_owned());
    Some(path)
}

// An answer is for the row stood on, and one for a row left is dropped. True
// where the card is another.
pub(crate) fn is(completing: &mut Completing, path: &Path, said: Said) -> bool {
    let Some(offer) = completing.offer() else {
        return false;
    };
    let Some((name, _)) = offer.stood_on().filter(|(_, its)| its == path) else {
        return false;
    };
    let of = name.to_owned();
    let shown = offer.chosen().map(|one| offer.word.row(one).name);
    offer.detail = Some(Detail {
        of,
        shown: shown.unwrap_or_default(),
        said,
    });
    true
}

// What is known of the row the menu stands on.
pub(crate) fn shown(completing: &Completing) -> Option<MenuDetail<'_>> {
    let Now::Offering(offer) = &completing.now else {
        return None;
    };
    let chosen = offer.chosen()?;
    let detail = offer.detail.as_ref()?;
    (detail.of == chosen.name()).then(|| MenuDetail {
        name: &detail.shown,
        facts: &detail.said.facts,
        mode: detail.said.mode.as_deref(),
    })
}
