use std::fmt;

// A setting that is not used as written, while the rest of the file
// still applies. Names from the file are quoted with their control
// characters escaped, so the log shows them as they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    UnknownKey {
        section: Option<String>,
        key: String,
    },
    NotATable(&'static str),
    WrongType {
        section: &'static str,
        key: &'static str,
        wanted: Wanted,
    },
    Refused {
        section: &'static str,
        key: &'static str,
        value: String,
        least: String,
        most: String,
        kept: String,
    },
    NotListed {
        section: &'static str,
        key: &'static str,
        word: String,
        listed: Vec<&'static str>,
        kept: &'static str,
    },
    ChordNotText(String),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownKey {
                section: Some(section),
                key,
            } => write!(f, "[{section}] {key:?} is not a setting Flux has"),
            Self::UnknownKey { section: None, key } => {
                write!(f, "{key:?} is not a setting Flux has")
            }
            Self::NotATable(section) => {
                write!(f, "`{section}` must be a table: write it as [{section}]")
            }
            Self::WrongType {
                section,
                key,
                wanted,
            } => write!(f, "[{section}] {key} must be {wanted}"),
            Self::Refused {
                section,
                key,
                value,
                least,
                most,
                kept,
            } => write!(
                f,
                "[{section}] {key} = {value} is not between {least} and {most}; keeping {kept}"
            ),
            Self::NotListed {
                section,
                key,
                word,
                listed,
                kept,
            } => write!(
                f,
                "[{section}] {key} = {word:?} is not one of {}; keeping {kept:?}",
                quoted(listed)
            ),
            Self::ChordNotText(action) => write!(
                f,
                "[keys] {action:?} must be a chord in quotes, like \"cmd+t\""
            ),
        }
    }
}

fn quoted(words: &[&str]) -> String {
    let quoted: Vec<String> = words.iter().map(|word| format!("{word:?}")).collect();
    quoted.join(", ")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Text,
    TrueOrFalse,
    WholeNumber,
    Number,
    OnOffOrAuto,
}

impl fmt::Display for Wanted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text => write!(f, "text in quotes"),
            Self::TrueOrFalse => write!(f, "true or false"),
            Self::WholeNumber => write!(f, "a whole number"),
            Self::Number => write!(f, "a number"),
            Self::OnOffOrAuto => write!(f, "true, false or \"auto\""),
        }
    }
}
