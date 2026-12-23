use std::error::Error;
use std::fmt;

use flux_file::FileError;

type Cause = Box<dyn Error + Send + Sync>;

// A theme that cannot be used at all.
#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    // The file gave no table: `flux-file` says why, and this says
    // the same, word for word.
    #[error(transparent)]
    Read(FileError),
    #[error("`{0}` is missing; a theme must set it")]
    Missing(&'static str),
    #[error("`{key}`: {why}")]
    BadColor { key: &'static str, why: ColorError },
    // Naming what there is turns a typo into a one-line fix.
    #[error("no theme called \"{name}\" (there are: {})", .known.join(", "))]
    Unknown { name: String, known: Vec<String> },
    #[error("\"{0}\" is not a theme name: use letters, digits, - and _")]
    NotAName(String),
    #[error("theme {name}")]
    File { name: String, source: Box<Self> },
    #[error("built-in theme {name}")]
    BuiltIn { name: &'static str, source: Cause },
    // A built-in theme the stock colors come from lost one: a bug, which
    // the tests of the built-in themes catch first.
    #[error("the stock theme {name} does not set `{key}`")]
    Stock {
        name: &'static str,
        key: &'static str,
    },
}

// A mistake that leaves the rest of the theme usable: every key that can
// be used is, and each one that cannot is named, so a theme written by
// hand can be fixed line by line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    UnknownKey(String),
    UnknownUiKey(String),
    BadColor {
        key: String,
        in_ui: bool,
        why: ColorError,
    },
    UiNotATable,
    NameNotText,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownKey(key) => write!(f, "`{key}` is not a key a theme has"),
            Self::UnknownUiKey(key) => write!(f, "[ui] `{key}` is not a color Flux has"),
            Self::BadColor { key, in_ui, why } => {
                let section = if *in_ui { "[ui] " } else { "" };
                write!(f, "{section}`{key}`: {why}")
            }
            Self::UiNotATable => write!(f, "`ui` must be a table: write it as [ui]"),
            Self::NameNotText => write!(f, "`name` must be a line of text"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColorError {
    NotText,
    NotHex(String),
}

impl fmt::Display for ColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotText => write!(f, "must be a color in quotes, like \"#1a2b3c\""),
            Self::NotHex(text) => write!(
                f,
                "\"{text}\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\""
            ),
        }
    }
}
