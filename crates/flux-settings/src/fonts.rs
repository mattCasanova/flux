use std::iter;

use crate::change::Change;
use crate::constants::SYSTEM_FONT;
use crate::has::Has;
use crate::rows::{Choice, Outcome};

// The two rows that name a font: one of the families installed, picked
// from a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Which {
    // The terminal's, of the families whose letters are all one width, or
    // of them all where the settings say to list them all.
    Terminal,
    // That of Flux's own screens: any family, or the system's own, which
    // the settings file says with no name at all.
    Interface,
}

impl Which {
    // The name the window has: none is the system's own.
    fn named(self, has: &Has) -> &str {
        match self {
            Self::Terminal => &has.config.font.family,
            Self::Interface => &has.config.ui.font_family,
        }
    }

    fn change(self, family: &str) -> Change {
        match self {
            Self::Terminal => Change::Font(family.to_owned()),
            Self::Interface => Change::InterfaceFont(family.to_owned()),
        }
    }

    // What the list offers, by the names the settings file takes. The one
    // in use is there whatever is installed: before the families are
    // known, and where the file names one that is not, the row still says
    // what the window has.
    fn offered(self, has: &Has) -> Vec<&str> {
        let named = self.named(has);
        let (first, installed) = match self {
            Self::Terminal if has.config.ui.all_fonts => (None, &has.fonts.every),
            Self::Terminal => (None, &has.fonts.monospace),
            Self::Interface => (Some(""), &has.fonts.every),
        };
        let installed = installed.iter().map(String::as_str);
        let mut listed = first.into_iter().chain(installed.clone());
        let is_listed = listed.any(|family| is(family, named));
        let in_use = iter::once(named).filter(|_| !is_listed);
        first.into_iter().chain(in_use).chain(installed).collect()
    }
}

// Names are compared without regard to case, as fonts are looked up.
const fn is(family: &str, named: &str) -> bool {
    family.eq_ignore_ascii_case(named)
}

fn says(family: &str) -> String {
    if family.is_empty() {
        SYSTEM_FONT.to_owned()
    } else {
        family.to_owned()
    }
}

pub(crate) fn shown(which: Which, has: &Has) -> String {
    says(which.named(has))
}

pub(crate) fn choices(which: Which, has: &Has) -> Vec<Choice> {
    let named = which.named(has);
    let choice = |family: &str| Choice {
        says: says(family),
        is_current: is(family, named),
    };
    which.offered(has).into_iter().map(choice).collect()
}

// The one at `index` of the list is picked.
pub(crate) fn chosen(which: Which, index: usize, has: &Has) -> Outcome {
    let offered = which.offered(has);
    let Some(family) = offered.get(index) else {
        log::error!(
            "font {index} was picked of a list of {}: nothing is changed",
            offered.len()
        );
        return Outcome::Nothing;
    };
    if is(family, which.named(has)) {
        return Outcome::Nothing;
    }
    Outcome::Set(which.change(family))
}

// The family before the one in use, or after it, and neither past an end
// of the list.
pub(crate) fn stepped(which: Which, forward: bool, has: &Has) -> Outcome {
    let offered = which.offered(has);
    let named = which.named(has);
    let Some(at) = offered.iter().position(|family| is(family, named)) else {
        log::error!("the font in use is not in its own list: nothing is changed");
        return Outcome::Nothing;
    };
    let to = match (at, forward) {
        (at, true) => at + 1,
        (0, false) => return Outcome::Nothing,
        (at, false) => at - 1,
    };
    if to >= offered.len() {
        return Outcome::Nothing;
    }
    chosen(which, to, has)
}
