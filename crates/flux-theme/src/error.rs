use std::error::Error;
use std::fmt;

type Cause = Box<dyn Error + Send + Sync>;

// A theme that cannot be used at all.
#[derive(Debug)]
pub enum ThemeError {
    NotToml {
        line: Option<usize>,
        source: Cause,
    },
    Missing(&'static str),
    BadColor {
        key: &'static str,
        why: ColorError,
    },
    Unknown {
        name: String,
        known: Vec<String>,
    },
    NotAName(String),
    Unreadable {
        name: String,
        source: std::io::Error,
    },
    NotAFile(String),
    TooBig {
        name: String,
        bytes: u64,
    },
    File {
        name: String,
        source: Box<Self>,
    },
    BuiltIn {
        name: &'static str,
        source: Cause,
    },
    // A built-in theme the stock colors come from lost one: a bug, which
    // the tests of the built-in themes catch first.
    Stock {
        name: &'static str,
        key: &'static str,
    },
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotToml {
                line: Some(line), ..
            } => write!(f, "not valid TOML (line {line})"),
            Self::NotToml { line: None, .. } => write!(f, "not valid TOML"),
            Self::Missing(key) => write!(f, "`{key}` is missing; a theme must set it"),
            Self::BadColor { key, why } => write!(f, "`{key}`: {why}"),
            // Naming what there is turns a typo into a one-line fix.
            Self::Unknown { name, known } => write!(
                f,
                "no theme called \"{name}\" (there are: {})",
                known.join(", ")
            ),
            Self::NotAName(name) => write!(
                f,
                "\"{name}\" is not a theme name: use letters, digits, - and _"
            ),
            Self::Unreadable { name, .. } => write!(f, "theme {name}: its file cannot be read"),
            Self::NotAFile(name) => write!(f, "theme {name}: {name}.toml is not a plain file"),
            Self::TooBig { name, bytes } => write!(
                f,
                "theme {name}: {name}.toml is {bytes} bytes, far too big for a theme"
            ),
            Self::File { name, .. } => write!(f, "theme {name}"),
            Self::BuiltIn { name, .. } => write!(f, "built-in theme {name}"),
            Self::Stock { name, key } => {
                write!(f, "the stock theme {name} does not set `{key}`")
            }
        }
    }
}

impl Error for ThemeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::NotToml { source, .. } | Self::BuiltIn { source, .. } => Some(source.as_ref()),
            Self::Unreadable { source, .. } => Some(source),
            Self::File { source, .. } => Some(source.as_ref()),
            Self::Missing(_)
            | Self::BadColor { .. }
            | Self::Unknown { .. }
            | Self::NotAName(_)
            | Self::NotAFile(_)
            | Self::TooBig { .. }
            | Self::Stock { .. } => None,
        }
    }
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
