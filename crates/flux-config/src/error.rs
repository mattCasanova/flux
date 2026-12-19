use std::error::Error;
use std::fmt;

// A settings file that cannot be read at all: every setting is then
// the default.
#[derive(Debug)]
pub enum ConfigError {
    Unreadable(std::io::Error),
    NotAFile,
    TooBig(u64),
    NotToml {
        line: Option<usize>,
        source: toml::de::Error,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(_) => write!(f, "could not be read"),
            Self::NotAFile => write!(f, "not a plain file"),
            Self::TooBig(bytes) => write!(f, "{bytes} bytes, far too big for a settings file"),
            Self::NotToml {
                line: Some(line), ..
            } => write!(f, "not valid TOML (line {line})"),
            Self::NotToml { line: None, .. } => write!(f, "not valid TOML"),
        }
    }
}

impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unreadable(source) => Some(source),
            Self::NotToml { source, .. } => Some(source),
            Self::NotAFile | Self::TooBig(_) => None,
        }
    }
}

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
            Self::ChordNotText(action) => write!(
                f,
                "[keys] {action:?} must be a chord in quotes, like \"cmd+t\""
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Text,
    TrueOrFalse,
    WholeNumber,
    Number,
}

impl fmt::Display for Wanted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text => write!(f, "text in quotes"),
            Self::TrueOrFalse => write!(f, "true or false"),
            Self::WholeNumber => write!(f, "a whole number"),
            Self::Number => write!(f, "a number"),
        }
    }
}
