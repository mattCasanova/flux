use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChordError {
    EmptyPart(String),
    TwoKeys(String),
    UnknownKey { key: String, chord: String },
    NoKey(String),
}

impl fmt::Display for ChordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPart(chord) => write!(f, "chord {chord:?} has an empty part"),
            Self::TwoKeys(chord) => write!(f, "chord {chord:?} has two keys"),
            Self::UnknownKey { key, chord } => write!(f, "unknown key {key:?} in chord {chord:?}"),
            Self::NoKey(chord) => write!(f, "chord {chord:?} has no key"),
        }
    }
}

impl Error for ChordError {}
