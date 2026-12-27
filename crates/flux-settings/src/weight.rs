use flux_config::UiWeight;

use crate::change::Change;
use crate::constants::{WEIGHT_BOLD, WEIGHT_NORMAL, WEIGHT_SEMIBOLD, WEIGHTS};
use crate::has::Has;
use crate::rows::{Choice, Outcome};

// The row of how heavy the words of Flux's own screens are: one of a
// short list, the lightest first.

// Where it is in `WEIGHTS`.
const fn place(weight: UiWeight) -> usize {
    match weight {
        UiWeight::Normal => 0,
        UiWeight::Semibold => 1,
        UiWeight::Bold => 2,
    }
}

const fn says(weight: UiWeight) -> &'static str {
    match weight {
        UiWeight::Normal => WEIGHT_NORMAL,
        UiWeight::Semibold => WEIGHT_SEMIBOLD,
        UiWeight::Bold => WEIGHT_BOLD,
    }
}

pub(crate) fn shown(has: &Has) -> String {
    says(has.config.ui.font_weight).to_owned()
}

pub(crate) fn choices(has: &Has) -> Vec<Choice> {
    let current = has.config.ui.font_weight;
    let choice = |weight: &UiWeight| Choice {
        says: says(*weight).to_owned(),
        is_current: *weight == current,
    };
    WEIGHTS.iter().map(choice).collect()
}

// The one at `index` of the list is picked.
pub(crate) fn chosen(index: usize, has: &Has) -> Outcome {
    let Some(weight) = WEIGHTS.get(index) else {
        log::error!(
            "weight {index} was picked of a list of {}: nothing is changed",
            WEIGHTS.len()
        );
        return Outcome::Nothing;
    };
    if *weight == has.config.ui.font_weight {
        return Outcome::Nothing;
    }
    Outcome::Set(Change::InterfaceWeight(*weight))
}

// The next lighter, or the next heavier, and neither past an end of the
// list.
pub(crate) fn stepped(heavier: bool, has: &Has) -> Outcome {
    let at = place(has.config.ui.font_weight);
    let to = match (at, heavier) {
        (at, true) => at + 1,
        (0, false) => return Outcome::Nothing,
        (at, false) => at - 1,
    };
    if to >= WEIGHTS.len() {
        return Outcome::Nothing;
    }
    chosen(to, has)
}

#[cfg(test)]
mod tests {
    use super::place;
    use crate::constants::WEIGHTS;

    #[test]
    fn each_weight_is_where_the_list_has_it() {
        for (index, weight) in WEIGHTS.iter().enumerate() {
            assert_eq!(place(*weight), index, "{weight:?}");
        }
    }
}
