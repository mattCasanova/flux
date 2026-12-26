use flux_theme::DEFAULT_THEME;

use crate::change::Change;
use crate::has::Has;
use crate::rows::{Choice, Outcome};

// The theme's row. The settings file names a theme by the name of its
// file, and a person reads its title.

// The name the file has, or Flux's own where it has none.
fn named(has: &Has) -> &str {
    has.config.theme.name.as_deref().unwrap_or(DEFAULT_THEME)
}

// Where the theme in use is in the list. None where it is not there: the
// list has not come yet, or the file names a theme that does not load.
fn current(has: &Has) -> Option<usize> {
    let named = named(has);
    let themes = has.themes.iter();
    themes
        .into_iter()
        .position(|theme| theme.name.eq_ignore_ascii_case(named))
}

// The title of the theme in use, or its name where it is in no list.
pub(crate) fn shown(has: &Has) -> String {
    let title = current(has).and_then(|index| has.themes.get(index));
    title.map_or_else(|| named(has).to_owned(), |theme| theme.title.clone())
}

pub(crate) fn choices(has: &Has) -> Vec<Choice> {
    let current = current(has);
    let themes = has.themes.iter().enumerate();
    let choice = |(index, theme): (usize, &flux_theme::ThemeListed)| Choice {
        says: theme.title.clone(),
        is_current: Some(index) == current,
    };
    themes.map(choice).collect()
}

// The one at `index` of the list is picked.
pub(crate) fn chosen(index: usize, has: &Has) -> Outcome {
    if Some(index) == current(has) {
        return Outcome::Nothing;
    }
    if let Some(theme) = has.themes.get(index) {
        return Outcome::Set(Change::Theme(theme.name.clone()));
    }
    log::error!(
        "theme {index} was picked of a list of {}: nothing is changed",
        has.themes.len()
    );
    Outcome::Nothing
}

// The theme before the one in use, or after it, and neither past an end
// of the list. With the one in use in no list it is the first.
pub(crate) fn stepped(forward: bool, has: &Has) -> Outcome {
    let to = match (current(has), forward) {
        (None, _) => 0,
        (Some(at), true) => at + 1,
        (Some(0), false) => return Outcome::Nothing,
        (Some(at), false) => at - 1,
    };
    if to >= has.themes.len() {
        return Outcome::Nothing;
    }
    chosen(to, has)
}
