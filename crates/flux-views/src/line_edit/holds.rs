use flux_history::MOST_COMMAND_BYTES;

use crate::constants::LINE_BREAKS;

// How much a `LineEdit` holds, said once, where it is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holds {
    OneLine,
    // Line ends and tabs too, each as itself.
    Lines,
}

impl Holds {
    fn has_room_for(self, character: char) -> bool {
        match self {
            Self::OneLine => !character.is_control() && !LINE_BREAKS.contains(&character),
            Self::Lines => matches!(character, '\n' | '\t') || !character.is_control(),
        }
    }

    // The most bytes that are typed or pasted into one. A longer line is said
    // by no mark, and kept in no history.
    pub(super) const fn most(self) -> usize {
        match self {
            Self::OneLine => usize::MAX,
            Self::Lines => MOST_COMMAND_BYTES,
        }
    }

    // Whether it can hold a text as it is.
    pub(crate) fn takes(self, text: &str) -> bool {
        text.chars().all(|character| self.has_room_for(character))
    }

    // A text less what it cannot hold.
    pub(super) fn of(self, text: &str) -> String {
        let kept = text
            .chars()
            .filter(|&character| self.has_room_for(character));
        kept.collect()
    }
}
