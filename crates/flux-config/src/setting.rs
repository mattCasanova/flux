use std::fmt;

// One setting: where it is in the file, and its kind, which holds
// what it may be and what it is when the file does not set it. A row
// of the table is a `Setting` of any kind; the code that reads one
// setting names its kind, so the compiler knows what the value is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting<K = Kind> {
    pub section: &'static str,
    pub key: &'static str,
    pub kind: K,
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    OnOrOff(OnOrOff),
    Whole(Whole),
    Number(Number),
    Text(Text),
    Name(Name),
    OnOffOrAuto(OnOffOrAuto),
    Choice(&'static dyn Words),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnOrOff {
    pub default: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Whole {
    pub least: u32,
    pub most: u32,
    pub default: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    pub least: f32,
    pub most: f32,
    pub default: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    pub default: &'static str,
}

// Text that names a thing found as Flux runs (a theme), so the table
// can list no choices for it. It has no default: with none set,
// whoever uses the name picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Name;

// `true`, `false`, or the word "auto" for what Flux picks itself: the
// old Flux's `[shell] login`. Unset, it is "auto".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnOffOrAuto;

// One of a few words, each with the value it reads as: whoever reads
// the setting is handed that value, a type the compiler checks, and
// never the word. The default is a word of the list like the others,
// so it cannot name one that is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice<T: 'static> {
    pub(crate) default: (&'static str, T),
    pub(crate) others: &'static [(&'static str, T)],
}

impl<T: Copy + PartialEq + fmt::Debug> Choice<T> {
    // The word the file has for a value. Every value of a choice's type is
    // in its list, so one that is not is a row written wrong: said, and
    // the default's word given.
    pub(crate) fn word(&self, value: T) -> &'static str {
        self.pairs()
            .find(|&(_, listed)| listed == value)
            .map_or_else(
                || {
                    log::error!("{value:?} is in no row of its choice: the default is written");
                    self.default.0
                },
                |(word, _)| word,
            )
    }
}

impl<T: Copy> Choice<T> {
    pub(crate) fn pairs(&self) -> impl Iterator<Item = (&'static str, T)> {
        std::iter::once(self.default).chain(self.others.iter().copied())
    }

    pub(crate) fn words(&self) -> Vec<&'static str> {
        self.pairs().map(|(word, _)| word).collect()
    }
}

// A choice without its values: what the list of every row can hold
// of one, as each choice's values are of a type of its own.
pub trait Words: fmt::Debug {
    fn default(&self) -> &'static str;

    // The default first.
    fn all(&self) -> Vec<&'static str>;
}

impl<T: Copy + fmt::Debug> Words for Choice<T> {
    fn default(&self) -> &'static str {
        self.default.0
    }

    fn all(&self) -> Vec<&'static str> {
        self.words()
    }
}

// The one table of settings: a row in `constants.rs` is the only
// place a setting is declared. The typed row its reader names and
// its line of `USED` both come from it, so no setting is read and
// left out of the table.
macro_rules! settings {
    // A choice is in `USED` by reference, as its words alone: its
    // row's type is its own, and that list is of one type.
    (@listed Choice $row:ident) => {
        $crate::setting::Kind::Choice(&$row.kind)
    };
    (@listed $kind:ident $row:ident) => {
        $crate::setting::Kind::$kind($row.kind)
    };
    ($( $row:ident = [$section:ident] $key:ident: $kind:ident $(<$of:ty>)? { $($body:tt)* }; )*) => {
        $(
            pub const $row: $crate::setting::Setting<$crate::setting::$kind $(<$of>)?> =
                $crate::setting::Setting {
                    section: $section,
                    key: $key,
                    kind: $crate::setting::$kind { $($body)* },
                };
        )*

        pub const USED: &[$crate::setting::Setting] = &[
            $( $crate::setting::Setting {
                section: $row.section,
                key: $row.key,
                kind: $crate::setting::settings!(@listed $kind $row),
            }, )*
        ];
    };
}

pub(crate) use settings;
