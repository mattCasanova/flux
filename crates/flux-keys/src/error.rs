use std::fmt;

use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ChordError {
    #[error("chord {0:?} has an empty part")]
    EmptyPart(String),
    #[error("chord {0:?} has two keys")]
    TwoKeys(String),
    #[error("unknown key {key:?} in chord {chord:?}")]
    UnknownKey { key: String, chord: String },
    #[error("chord {0:?} has no key")]
    NoKey(String),
}

// A `[keys]` line that is not used as written. The rest of `[keys]`
// still applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverrideProblem {
    UnknownAction(String),
    NotYet(String),
    BadChord {
        action: String,
        why: ChordError,
    },
    TakesOver {
        action: String,
        chord: String,
        from: &'static str,
    },
}

impl OverrideProblem {
    // A line naming an action Flux will have is kept, not wrong.
    #[must_use]
    pub const fn is_mistake(&self) -> bool {
        !matches!(self, Self::NotYet(_))
    }
}

impl fmt::Display for OverrideProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAction(action) => write!(f, "[keys] unknown action {action:?}; ignoring"),
            Self::NotYet(action) => write!(
                f,
                "[keys] {action}: Flux has no such action yet; kept for when it does"
            ),
            Self::BadChord { action, why } => {
                write!(f, "[keys] {action}: {why}; keeping its default")
            }
            Self::TakesOver {
                action,
                chord,
                from,
            } => write!(
                f,
                "[keys] {action} = {chord:?} takes over the chord from {from}"
            ),
        }
    }
}
